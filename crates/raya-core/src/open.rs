//! Opening a task's folder in other programs: VS Code and the system's file manager.
//!
//! What the user should read is a code (`VSCODE_MISSING`, `FOLDER_GONE`): the window has the
//! sentence, in its own language.

use crate::exec::{self, hidden};
use crate::model::Location;
use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::process::Command;

pub const VSCODE_MISSING: &str = "VSCODE_MISSING";
pub const FOLDER_GONE: &str = "FOLDER_GONE";

/// VS Code's command on this Windows. Its folder is not always on the PATH (the installer lets
/// the user leave it out), so the places it installs to are looked at too.
fn vscode_windows() -> Option<String> {
    exec::which_windows("code").or_else(|| {
        [("LOCALAPPDATA", r"Programs\Microsoft VS Code"), ("ProgramFiles", "Microsoft VS Code"), ("ProgramFiles(x86)", "Microsoft VS Code")]
            .iter()
            .filter_map(|(var, dir)| Some(PathBuf::from(std::env::var_os(var)?).join(dir).join(r"bin\code.cmd")))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
    })
}

/// Runs a command that hands the folder to a program and ends.
fn launch(cmd: Command, what: &str) -> Result<()> {
    let out = crate::journal::output("open folder", &mut hidden(cmd))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(anyhow!("{what}: {}", if err.is_empty() { out.status.to_string() } else { err.chars().take(400).collect() }))
}

/// Opens a folder in VS Code (a WSL folder opens connected to WSL).
pub fn vscode(loc: &Location, folder: &str) -> Result<()> {
    if exec::folder_gone(&loc.with_path(folder.into())) {
        return Err(anyhow!(FOLDER_GONE));
    }
    match loc {
        Location::Windows { .. } => {
            let code = vscode_windows().ok_or_else(|| anyhow!(VSCODE_MISSING))?;
            // As an argument, not as the working folder: `code.cmd` runs in cmd.exe, which does
            // not work inside a network share (it would open C:\Windows instead).
            let mut cmd = Command::new(code);
            cmd.arg(folder);
            launch(cmd, "VS Code")
        }
        Location::Wsl { distro, .. } => {
            // The distro's own `code`: the Windows one, or one installed in it.
            let Err(inside) = exec::run(&loc.with_path(folder.into()), "code", &["."]) else { return Ok(()) };
            // No `code` in there (a distro that leaves the Windows PATH out, say): VS Code on
            // Windows is asked to connect to the distro.
            let Some(code) = vscode_windows() else {
                let missing = exec::wsl_sh("find VS Code", distro, "command -v code", &[]).is_err();
                return Err(if missing { anyhow!(VSCODE_MISSING) } else { inside });
            };
            let mut cmd = Command::new(code);
            cmd.args(["--remote", &format!("wsl+{distro}"), folder]);
            launch(cmd, "VS Code")
        }
        Location::Local { .. } => {
            // A desktop launcher's PATH may leave out where snap and the .deb put it.
            for program in ["code", "/snap/bin/code", "/usr/share/code/bin/code"] {
                let mut cmd = Command::new(program);
                cmd.arg(".").current_dir(folder);
                outside_appimage(&mut cmd);
                match launch(cmd, "VS Code") {
                    Err(e) if not_found(&e) => continue,
                    done => return done,
                }
            }
            let mut flatpak = Command::new("flatpak");
            flatpak.args(["info", "com.visualstudio.code"]);
            outside_appimage(&mut flatpak);
            if !crate::journal::output("find VS Code", &mut flatpak).is_ok_and(|o| o.status.success()) {
                return Err(anyhow!(VSCODE_MISSING));
            }
            let mut cmd = Command::new("flatpak");
            cmd.args(["run", "com.visualstudio.code", folder]);
            outside_appimage(&mut cmd);
            detach(cmd)
        }
    }
}

fn not_found(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// Opens a folder in the system's file manager. A WSL folder opens in the Windows one.
pub fn file_manager(loc: &Location, folder: &str) -> Result<()> {
    // Explorer given a folder that is not there opens "Documents" without a word.
    if exec::folder_gone(&loc.with_path(folder.into())) {
        return Err(anyhow!(FOLDER_GONE));
    }
    let path = crate::tasks::host_view(loc, folder);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("explorer.exe");
        // Always in quotes: Explorer reads a comma in a bare path as the start of an option.
        cmd.raw_arg(format!("\"{path}\""));
        // Its exit code is 1 even when the folder opens.
        detach(cmd)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(path);
        outside_appimage(&mut cmd);
        detach(cmd)
    }
}

/// An http(s) address in the default browser. Windows opens it itself (see the app's `open_url`).
#[cfg(not(windows))]
pub fn url(url: &str) -> Result<()> {
    let mut cmd = Command::new("xdg-open");
    cmd.arg(url);
    outside_appimage(&mut cmd);
    detach(cmd)
}

/// Starts a program that may stay open, without holding the caller: a thread of its own waits
/// for it, or on Linux it would stay listed as a zombie after it ends.
fn detach(mut cmd: Command) -> Result<()> {
    let (mut child, entry) = crate::journal::spawn("open outside Raya", &mut cmd)?;
    std::thread::spawn(move || entry.ended(child.wait().ok().and_then(|s| s.code())));
    Ok(())
}

/// Raya's AppImage points library and data variables into itself. Another program started with
/// them would load Raya's copies of its libraries, and may not open.
fn outside_appimage(cmd: &mut Command) {
    let Ok(appdir) = std::env::var("APPDIR") else { return };
    for (key, value) in std::env::vars_os() {
        let (Some(name), Some(value)) = (key.to_str(), value.to_str()) else { continue };
        match without_dir(value, &appdir) {
            None => {}
            Some(left) if left.is_empty() => drop(cmd.env_remove(name)),
            Some(left) => drop(cmd.env(name, left)),
        }
    }
}

/// A `:` list without the entries inside `dir`; None when it has none of them.
fn without_dir(value: &str, dir: &str) -> Option<String> {
    let dir = dir.trim_end_matches('/');
    let inside = |p: &str| !dir.is_empty() && p.strip_prefix(dir).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    if !value.split(':').any(inside) {
        return None;
    }
    Some(value.split(':').filter(|p| !inside(p)).collect::<Vec<_>>().join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appimage_entries_are_dropped() {
        assert_eq!(without_dir("/tmp/.mount_R/usr/lib:/usr/lib", "/tmp/.mount_R"), Some("/usr/lib".into()));
        assert_eq!(without_dir("/tmp/.mount_R/usr/lib/", "/tmp/.mount_R/"), Some(String::new()));
        assert_eq!(without_dir("/usr/lib:/tmp/.mount_Rx", "/tmp/.mount_R"), None);
    }

    #[test]
    fn a_missing_folder_is_told() {
        #[cfg(windows)]
        let loc = Location::Windows { path: r"C:\raya-no-such-folder".into() };
        #[cfg(not(windows))]
        let loc = Location::Local { path: "/raya-no-such-folder".into() };
        assert_eq!(vscode(&loc, loc.path()).unwrap_err().to_string(), FOLDER_GONE);
        assert_eq!(file_manager(&loc, loc.path()).unwrap_err().to_string(), FOLDER_GONE);
    }

    /// Opens real windows. RAYA_OPEN_DIR: a folder; RAYA_OPEN_DISTRO: the distro it is in, if any.
    #[test]
    #[ignore]
    fn opens_for_real() {
        let path = std::env::var("RAYA_OPEN_DIR").unwrap();
        let loc = match std::env::var("RAYA_OPEN_DISTRO") {
            Ok(distro) => Location::Wsl { distro, path: path.clone() },
            #[cfg(windows)]
            Err(_) => Location::Windows { path: path.clone() },
            #[cfg(not(windows))]
            Err(_) => Location::Local { path: path.clone() },
        };
        println!("vscode: {:?}", vscode(&loc, &path));
        println!("files: {:?}", file_manager(&loc, &path));
    }
}
