// Hide the extra console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Raya's own watcher: this program again, waiting for the Raya that started it to end so it
    // can write down when and how. No window, nothing else (see raya-core's journal.rs).
    #[cfg(windows)]
    {
        let mut args = std::env::args_os().skip(1);
        if args.next().is_some_and(|a| a == raya_core::journal::WATCH) {
            if let (Some(pid), Some(dir)) = (args.next().and_then(|p| p.to_str()?.parse().ok()), args.next()) {
                raya_core::journal::watch(pid, std::path::Path::new(&dir));
            }
            return;
        }
    }
    raya_desktop_lib::run()
}
