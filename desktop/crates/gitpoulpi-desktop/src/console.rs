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
//! A command alias (`gpd.cmd`, Settings > Launcher) started from File Explorer (a double-click, the address
//! bar, Run) is `cmd.exe /c` in a console window of its own, and `cmd` waits for the window program: that
//! console window would stay open beside the window as long as it runs. Such a start ([`explorer_start`])
//! starts the program again with no console and ends at once, so `cmd` and its window go too. From a
//! terminal the alias keeps waiting, so its exit code is the program's.
//!
//! "Open a terminal here" still opens a window: it starts its terminal with `CREATE_NEW_CONSOLE`.
//! Other systems: nothing to do.

/// Gives this process a console to write to and to hand to its children (Windows; a no-op elsewhere).
pub fn settle() {
    #[cfg(windows)]
    imp::settle();
}

/// Whether this start is the command alias run by File Explorer, from what the console tells: no
/// argument (a double-click and the address bar pass none), the console holds only the alias's `cmd` and
/// this program (a terminal adds its shell), and that `cmd` was started with `/c` (an interactive `cmd`
/// that typed the alias has none). `shim_cmdline` is the `cmd`'s command line, which the alias exports
/// (`gitpoulpi_config::desktop::alias::CMDLINE_ENV`). The terminal UI's `relaunch::explorer_start` rule.
pub fn explorer_start(no_args: bool, console_processes: u32, shim_cmdline: Option<&str>) -> bool {
    no_args
        && console_processes == 2
        && shim_cmdline.is_some_and(|c| c.to_ascii_lowercase().contains(" /c "))
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    type Handle = isize;

    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CMDLINE_ENV: &str = gitpoulpi_config::desktop::alias::CMDLINE_ENV;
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
        fn FreeConsole() -> i32;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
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
                let mut ids = [0u32; 4];
                let count = GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32);
                let shim = std::env::var(CMDLINE_ENV).ok();
                let no_args = std::env::args_os().len() <= 1;
                if super::explorer_start(no_args, count, shim.as_deref()) {
                    // Off the alias's console first, so the new start cannot attach to it.
                    FreeConsole();
                    if start_again_detached() {
                        std::process::exit(0);
                    }
                    borrow_hidden_console();
                    return;
                }
                fill_std_handles();
                return;
            }
        }
        borrow_hidden_console();
    }

    /// Starts this program again with the same arguments and no console (it borrows a hidden one), for a
    /// start the alias's `cmd` must not wait for.
    fn start_again_detached() -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        Command::new(exe)
            .args(std::env::args_os().skip(1))
            .env_remove(CMDLINE_ENV)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .is_ok()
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

#[cfg(test)]
mod tests {
    use super::explorer_start;

    const EXPLORER_CMD: &str = r#"C:\WINDOWS\system32\cmd.exe /c ""C:\Users\u\AppData\Local\Programs\GitPoulpi\bin\gpd.cmd" ""#;

    #[test]
    fn the_alias_run_by_file_explorer_is_an_explorer_start() {
        assert!(explorer_start(true, 2, Some(EXPLORER_CMD)));
        assert!(explorer_start(true, 2, Some(&EXPLORER_CMD.to_uppercase())));
    }

    #[test]
    fn a_terminal_or_arguments_keep_the_alias_waiting() {
        // An interactive cmd typed the alias: no /c.
        assert!(!explorer_start(
            true,
            2,
            Some(r"C:\WINDOWS\system32\cmd.exe")
        ));
        // `cmd /c gpd` from a shell: the shell shares the console.
        assert!(!explorer_start(true, 3, Some(EXPLORER_CMD)));
        // A script that passes arguments waits for the exit code.
        assert!(!explorer_start(false, 2, Some(EXPLORER_CMD)));
        // Not the alias at all (the exe run straight from a terminal).
        assert!(!explorer_start(true, 2, None));
        assert!(!explorer_start(true, 1, Some(EXPLORER_CMD)));
    }
}
