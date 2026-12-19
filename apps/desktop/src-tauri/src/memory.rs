//! How much memory Raya really uses: our own process plus the WebView2 processes it started.
//! Terminal children (wsl.exe, shells, agents) are left out on purpose: they are the user's work.

use sysinfo::{Pid, ProcessesToUpdate, System};

pub fn app_memory_bytes() -> u64 {
    let Ok(me) = sysinfo::get_current_pid() else { return 0 };
    let Ok(mut sys) = System::new() else { return 0 };
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let descends_from_me = |mut pid: Pid| -> bool {
        for _ in 0..16 {
            match sys.process(pid).and_then(|p| p.parent()) {
                Some(parent) if parent == me => return true,
                Some(parent) => pid = parent,
                None => return false,
            }
        }
        false
    };

    sys.processes()
        .iter()
        .filter(|(pid, p)| {
            **pid == me
                || (p.name().to_string_lossy().to_ascii_lowercase().starts_with("msedgewebview2") && descends_from_me(**pid))
        })
        .map(|(_, p)| p.memory())
        .sum()
}
