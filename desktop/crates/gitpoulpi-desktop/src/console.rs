//! Windows: the window program is built for the GUI subsystem (`main.rs`), so a start from a shortcut,
//! the Start menu or Explorer opens no console window next to it. Two things a console program got for
//! free are put back at start ([`settle`]):
//!
//! - started from a terminal, the program writes into that terminal (an unknown option, a failed start);
//! - every console program the window starts (git, hooks, credential helpers, the AI agent CLI) shares one
//!   console. A GUI process has none, and Windows would open a new console window for each such child.
//!   With no terminal to share, the window borrows a hidden one: it starts a console program with
//!   `CREATE_NO_WINDOW` (Windows gives it a console with no window), attaches to that console and lets
//!   the helper end; the console stays as long as the window is attached to it. The terminal UI gets the
//!   same hidden console from `gitpoulpi-launch`, which starts it with `CREATE_NO_WINDOW`.
//!
//! "Open a terminal here" still opens a window: it starts its terminal with `CREATE_NEW_CONSOLE`.
//! Other systems: nothing to do.

/// Gives this process a console to write to and to hand to its children (Windows; a no-op elsewhere).
pub fn settle() {
    #[cfg(windows)]
    imp::settle();
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    type Handle = isize;

    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: Handle = -1;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(which: u32) -> Handle;
        fn SetStdHandle(which: u32, handle: Handle) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const std::ffi::c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
    }

    pub fn settle() {
        // SAFETY: plain Win32 calls with constant arguments.
        unsafe {
            // Started from a terminal: write there, and the children share it.
            if AttachConsole(ATTACH_PARENT_PROCESS) != 0 {
                fill_std_handles();
                return;
            }
        }
        borrow_hidden_console();
    }

    /// Attaches to the console of a helper started with `CREATE_NO_WINDOW`, then lets the helper end.
    fn borrow_hidden_console() {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let cmd = std::path::Path::new(&system)
            .join("System32")
            .join("cmd.exe");
        // `cmd` with no command reads its standard input: it waits until the pipe is closed.
        let Ok(mut helper) = Command::new(cmd)
            .args(["/d", "/q"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        else {
            return;
        };
        // The helper's console may not be up the instant it starts: a short retry.
        let started = Instant::now();
        loop {
            // SAFETY: plain Win32 call with the helper's process id.
            if unsafe { AttachConsole(helper.id()) } != 0 {
                fill_std_handles();
                break;
            }
            if started.elapsed() > Duration::from_secs(2) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(helper.stdin.take());
        let _ = helper.kill();
        let _ = helper.wait();
    }

    /// Points the standard handles nothing set (a GUI start leaves them empty) at the console, so what
    /// this program prints is seen and its children inherit real handles. Handles a caller redirected
    /// (a pipe, a file) are kept.
    fn fill_std_handles() {
        for (which, name, access) in [
            (STD_INPUT_HANDLE, "CONIN$", GENERIC_READ | GENERIC_WRITE),
            (STD_OUTPUT_HANDLE, "CONOUT$", GENERIC_READ | GENERIC_WRITE),
            (STD_ERROR_HANDLE, "CONOUT$", GENERIC_READ | GENERIC_WRITE),
        ] {
            // SAFETY: plain Win32 calls; the name is a NUL-terminated UTF-16 string alive for the call.
            unsafe {
                let now = GetStdHandle(which);
                if now != 0 && now != INVALID_HANDLE_VALUE {
                    continue;
                }
                let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
                let handle = CreateFileW(
                    wide.as_ptr(),
                    access,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    0,
                );
                if handle != INVALID_HANDLE_VALUE {
                    SetStdHandle(which, handle);
                }
            }
        }
    }
}
