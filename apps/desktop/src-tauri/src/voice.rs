//! Talking to an agent: speech recorded in the window becomes text in the terminal, with
//! Whisper (whisper.cpp) on this computer. Nothing runs until the person uses it: the model is
//! downloaded once, when they ask for it, and loaded only while a recording is transcribed (no
//! memory held between uses). The audio never leaves the machine.

use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::{Channel, InvokeBody, Request};
use tauri::{AppHandle, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// The models offered, best first: what is kept on disk, from where, and its SHA-256. The
/// address names a fixed commit of the whisper.cpp model repository, so the file can never
/// change under the same address; the hash is checked before the file is used.
struct Model {
    id: &'static str,
    file: &'static str,
    sha256: &'static str,
    bytes: u64,
}
const MODELS: [Model; 2] = [
    Model {
        id: "balanced",
        file: "ggml-small-q5_1.bin",
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        bytes: 190_085_487,
    },
    Model {
        id: "light",
        file: "ggml-base-q5_1.bin",
        sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
        bytes: 59_707_625,
    },
];
const REPO: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1";
/// Longest recording transcribed (the window stops recording there too).
const MAX_SECONDS: usize = 300;
static DOWNLOADING: AtomicBool = AtomicBool::new(false);

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("whisper"))
}

/// The model on disk, the better one when both are.
fn installed(app: &AppHandle) -> Option<(&'static Model, PathBuf)> {
    let dir = models_dir(app).ok()?;
    MODELS.iter().map(|m| (m, dir.join(m.file))).find(|(m, p)| std::fs::metadata(p).is_ok_and(|md| md.len() == m.bytes))
}

/// Whisper is built for processors with AVX2, FMA and F16C (nearly every PC since 2013). On
/// one without them it would stop the whole app: it is never started there.
fn cpu_ok() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") && std::arch::is_x86_feature_detected!("f16c")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        true
    }
}

#[derive(Serialize)]
pub struct VoiceState {
    /// "balanced" or "light"; None: nothing downloaded yet.
    model: Option<&'static str>,
    /// Megabytes the model takes on disk.
    size_mb: u64,
    cpu_ok: bool,
}

#[tauri::command]
pub fn voice_state(app: AppHandle) -> VoiceState {
    let found = installed(&app);
    VoiceState { model: found.as_ref().map(|(m, _)| m.id), size_mb: found.as_ref().map(|(m, _)| m.bytes / 1_000_000).unwrap_or(0), cpu_ok: cpu_ok() }
}

/// Downloads a model, telling the window how far it is (`{got, total}`); written beside the
/// final name and moved there only once its hash matches.
#[tauri::command]
pub async fn voice_download(app: AppHandle, model: String, on_event: Channel<serde_json::Value>) -> Result<(), String> {
    let m = MODELS.iter().find(|m| m.id == model).ok_or("modelo desconhecido")?;
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("o modelo de voz já está sendo baixado".into());
    }
    let result = download(&app, m, &on_event).await;
    DOWNLOADING.store(false, Ordering::SeqCst);
    result
}

async fn download(app: &AppHandle, m: &Model, on_event: &Channel<serde_json::Value>) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let dir = models_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.part", m.file));
    // The TLS crypto the app's updater also uses (it installs it the same way).
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = reqwest::Client::builder().build().map_err(|e| e.to_string())?;
    let mut resp = client
        .get(format!("{REPO}/{}", m.file))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("não deu para baixar o modelo de voz: {e}"))?;
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let (mut got, mut told) = (0u64, 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("o download do modelo parou: {e}"))? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hash.update(&chunk);
        got += chunk.len() as u64;
        if got - told >= 1 << 20 || got == m.bytes {
            told = got;
            let _ = on_event.send(serde_json::json!({ "got": got, "total": m.bytes }));
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != m.bytes || digest != m.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err("o modelo baixado não confere com o original (download corrompido ou alterado); nada foi instalado".into());
    }
    std::fs::rename(&part, dir.join(m.file)).map_err(|e| e.to_string())?;
    // Only one model is kept.
    for other in MODELS.iter().filter(|o| o.id != m.id) {
        let _ = std::fs::remove_file(dir.join(other.file));
    }
    Ok(())
}

/// Takes the downloaded model off the disk.
#[tauri::command]
pub fn voice_remove(app: AppHandle) -> Result<(), String> {
    let dir = models_dir(&app)?;
    for m in &MODELS {
        let _ = std::fs::remove_file(dir.join(m.file));
        let _ = std::fs::remove_file(dir.join(format!("{}.part", m.file)));
    }
    Ok(())
}

/// Turns a recording into text. The body is the audio: 32-bit floats, mono, 16 kHz; the
/// header `x-lang` says the language ("pt", "en"; anything else: detected).
#[tauri::command]
pub async fn voice_transcribe(app: AppHandle, request: Request<'_>) -> Result<String, String> {
    let InvokeBody::Raw(bytes) = request.body() else { return Err("áudio inválido".into()) };
    let lang = request.headers().get("x-lang").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if !cpu_ok() {
        return Err("este processador não tem as instruções que a transcrição de voz usa (AVX2)".into());
    }
    let (_, path) = installed(&app).ok_or("o modelo de voz ainda não foi baixado")?;
    let mut samples: Vec<f32> = bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    samples.truncate(16_000 * MAX_SECONDS);
    // Under half a second, or silence: nothing was said (Whisper would make something up).
    if samples.len() < 8_000 || silent(&samples) {
        return Ok(String::new());
    }
    tauri::async_runtime::spawn_blocking(move || transcribe(&path, &samples, &lang)).await.map_err(|e| e.to_string())?
}

/// Whether the loudest stretch of the recording is still below what a voice makes, even a
/// quiet one far from the microphone (room noise, a microphone left muted).
fn silent(samples: &[f32]) -> bool {
    let loudest = samples
        .chunks(1_600)
        .map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt())
        .fold(0.0_f32, f32::max);
    loudest < 0.004
}

pub(crate) fn transcribe(model: &std::path::Path, samples: &[f32], lang: &str) -> Result<String, String> {
    let path = model.to_str().ok_or("caminho do modelo inválido")?;
    let ctx = WhisperContext::new_with_params(path, WhisperContextParameters::default()).map_err(|e| format!("não deu para abrir o modelo de voz: {e}"))?;
    let mut state = ctx.create_state().map_err(|e| e.to_string())?;
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let (language, hint) = match lang {
        "pt" => (Some("pt"), "Pedido a um agente de programação: endpoint, webhook, backend, frontend, deploy, commit, branch, pull request, merge, testes, API."),
        "en" => (Some("en"), "A request to a coding agent: endpoint, webhook, backend, frontend, deploy, commit, branch, pull request, merge, tests, API."),
        _ => (None, ""),
    };
    p.set_language(language.or(Some("auto")));
    if !hint.is_empty() {
        // Technical words come out spelled as developers write them.
        p.set_initial_prompt(hint);
    }
    p.set_n_threads(std::thread::available_parallelism().map(|n| n.get().min(8) as i32).unwrap_or(4));
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    p.set_suppress_blank(true);
    p.set_suppress_nst(true);
    state.full(p, samples).map_err(|e| format!("a transcrição falhou: {e}"))?;
    let mut text = String::new();
    for seg in state.as_iter() {
        // A stretch Whisper itself is almost sure holds no speech: what it wrote there is
        // made up ("Obrigado.", "Legendas pela comunidade").
        if seg.no_speech_probability() > 0.8 {
            continue;
        }
        text.push_str(&seg.to_string());
    }
    Ok(clean(&text))
}

/// The text as typed: one line, without the markers Whisper writes for silence or noise
/// ("[BLANK_AUDIO]", "(música)"). Anything else in parentheses was said, and stays.
fn clean(text: &str) -> String {
    const NOISE: [&str; 14] = [
        "música", "music", "risos", "laughs", "laughter", "aplausos", "applause", "silêncio", "silence", "inaudível", "inaudible", "ruído", "noise", "tosse",
    ];
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(['[', '(']) {
        out.push_str(&rest[..i]);
        let close = if rest[i..].starts_with('[') { ']' } else { ')' };
        match rest[i + 1..].find(close) {
            Some(j) => {
                let inside = &rest[i + 1..i + 1 + j];
                let noise = close == ']' || NOISE.iter().any(|n| inside.trim().to_lowercase().trim_end_matches('.') == *n);
                if !noise {
                    out.push_str(&rest[i..i + 2 + j]);
                }
                rest = &rest[i + 2 + j..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_whispers_markers() {
        assert_eq!(clean(" Cria um endpoint.\n Depois roda os testes. "), "Cria um endpoint. Depois roda os testes.");
        assert_eq!(clean("[BLANK_AUDIO]"), "");
        assert_eq!(clean("(Música) abre o PR [risos] agora"), "abre o PR agora");
        // Said by the person: kept.
        assert_eq!(clean("chama foo(bar) e depois (se der) testa"), "chama foo(bar) e depois (se der) testa");
        assert_eq!(clean("parêntese sem fim (assim"), "parêntese sem fim (assim");
    }

    /// With a model and a recording at hand (`RAYA_WHISPER_MODEL`, `RAYA_WHISPER_WAV`: 16-bit
    /// mono 16 kHz), the same path the app takes: the speech, the speech ten times quieter,
    /// and silence.
    #[test]
    #[ignore]
    fn transcribes_a_recording() {
        let model = std::path::PathBuf::from(std::env::var("RAYA_WHISPER_MODEL").unwrap());
        let bytes = std::fs::read(std::env::var("RAYA_WHISPER_WAV").unwrap()).unwrap();
        let at = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        let speech: Vec<f32> = bytes[at..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        let text = transcribe(&model, &speech, "pt").unwrap();
        println!("speech: {text}");
        assert!(text.contains("webhook") && text.contains("pull request"), "{text}");
        let quiet: Vec<f32> = speech.iter().map(|x| x * 0.1).collect();
        assert!(!silent(&quiet));
        let text = transcribe(&model, &quiet, "pt").unwrap();
        println!("quiet: {text}");
        assert!(text.contains("pagamento"), "{text}");
        // Silence with a little room noise.
        let noise: Vec<f32> = (0..16_000 * 4).map(|i| ((i * 7919 % 97) as f32 / 97.0 - 0.5) * 0.004).collect();
        assert!(silent(&noise));
    }

    #[test]
    fn models_are_pinned() {
        for m in &MODELS {
            assert_eq!(m.sha256.len(), 64);
            assert!(m.sha256.chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert!(REPO.contains("/resolve/") && !REPO.ends_with("/main"));
    }
}
