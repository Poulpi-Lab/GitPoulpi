//! Giving the keyboard focus back after WSLg took it (Windows).
//!
//! The first command run in a stopped distribution starts the WSL virtual
//! machine; with WSLg that brings up `msrdc.exe`, whose window (class
//! [`WSLG_CLASS`]) takes the foreground although it shows nothing. So
//! around each `wsl.exe` start that runs inside a distribution, the runner
//! notes the foreground window, then watches for [`WATCH_FOR`]: while the
//! foreground went only to WSLg's window (or nowhere, during a switch), the
//! window that had it is given it back. As soon as anything else comes to
//! the foreground the user chose it, and the watch stops.
//!
//! The runner lives in the daemon, which cannot tell its frontends' windows
//! from the others (the terminal UI's window belongs to the terminal
//! program): the window given back is the one that had the foreground just
//! before the start, ours when the user was working in GitPoulpi. Giving
//! back what WSLg took is right for any window.
//!
//! [`should_restore`] is the decision, a plain function tested everywhere;
//! the Win32 calls are Windows code.

use std::time::Duration;

/// The class of WSLg's `msrdc.exe` window.
pub const WSLG_CLASS: &str = "TscShellContainerClass";

/// How long after a `wsl.exe` start the foreground is watched.
pub const WATCH_FOR: Duration = Duration::from_secs(10);

/// How often the foreground is looked at during the watch.
pub const POLL_EVERY: Duration = Duration::from_millis(100);

/// What has the foreground, as the watch sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    /// The window that had it just before the start.
    Before,
    /// WSLg's window ([`WSLG_CLASS`]).
    Wslg,
    /// No window (Windows is switching).
    Nothing,
    /// Any other window: the user went there.
    Other,
}

/// Whether to give the foreground back to the window that had it before
/// the start: `had` says a window had it then (and not WSLg's own), `seen`
/// is every foreground since, in order, and `now` the current one. Only
/// when WSLg has it now and nothing but that window, WSLg or no window
/// had it in between.
pub fn should_restore(had: bool, seen: &[Foreground], now: Foreground) -> bool {
    had && now == Foreground::Wslg
        && seen.iter().all(|f| {
            matches!(
                f,
                Foreground::Before | Foreground::Wslg | Foreground::Nothing
            )
        })
}

/// Notes the foreground window now and watches it on a thread for
/// [`WATCH_FOR`] (see the module docs). Call right before starting a
/// `wsl.exe` that runs inside a distribution.
#[cfg(windows)]
pub fn watch_start() {
    win::watch_start();
}

/// Off Windows there is no WSLg window to watch.
#[cfg(not(windows))]
pub fn watch_start() {}

#[cfg(windows)]
mod win {
    use super::{should_restore, Foreground, POLL_EVERY, WATCH_FOR, WSLG_CLASS};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    /// The foreground window, as a number (a handle is not `Send`).
    fn foreground() -> usize {
        // SAFETY: no arguments; returns a handle or null.
        unsafe { GetForegroundWindow() as usize }
    }

    fn class_of(hwnd: usize) -> String {
        let mut buf = [0u16; 64];
        // SAFETY: the buffer is valid for its length; a stale handle only
        // makes the call return 0.
        let n = unsafe { GetClassNameW(hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn classify(hwnd: usize, before: usize) -> Foreground {
        if hwnd == 0 {
            Foreground::Nothing
        } else if hwnd == before {
            Foreground::Before
        } else if class_of(hwnd) == WSLG_CLASS {
            Foreground::Wslg
        } else {
            Foreground::Other
        }
    }

    /// Brings `hwnd` to the foreground. A background process may not take
    /// the foreground, so this thread's input is attached to the
    /// foreground window's thread for the call (the usual way round
    /// `SetForegroundWindow`'s rules), then detached.
    fn restore(hwnd: usize) {
        let target = hwnd as HWND;
        // SAFETY: plain Win32 calls on window handles; a stale handle makes
        // them fail, never crash. Every attach is undone.
        unsafe {
            if IsWindow(target) == 0 {
                return;
            }
            let fg = GetForegroundWindow();
            let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let me = GetCurrentThreadId();
            let attached =
                fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
            if IsIconic(target) != 0 {
                ShowWindow(target, SW_RESTORE);
            }
            BringWindowToTop(target);
            SetForegroundWindow(target);
            if attached {
                AttachThreadInput(me, fg_thread, 0);
            }
        }
    }

    pub(super) fn watch_start() {
        let before = foreground();
        let had = before != 0 && class_of(before) != WSLG_CLASS;
        if !had {
            return;
        }
        std::thread::spawn(move || {
            let deadline = Instant::now() + WATCH_FOR;
            let mut seen: Vec<Foreground> = Vec::new();
            let mut gave_back = 0;
            while Instant::now() < deadline {
                std::thread::sleep(POLL_EVERY);
                let now = classify(foreground(), before);
                if now == Foreground::Other {
                    return;
                }
                if gave_back < 3 && should_restore(had, &seen, now) {
                    tracing::info!("git in WSL: WSLg took the foreground, given back"); // i18n-english
                    restore(before);
                    gave_back += 1;
                }
                if seen.last() != Some(&now) {
                    seen.push(now);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Foreground::{Before, Nothing, Other, Wslg};
    use super::*;

    #[test]
    fn wslg_taking_the_foreground_from_the_window_gives_it_back() {
        assert!(should_restore(true, &[], Wslg));
        assert!(should_restore(true, &[Before], Wslg));
        assert!(should_restore(true, &[Before, Nothing], Wslg));
        // Taken a second time after a give-back.
        assert!(should_restore(true, &[Before, Wslg, Before], Wslg));
    }

    #[test]
    fn nothing_is_given_back_when_it_is_not_wslg_that_has_it() {
        assert!(!should_restore(true, &[Before], Before));
        assert!(!should_restore(true, &[Before], Nothing));
        assert!(!should_restore(true, &[Before, Wslg], Other));
    }

    #[test]
    fn nothing_is_given_back_once_the_user_went_elsewhere() {
        assert!(!should_restore(true, &[Before, Other], Wslg));
        assert!(!should_restore(true, &[Other, Before], Wslg));
        assert!(!should_restore(true, &[Wslg, Other, Wslg], Wslg));
    }

    #[test]
    fn nothing_is_given_back_when_no_window_had_it_before() {
        assert!(!should_restore(false, &[], Wslg));
        assert!(!should_restore(false, &[Nothing], Wslg));
    }
}
