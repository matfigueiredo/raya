//! How much memory Raya really uses: our own process plus the web view processes it started
//! (WebView2 on Windows, WebKitGTK on Linux).
//! Terminal children (wsl.exe, shells, agents) are left out on purpose: they are the user's work.
//! On Windows each process counts its *private working set*, the same "Memory" column Task Manager shows;
//! summing plain working sets would count memory the WebView2 processes share several times.

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// True when Raya runs from an MSIX package (the Microsoft Store build). The Store then
/// handles updates, and the package's install folder is read-only.
pub fn packaged() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;
        let mut len: u32 = 0;
        // SAFETY: asking for the length only (null buffer) is the documented way to probe.
        let rc = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
        rc != APPMODEL_ERROR_NO_PACKAGE
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn app_memory_bytes() -> u64 {
    let Ok(me) = sysinfo::get_current_pid() else { return 0 };
    let Ok(mut sys) = System::new() else { return 0 };
    // Without tasks: on Linux it otherwise also lists every thread as a process, and each one
    // would count the memory of its whole process again.
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().without_tasks());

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
                || (is_webview(&p.name().to_string_lossy()) && descends_from_me(**pid))
        })
        .map(|(pid, p)| private_bytes(pid.as_u32()).unwrap_or_else(|| p.memory()))
        .sum()
}

fn is_webview(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("msedgewebview2") || n.starts_with("webkit")
}

#[cfg(windows)]
fn private_bytes(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut c: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut c as *mut _ as *mut _, c.cb);
        CloseHandle(h);
        (ok != 0).then_some(c.PrivateWorkingSetSize as u64)
    }
}

/// Linux: the process's proportional share of memory (PSS), so libraries the web view
/// processes share are not counted once per process.
#[cfg(target_os = "linux")]
fn private_bytes(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let kb: u64 = text.lines().find_map(|l| l.strip_prefix("Pss:"))?.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn private_bytes(_pid: u32) -> Option<u64> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn threads_are_not_counted_as_processes() {
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        let wait = std::sync::Arc::new(std::sync::Mutex::new(wait));
        // Named like the web view's own threads, which used to be taken for its processes.
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let wait = wait.clone();
                std::thread::Builder::new()
                    .name(format!("WebKit-{i}"))
                    .spawn(move || {
                        let _ = wait.lock().unwrap().recv();
                    })
                    .unwrap()
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let me = private_bytes(std::process::id()).unwrap();
        let counted = app_memory_bytes();
        drop(stop);
        for t in threads {
            t.join().unwrap();
        }
        assert!(counted < me * 2, "counted {counted}, this process uses {me}");
    }
}
