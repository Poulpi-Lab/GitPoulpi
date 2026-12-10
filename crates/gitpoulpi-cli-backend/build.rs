//! Builds the WSL helper (`src/wsl/helper_main.rs`) for a Windows build and
//! embeds it (`src/wsl/mod.rs`).
//!
//! The helper uses the standard library only, so `rustc` builds it alone,
//! without cargo or crates: one static `x86_64-unknown-linux-musl` file
//! linked by the toolchain's own `rust-lld`, so no C toolchain for Linux is
//! needed. That target must be installed (`rustup target add
//! x86_64-unknown-linux-musl`); without it the build goes on, says so, and
//! that build reports git in WSL as unavailable (`HelperNotBuilt`).
//! `GITPOULPI_WSL_HELPER_BUILD=0` skips it.

use std::path::PathBuf;
use std::process::Command;

const TARGET: &str = "x86_64-unknown-linux-musl";

fn main() {
    println!("cargo::rustc-check-cfg=cfg(gitpoulpi_wsl_helper)");
    for file in ["helper_main.rs", "helper.rs", "frame.rs"] {
        println!("cargo::rerun-if-changed=src/wsl/{file}");
    }
    println!("cargo::rerun-if-env-changed=GITPOULPI_WSL_HELPER_BUILD");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("GITPOULPI_WSL_HELPER_BUILD").as_deref() == Ok("0") {
        return;
    }
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    // Rerun when the target's standard library appears or changes: a build
    // made before `rustup target add` must not keep "no helper" forever. A
    // missing path keeps this script dirty, so every build retries until the
    // target is there.
    if let Some(dir) = target_libdir(&rustc) {
        println!("cargo::rerun-if-changed={}", dir.display());
    }
    let output = out_dir.join("gitpoulpi-wsl-helper");
    let built = Command::new(rustc)
        .args([
            "--edition",
            "2021",
            "--crate-name",
            "gitpoulpi_wsl_helper",
            "--crate-type",
            "bin",
            "--target",
            TARGET,
            "-C",
            "opt-level=s",
            "-C",
            "panic=abort",
            "-C",
            "strip=symbols",
            "-C",
            "codegen-units=1",
            "-C",
            "linker=rust-lld",
            "-C",
            "target-feature=+crt-static",
            "-o",
        ])
        .arg(&output)
        .arg("src/wsl/helper_main.rs")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output();
    match built {
        Ok(out) if out.status.success() && output.is_file() => {
            println!("cargo::rustc-cfg=gitpoulpi_wsl_helper");
        }
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stderr);
            let first = text.lines().find(|l| l.contains("error")).unwrap_or("");
            println!(
                "cargo::warning=the WSL helper was not built (git in WSL will be unavailable in this build): {first} - install the target with `rustup target add {TARGET}`"
            );
        }
        Err(e) => println!("cargo::warning=the WSL helper was not built: {e}"),
    }
}

/// The folder rustup installs the helper target's standard library in
/// (`<sysroot>/lib/rustlib/<target>/lib`), whether it exists yet or not.
fn target_libdir(rustc: &std::ffi::OsStr) -> Option<PathBuf> {
    let out = Command::new(rustc)
        .args(["--print", "sysroot"])
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let sysroot = String::from_utf8(out.stdout).ok()?;
    let sysroot = sysroot.trim();
    (!sysroot.is_empty()).then(|| {
        PathBuf::from(sysroot)
            .join("lib")
            .join("rustlib")
            .join(TARGET)
            .join("lib")
    })
}
