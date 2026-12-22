//! Raya's git helper: reads git repositories inside a WSL distro for the Raya window on
//! Windows, so Raya does not start a `wsl.exe` for every look. It only answers Raya, over
//! stdin and stdout (see lib.rs for what it can be asked), opens no port, writes nothing, and
//! ends with Raya: its stdin closing is the sign.

#[cfg(unix)]
mod serve;

fn main() {
    match std::env::args().nth(1).as_deref() {
        #[cfg(unix)]
        Some("--serve") => serve::run(),
        Some("--version") => println!("{} {}", raya_git_helper::NAME, env!("CARGO_PKG_VERSION")),
        _ => println!(
            "{} {}\n\nReads git repositories in this WSL distro for Raya (https://useraya.io), over stdin and\nstdout. Raya starts it, and it ends when Raya closes. It runs only git, and only to read.",
            raya_git_helper::NAME,
            env!("CARGO_PKG_VERSION")
        ),
    }
}
