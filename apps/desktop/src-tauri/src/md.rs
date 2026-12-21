//! Markdown notes beside the terminals: real `.md` files in the folder a task works in (its
//! worktree, or the project's folder), so its agent can read them too. The window names a
//! file by its project, its task and its name only; paths never come from the page.
//!
//! Errors come back as codes the window words in its own language: MD_NAME (a name that is
//! not a plain `.md` file name), MD_EXISTS, MD_GONE (the file or the folder is not there),
//! MD_IO (reading or writing failed), MD_NOT_STARTED, MD_ENCODING (not UTF-8: opening it
//! would garble it), MD_CHANGED (something else wrote the file since this tab read it).

use crate::{App, CmdResult};
use raya_core::{tasks, Location};
use serde::Serialize;
use tauri::State;

/// The folder the notes go in, as the app opens it, and as the task's programs see it.
fn folder(app: &App, project_id: &str, task_id: Option<&str>) -> CmdResult<(String, String, Location)> {
    let st = app.state.lock().unwrap();
    let p = st.projects.iter().find(|p| p.id == project_id).ok_or("MD_GONE")?;
    let task = match task_id {
        // A task that is gone (deleted just now): its notes must not land in the project folder.
        Some(id) => Some(st.tasks.iter().find(|t| t.id == id).ok_or("MD_GONE")?),
        None => None,
    };
    if task.is_some_and(|t| t.draft.is_some()) {
        return Err("MD_NOT_STARTED".into());
    }
    let inside = task.map(|t| t.worktree.clone()).unwrap_or_else(|| p.location.path().to_string());
    let host = tasks::host_view(&p.location, &inside);
    Ok((host, inside, p.location.clone()))
}

/// A file name of the folder itself: no folders, no tricks, ending in `.md`.
fn checked(name: &str) -> CmdResult<&str> {
    let n = name.trim();
    let bad = n.is_empty()
        || n.len() > 120
        || n.starts_with('.')
        || n.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
        || !n.to_lowercase().ends_with(".md");
    if bad {
        return Err("MD_NAME".into());
    }
    Ok(n)
}

fn file(dir: &str, name: &str) -> std::path::PathBuf {
    std::path::Path::new(dir).join(name)
}

#[derive(Serialize)]
pub(crate) struct Opened {
    name: String,
    /// Where it is, as the task's terminal names it.
    path: String,
}

fn opened(loc: &Location, inside: &str, name: &str) -> Opened {
    let sep = if loc.is_unix() { "/" } else { "\\" };
    Opened { name: name.to_string(), path: format!("{}{sep}{name}", inside.trim_end_matches(['/', '\\'])) }
}

/// A new empty note: `notas.md`, or `notas-2.md` and on when that is taken.
#[tauri::command]
pub(crate) async fn md_create(app: State<'_, App>, project_id: String, task_id: Option<String>, base: String) -> CmdResult<Opened> {
    let (host, inside, loc) = folder(&app, &project_id, task_id.as_deref())?;
    let stem = checked(&format!("{base}.md"))?.trim_end_matches(".md").to_string();
    if !std::path::Path::new(&host).is_dir() {
        return Err("MD_GONE".into());
    }
    create_in(&host, &stem).map(|name| opened(&loc, &inside, &name)).map_err(Into::into)
}

/// Makes `<stem>.md`, or `<stem>-2.md` and on, empty; answers the name it took.
fn create_in(host: &str, stem: &str) -> Result<String, &'static str> {
    for n in 1..=200 {
        let name = if n == 1 { format!("{stem}.md") } else { format!("{stem}-{n}.md") };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(file(host, &name)) {
            Ok(_) => return Ok(name),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("MD_IO"),
        }
    }
    Err("MD_EXISTS")
}

/// The `.md` files right in the folder, by name.
#[tauri::command]
pub(crate) async fn md_list(app: State<'_, App>, project_id: String, task_id: Option<String>) -> CmdResult<Vec<Opened>> {
    let (host, inside, loc) = folder(&app, &project_id, task_id.as_deref())?;
    let names = list_in(&host)?;
    Ok(names.iter().map(|n| opened(&loc, &inside, n)).collect())
}

fn list_in(host: &str) -> Result<Vec<String>, &'static str> {
    let mut names: Vec<String> = std::fs::read_dir(host)
        .map_err(|_| "MD_GONE")?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| checked(n).is_ok())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    Ok(names)
}

/// When the file was last written, as a token: a save checks nobody wrote it in between.
fn stamp(path: &std::path::Path) -> Option<String> {
    let at = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(at.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0).to_string())
}

#[derive(Serialize)]
pub(crate) struct Read {
    text: String,
    stamp: Option<String>,
}

#[tauri::command]
pub(crate) async fn md_read(app: State<'_, App>, project_id: String, task_id: Option<String>, name: String) -> CmdResult<Read> {
    let (host, ..) = folder(&app, &project_id, task_id.as_deref())?;
    let path = file(&host, checked(&name)?);
    match std::fs::read(&path) {
        Ok(bytes) if bytes.len() > 5 * 1024 * 1024 => Err("MD_IO".into()),
        Ok(bytes) => {
            let text = String::from_utf8(bytes).map_err(|_| "MD_ENCODING")?;
            Ok(Read { text, stamp: stamp(&path) })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("MD_GONE".into()),
        Err(_) => Err("MD_IO".into()),
    }
}

/// Saves a note. `expected` is the stamp this tab last saw: if the file was written since
/// (by the agent, an editor), nothing is saved and MD_CHANGED comes back. Without it, the
/// tab's words win. Answers the new stamp.
#[tauri::command]
pub(crate) async fn md_write(app: State<'_, App>, project_id: String, task_id: Option<String>, name: String, text: String, expected: Option<String>) -> CmdResult<Option<String>> {
    let (host, ..) = folder(&app, &project_id, task_id.as_deref())?;
    if !std::path::Path::new(&host).is_dir() {
        return Err("MD_GONE".into());
    }
    let path = file(&host, checked(&name)?);
    if let Some(seen) = expected {
        if stamp(&path).is_some_and(|now| now != seen) {
            return Err("MD_CHANGED".into());
        }
    }
    std::fs::write(&path, text).map_err(|_| "MD_IO")?;
    Ok(stamp(&path))
}

/// Renames a note; the new name must be free.
#[tauri::command]
pub(crate) async fn md_rename(app: State<'_, App>, project_id: String, task_id: Option<String>, from: String, to: String) -> CmdResult<Opened> {
    let (host, inside, loc) = folder(&app, &project_id, task_id.as_deref())?;
    let to = checked(&to)?.to_string();
    let (a, b) = (file(&host, checked(&from)?), file(&host, &to));
    // Only the letters' case changing: on Windows `to` "exists" because it is this same file,
    // and may go ahead; a folder that tells cases apart (Linux, WSL) can hold a real `to`.
    let taken = if from != to && from.to_lowercase() == to.to_lowercase() {
        list_in(&host).is_ok_and(|names| names.iter().any(|n| n == &to))
    } else {
        b.exists()
    };
    if taken {
        return Err("MD_EXISTS".into());
    }
    std::fs::rename(a, b).map_err(|_| "MD_IO")?;
    Ok(opened(&loc, &inside, &to))
}

/// A note made here and closed without a word in it leaves nothing behind.
#[tauri::command]
pub(crate) async fn md_discard_if_empty(app: State<'_, App>, project_id: String, task_id: Option<String>, name: String) -> CmdResult<()> {
    let (host, ..) = folder(&app, &project_id, task_id.as_deref())?;
    let path = file(&host, checked(&name)?);
    if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == 0) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{checked, create_in, file, list_in};

    /// On a real folder (`RAYA_MD_DIR`, e.g. a `\\wsl.localhost\...` one): make, list, write,
    /// rename and remove notes there.
    #[test]
    #[ignore]
    fn notes_in_a_real_folder() {
        let dir = std::env::var("RAYA_MD_DIR").unwrap();
        let a = create_in(&dir, "notas").unwrap();
        let b = create_in(&dir, "notas").unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("notas.md", "notas-2.md"));
        std::fs::write(file(&dir, &a), "# Olá, ação\n- [ ] item\n").unwrap();
        assert_eq!(std::fs::read_to_string(file(&dir, &a)).unwrap(), "# Olá, ação\n- [ ] item\n");
        std::fs::rename(file(&dir, &a), file(&dir, "pitch.md")).unwrap();
        let names = list_in(&dir).unwrap();
        println!("{names:?}");
        assert!(names.contains(&"pitch.md".to_string()) && names.contains(&"notas-2.md".to_string()) && !names.contains(&"notas.md".to_string()));
        std::fs::remove_file(file(&dir, "pitch.md")).unwrap();
        std::fs::remove_file(file(&dir, &b)).unwrap();
    }

    #[test]
    fn names_stay_in_the_folder() {
        for ok in ["notas.md", "notas-2.md", "Plano da semana.MD", "README.md"] {
            assert!(checked(ok).is_ok(), "{ok}");
        }
        for bad in ["", ".md", "../x.md", "a/b.md", r"a\b.md", "c:x.md", "notas.txt", ".hidden.md", "a\u{0}.md"] {
            assert!(checked(bad).is_err(), "{bad}");
        }
    }
}
