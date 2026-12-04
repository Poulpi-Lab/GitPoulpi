//! The GitPoulpi WSL helper: runs inside a WSL distribution, started once
//! per daemon through `wsl.exe`, and runs the git processes GitPoulpi asks
//! for over its stdin and stdout (see `frame.rs`).
//!
//! Built by `crates/gitpoulpi-cli-backend/build.rs` with `rustc` alone (no
//! crates: the standard library is all it uses) for
//! `x86_64-unknown-linux-musl`, so it is one static file that needs nothing in
//! the distribution but git. It is embedded in the Windows build and copied
//! to `~/.cache/gitpoulpi/` in the distribution on first use.

#[path = "frame.rs"]
#[allow(dead_code)]
mod frame;
#[path = "helper.rs"]
mod helper;

fn main() {
    let served = helper::serve(Box::new(std::io::stdin()), Box::new(std::io::stdout()));
    std::process::exit(if served.is_ok() { 0 } else { 1 });
}
