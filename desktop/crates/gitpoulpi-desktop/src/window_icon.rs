//! The window's own icon on Windows: the octopus in the desktop colour (`desktop_logo_color`) on the taskbar
//! button, its thumbnail preview, Alt+Tab and the title of the preview, live when the colour changes.
//!
//! The program has no icon resource, so the toolkit's window class has none and Windows drew its generic
//! window. [`tick`] (on the settings timer, like the launchers' follower) gives every window the big and the
//! small icon (`WM_SETICON`) and the class its icons, drawn from the same picture as the launchers' `.ico`
//! ([`crate::settings::host_page::icon_set`]), each time the colour the title bar draws changes and once for
//! every new window.
//!
//! [`set_app_id`] gives the process the AppUserModelID its launchers carry (`aumid_for` of the desktop
//! writer), so a running window groups with its pinned shortcut and shows that shortcut's icon, the same
//! colour.
//!
//! The button pinned to the taskbar draws its shortcut's icon, not the window's: [`crate::pinned_icon`]
//! follows the colour there, driven from [`tick`].
//!
//! Nothing happens until `main` calls [`install`]: no test touches a real window's icon.

use std::collections::BTreeSet;

use gitpoulpi_config::desktop::IconSet;
use gpui_kit::{App, Global};

/// The PNG of `icons` to draw a `side` px icon from: the smallest one at least that big, else the biggest.
pub fn png_for(icons: &IconSet, side: u32) -> Option<&[u8]> {
    icons
        .pngs
        .iter()
        .filter(|(s, _)| *s >= side)
        .min_by_key(|(s, _)| *s)
        .or_else(|| icons.pngs.iter().max_by_key(|(s, _)| *s))
        .map(|(_, png)| png.as_slice())
}

/// The colour the windows wear and the windows that have it. Pure.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Follow {
    slug: Option<String>,
    done: BTreeSet<isize>,
}

impl Follow {
    /// The windows of `open` (raw handles) to give the icon of `slug` now: all of them when the colour
    /// changed, else the ones not done yet.
    pub fn step(&mut self, slug: &str, open: &[isize]) -> Vec<isize> {
        if self.slug.as_deref() != Some(slug) {
            self.slug = Some(slug.to_string());
            self.done.clear();
        }
        self.done.retain(|h| open.contains(h));
        let due: Vec<isize> = open
            .iter()
            .copied()
            .filter(|h| !self.done.contains(h))
            .collect();
        self.done.extend(due.iter().copied());
        due
    }
}

struct Follower {
    follow: Follow,
}

impl Global for Follower {}

/// Starts following (`main` only), the pinned taskbar button too ([`crate::pinned_icon`]).
pub fn install(cx: &mut App) {
    cx.set_global(Follower {
        follow: Follow::default(),
    });
    crate::pinned_icon::install(
        cx,
        std::sync::Arc::new(|| {
            gitpoulpi_link::launcher::Env::real(crate::settings::host_page::icon_set)
                .windowed(crate::settings::host_page::window_exe())
        }),
    );
}

/// Gives the windows the icon of the colour the title bar draws, when it changed or a window is new.
pub fn tick(cx: &mut App) {
    if !cx.has_global::<Follower>() || !cx.has_global::<crate::prefs::PrefsStore>() {
        return;
    }
    let slug = crate::settings::launcher_follow::drawn_slug(
        &crate::settings::installation_page::logo_color(cx),
    );
    let windows = cx.windows();
    let mut open: Vec<(isize, gpui_kit::AnyWindowHandle)> = Vec::new();
    for handle in windows {
        if let Ok(Some(raw)) = handle.update(cx, |_, window, _| imp::raw_handle(window)) {
            open.push((raw, handle));
        }
    }
    let raws: Vec<isize> = open.iter().map(|(r, _)| *r).collect();
    let due = cx.global_mut::<Follower>().follow.step(&slug, &raws);
    crate::pinned_icon::tick(cx, &slug);
    if due.is_empty() {
        return;
    }
    let icons = crate::settings::host_page::icon_set(&slug);
    for raw in due {
        imp::apply(raw, &icons);
    }
}

/// Gives the process the AppUserModelID of the desktop's launchers. Before any window opens.
pub fn set_app_id() {
    imp::set_app_id();
}

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use gitpoulpi_config::desktop::IconSet;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, SendMessageW, SetClassLongPtrW, GCLP_HICON,
        GCLP_HICONSM, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON,
        WM_SETICON,
    };

    thread_local! {
        /// The icons each window was last given, destroyed once replaced.
        static GIVEN: RefCell<HashMap<isize, (HICON, HICON)>> = RefCell::new(HashMap::new());
    }

    pub(super) fn raw_handle(window: &gpui_kit::Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
            _ => None,
        }
    }

    fn icon(icons: &IconSet, side: i32) -> Option<HICON> {
        let png = super::png_for(icons, side.max(16) as u32)?;
        // SAFETY: `png` is a whole PNG image, which Vista and later accept as icon resource bits.
        unsafe {
            CreateIconFromResourceEx(png, true, 0x0003_0000, side, side, LR_DEFAULTCOLOR).ok()
        }
    }

    pub(super) fn apply(raw: isize, icons: &IconSet) {
        let hwnd = HWND(raw as _);
        // SAFETY: `hwnd` is a live window of this thread (the toolkit's own).
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let dpi = if dpi == 0 { 96 } else { dpi };
        // SAFETY: plain metric queries.
        let (big, small) = unsafe {
            (
                GetSystemMetricsForDpi(SM_CXICON, dpi),
                GetSystemMetricsForDpi(SM_CXSMICON, dpi),
            )
        };
        let (Some(big), Some(small)) = (icon(icons, big.max(32)), icon(icons, small.max(16)))
        else {
            return;
        };
        // SAFETY: the window and the icons are alive; the class icons are shared by the toolkit's windows,
        // which all wear the same colour.
        unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big.0 as isize)),
            );
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small.0 as isize)),
            );
            SetClassLongPtrW(hwnd, GCLP_HICON, big.0 as isize);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, small.0 as isize);
        }
        let old = GIVEN.with(|g| g.borrow_mut().insert(raw, (big, small)));
        if let Some((b, s)) = old {
            // Each window gets icons of its own, and the class now holds this window's new ones: nothing
            // names the old pair any more.
            // SAFETY: icons this module created.
            unsafe {
                let _ = DestroyIcon(b);
                let _ = DestroyIcon(s);
            }
        }
    }

    pub(super) fn set_app_id() {
        let (ctx, _) = gitpoulpi_link::launcher::this_view();
        let id = gitpoulpi_config::desktop::terminals::aumid_for(&ctx.for_window());
        // SAFETY: called on the main thread before any window exists.
        let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) };
    }
}

#[cfg(not(windows))]
mod imp {
    use gitpoulpi_config::desktop::IconSet;

    pub(super) fn raw_handle(_window: &gpui_kit::Window) -> Option<isize> {
        None
    }

    pub(super) fn apply(_raw: isize, _icons: &IconSet) {}

    pub(super) fn set_app_id() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> IconSet {
        IconSet {
            pngs: vec![
                (16, vec![16]),
                (32, vec![32]),
                (48, vec![48]),
                (256, vec![0]),
            ],
        }
    }

    #[test]
    fn each_size_is_drawn_from_the_nearest_bigger_picture() {
        assert_eq!(png_for(&set(), 16), Some(&[16u8][..]));
        assert_eq!(png_for(&set(), 20), Some(&[32u8][..]));
        assert_eq!(png_for(&set(), 40), Some(&[48u8][..]));
        assert_eq!(png_for(&set(), 512), Some(&[0u8][..]), "the biggest");
        assert_eq!(png_for(&IconSet { pngs: vec![] }, 32), None);
    }

    #[test]
    fn a_colour_change_repaints_every_window_and_a_new_window_gets_it_once() {
        let mut f = Follow::default();
        assert_eq!(f.step("ocean", &[1, 2]), vec![1, 2]);
        assert!(f.step("ocean", &[1, 2]).is_empty());
        assert_eq!(f.step("ocean", &[1, 2, 3]), vec![3], "a new window");
        assert_eq!(
            f.step("violet", &[1, 2, 3]),
            vec![1, 2, 3],
            "the colour moved"
        );
        // A closed window is forgotten: a new one under the same handle gets the icon.
        assert!(f.step("violet", &[1]).is_empty());
        assert_eq!(f.step("violet", &[1, 2]), vec![2]);
    }
}
