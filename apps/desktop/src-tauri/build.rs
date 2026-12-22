use std::path::Path;
use std::process::Command;

fn main() {
    git_helper();
    tauri_build::build()
}

/// The git helper Raya puts inside WSL (crates/raya-git-helper), built for Linux and carried by
/// the Windows app. It is plain Rust: Rust's own linker is enough, no C compiler for Linux is
/// needed. On Linux Raya talks to git directly, and the two files are empty.
fn git_helper() {
    let out = std::env::var("OUT_DIR").unwrap();
    let source = Path::new("../../../crates/raya-git-helper");
    println!("cargo:rerun-if-changed={}", source.join("src").display());
    println!("cargo:rerun-if-changed={}", source.join("Cargo.toml").display());
    println!("cargo:rerun-if-changed=build.rs");
    for machine in ["x86_64", "aarch64"] {
        let file = Path::new(&out).join(format!("raya-git-helper-{machine}"));
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
            std::fs::write(&file, b"").unwrap();
            continue;
        }
        let target = format!("{machine}-unknown-linux-musl");
        // A folder of its own: cargo is holding the usual one while this runs.
        let folder = Path::new(&out).join("raya-git-helper");
        let mut cargo = Command::new(std::env::var("CARGO").unwrap());
        cargo
            .args(["rustc", "--release", "--bin", "raya-git-helper", "--target", &target, "--target-dir"])
            .arg(&folder)
            .arg("--manifest-path")
            .arg(source.join("Cargo.toml"))
            .args(["--", "-Clinker=rust-lld", "-Clink-self-contained=yes"]);
        // The app's own flags (its C++ runtime...) are not for this.
        for (name, _) in std::env::vars().filter(|(n, _)| n.contains("RUSTFLAGS") || n.starts_with("CARGO_TARGET_")) {
            cargo.env_remove(name);
        }
        let built = cargo.status().is_ok_and(|s| s.success());
        assert!(built, "raya-git-helper did not build for {target}. If the target is missing: rustup target add {target}");
        std::fs::copy(folder.join(&target).join("release/raya-git-helper"), &file).unwrap();
    }
}
