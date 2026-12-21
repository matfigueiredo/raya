//! Internal errors leave a trace. Every panic is written to `crash.log` in the data folder
//! (what, where, in which thread, which version), and the window is told on its next start.
//! With panics unwinding (see the release profile), one in a command or a background thread
//! fails that piece of work only; the app goes on.

use std::io::Write;
use std::path::Path;

const LOG: &str = "crash.log";
/// Present while a crash written to the log has not been shown in the window yet.
const NEW: &str = "crash.new";

pub fn install(dir: &Path) {
    let dir = dir.to_path_buf();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&dir, info);
        previous(info);
    }));
}

fn write(dir: &Path, info: &std::panic::PanicHookInfo<'_>) {
    let what = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "?".into());
    let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
    let thread = std::thread::current().name().unwrap_or("?").to_string();
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let entry = format!("[{when}] Raya {} · thread {thread} · {at}\n{what}\n\n", env!("CARGO_PKG_VERSION"));
    let path = dir.join(LOG);
    // Kept small: the last ~64 KB is enough to see what keeps happening.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024) {
        let _ = std::fs::rename(&path, dir.join("crash.old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(entry.as_bytes());
    }
    let _ = std::fs::write(dir.join(NEW), b"");
}

/// The last internal error, once, if one happened since the window last asked.
pub fn take_new(dir: &Path) -> Option<String> {
    std::fs::remove_file(dir.join(NEW)).ok()?;
    let log = std::fs::read_to_string(dir.join(LOG)).ok()?;
    let last = log.trim_end().rsplit("\n\n").next()?.trim().to_string();
    Some(format!("{last}\n({})", dir.join(LOG).display()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_panic_is_written_and_told_once() {
        let dir = std::env::temp_dir().join(format!("raya-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        super::install(&dir);
        let _ = std::thread::Builder::new().name("worker".into()).spawn(|| panic!("boom in a worker")).unwrap().join();
        let _ = std::panic::take_hook();
        let told = super::take_new(&dir).expect("told");
        assert!(told.contains("boom in a worker") && told.contains("thread worker"), "{told}");
        assert!(super::take_new(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
