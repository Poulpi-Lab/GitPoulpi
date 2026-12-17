//! The open and closed hands on Windows.
//!
//! The toolkit's Windows platform maps every `CursorStyle` to a stock system cursor, and both hands to the
//! plain arrow (Windows has no stock open or closed hand: `IDC_HAND` is the pointing hand of a link). So on
//! Windows the carried-thing shapes ask GPUI for two stand-in styles whose stock cursor nothing else here
//! uses in the same situation ([`super::HOVER`] = crosshair, [`super::HELD`] = the "not allowed" sign), and
//! every window that shows them is subclassed: once the toolkit has set its cursor, a stand-in is swapped
//! for our own hand. The hands are drawn here (16x16 pixel art, black outline, white inside), scaled to the
//! system cursor size.
//!
//! The stand-ins are only swapped when they can only mean a hand: the crosshair (a multi-line field asks for
//! it while Alt is held) only while Alt is up, the "not allowed" sign (a disabled switch or list row) only
//! while a mouse button is down, as a carry always is.
//!
//! The same subclass also shows every cursor the toolkit picks at once ([`apply_now`]): the toolkit waits for
//! the next pointer move, so a pointer at rest kept the shape of where it came from.

use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetKeyState, VK_LBUTTON, VK_MBUTTON, VK_MENU, VK_RBUTTON,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetAncestor, GetCursor, GetCursorPos, LoadImageW, SendMessageW, SetCursor,
    WindowFromPoint, GA_ROOT, HCURSOR, HTBOTTOMRIGHT, HTLEFT, ICONINFO, IDC_CROSS, IDC_NO,
    IMAGE_CURSOR, LR_DEFAULTSIZE, LR_SHARED, SM_CXCURSOR, WM_NCHITTEST, WM_SETCURSOR, WM_USER,
};

/// The toolkit's "cursor style changed" message (`WM_GPUI_CURSOR_STYLE_CHANGED`, LPARAM = the new cursor).
/// While the pointer is captured (a carry) Windows sends no `WM_SETCURSOR`, so this is where the closed hand
/// comes in.
const CURSOR_CHANGED: u32 = WM_USER + 1;

/// Our subclass id (any constant, unique per subclass procedure).
const SUBCLASS_ID: usize = 0x6770_6772; // "gpgr"

/// The open hand: a palm with the fingers spread. `#` black, `.` white, ` ` transparent.
pub(super) const OPEN: [&str; 16] = [
    "       ##       ",
    "   ## #..###    ",
    "  #..##..#..#   ",
    "  #..##..#..# # ",
    "   #..#..#..##.#",
    "   #..#..#..#..#",
    " ## #.......#..#",
    "#..##..........#",
    "#...#.........# ",
    " #............# ",
    "  #...........# ",
    "  #..........#  ",
    "   #.........#  ",
    "    #.......#   ",
    "    #.......#   ",
    "    #########   ",
];

/// The closed hand: the same hand, fingers folded.
pub(super) const CLOSED: [&str; 16] = [
    "                ",
    "                ",
    "                ",
    "                ",
    "    ## ## ##    ",
    "   #..#..#..##  ",
    "   #........#.# ",
    "  ##.........#.#",
    " #..#..........#",
    " #.............#",
    "  #...........# ",
    "  #..........#  ",
    "   #.........#  ",
    "    #.......#   ",
    "    #.......#   ",
    "    #########   ",
];

/// The hot spot in the 16x16 art: the middle of the palm.
const HOT: u32 = 8;

struct Cursors {
    /// The toolkit's stand-ins (the same shared system handles it loads).
    hover_stand_in: HCURSOR,
    held_stand_in: HCURSOR,
    open: HCURSOR,
    closed: HCURSOR,
}

thread_local! {
    /// Built on first use, on the UI thread (cursors are process-wide, windows are subclassed on it).
    static CURSORS: OnceCell<Option<Cursors>> = const { OnceCell::new() };
    /// The windows already subclassed.
    static WATCHED: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
}

/// Subclasses `window` (once) so the stand-ins it shows become the hands.
pub(super) fn watch(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let raw = win32.hwnd.get();
    if !WATCHED.with(|w| w.borrow_mut().insert(raw)) {
        return;
    }
    let hwnd = HWND(raw as _);
    CURSORS.with(|c| {
        c.get_or_init(|| build(hwnd));
    });
    // SAFETY: `hwnd` is a live window of this thread (GPUI's own); the procedure is a plain function.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, 0);
    }
}

fn build(hwnd: HWND) -> Option<Cursors> {
    let stock = |name: PCWSTR| -> Option<HCURSOR> {
        // SAFETY: loads a shared system cursor, exactly as the toolkit does (so the handles compare equal).
        let handle =
            unsafe { LoadImageW(None, name, IMAGE_CURSOR, 0, 0, LR_DEFAULTSIZE | LR_SHARED) }
                .ok()?;
        Some(HCURSOR(handle.0))
    };
    // SAFETY: plain queries on a live window.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForWindow(hwnd)) };
    let scale = (size.max(32) / 32) as u32;
    Some(Cursors {
        hover_stand_in: stock(IDC_CROSS)?,
        held_stand_in: stock(IDC_NO)?,
        open: hand(&OPEN, scale)?,
        closed: hand(&CLOSED, scale)?,
    })
}

/// The AND and XOR masks of a monochrome cursor of `32 * scale` pixels drawn from 16x16 `art` (scaled by
/// `scale`, top-left), one row after the other, most significant bit leftmost, rows a whole number of bytes.
pub(super) fn masks(art: &[&str; 16], scale: u32) -> (Vec<u8>, Vec<u8>) {
    let side = 32 * scale as usize;
    let row_bytes = side / 8;
    let mut and = vec![0xFF; row_bytes * side];
    let mut xor = vec![0x00; row_bytes * side];
    for y in 0..side {
        for x in 0..side {
            let (ax, ay) = (x / scale as usize, y / scale as usize);
            let cell = art.get(ay).and_then(|r| r.as_bytes().get(ax)).copied();
            let bit = 0x80u8 >> (x % 8);
            let at = y * row_bytes + x / 8;
            match cell {
                Some(b'#') => and[at] &= !bit,
                Some(b'.') => {
                    and[at] &= !bit;
                    xor[at] |= bit;
                }
                _ => {}
            }
        }
    }
    (and, xor)
}

fn hand(art: &[&str; 16], scale: u32) -> Option<HCURSOR> {
    let side = 32 * scale as i32;
    let (and, xor) = masks(art, scale);
    let mut bits = and;
    bits.extend_from_slice(&xor);
    // SAFETY: `bits` holds `side` x `2 * side` 1-bit pixels with word-aligned rows (`side` is a multiple of
    // 16); the bitmap is copied by `CreateIconIndirect` and deleted right after.
    unsafe {
        let mask = CreateBitmap(side, side * 2, 1, 1, Some(bits.as_ptr().cast()));
        if mask.is_invalid() {
            return None;
        }
        let info = ICONINFO {
            fIcon: false.into(),
            xHotspot: HOT * scale,
            yHotspot: HOT * scale,
            hbmMask: mask,
            hbmColor: Default::default(),
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(mask.into());
        icon.ok().map(|i| HCURSOR(i.0))
    }
}

fn down(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    // SAFETY: a plain query of the thread's input state.
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// The hand that replaces `shown`, if `shown` is one of the stand-ins and can only mean a hand now.
fn swap_for(c: &Cursors, shown: HCURSOR) -> Option<HCURSOR> {
    if shown.is_invalid() {
        return None;
    }
    if shown == c.hover_stand_in && !down(VK_MENU) {
        return Some(c.open);
    }
    if shown == c.held_stand_in && (down(VK_LBUTTON) || down(VK_RBUTTON) || down(VK_MBUTTON)) {
        return Some(c.closed);
    }
    None
}

/// Whether the pointer is on `hwnd` (or carries something out of it).
fn pointer_on(hwnd: HWND) -> bool {
    // SAFETY: plain queries.
    unsafe {
        if GetCapture() == hwnd {
            return true;
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at).is_ok() && GetAncestor(WindowFromPoint(at), GA_ROOT) == hwnd
    }
}

/// Whether the pointer is on one of `hwnd`'s resize edges, where Windows shows its own arrows (the toolkit
/// leaves `WM_SETCURSOR` to it there). Never while the pointer is captured.
fn on_edge(hwnd: HWND) -> bool {
    // SAFETY: plain queries; `WM_NCHITTEST` is answered by the window's own procedure on this thread.
    unsafe {
        if GetCapture() == hwnd {
            return false;
        }
        let mut at = POINT::default();
        if GetCursorPos(&mut at).is_err() {
            return false;
        }
        let packed = ((at.y as u16 as u32) << 16 | at.x as u16 as u32) as isize;
        let hit = SendMessageW(hwnd, WM_NCHITTEST, None, Some(LPARAM(packed))).0 as u32;
        (HTLEFT..=HTBOTTOMRIGHT).contains(&hit)
    }
}

/// The cursor to show at once when the toolkit picks `wanted` (its "cursor style changed" message), with
/// `swapped` our hand for a stand-in and `current` the cursor on screen; `None` leaves the screen alone.
///
/// The toolkit only shows a new cursor at the next `WM_SETCURSOR`, that is the next pointer move: a pointer
/// that came to rest on a tab or a button with the move that brought it there kept the shape of where it
/// came from (the arrow, the text beam) until it moved again, and so did a still pointer under which a click
/// changed the view. Nothing is shown while the pointer is elsewhere, on a resize edge (Windows' own arrows)
/// or hidden (the toolkit hides it while typing; the next move brings it back).
fn apply_now(
    wanted: HCURSOR,
    swapped: Option<HCURSOR>,
    current: HCURSOR,
    pointer_here: bool,
    on_edge: bool,
) -> Option<HCURSOR> {
    if !pointer_here || on_edge || current.is_invalid() {
        return None;
    }
    let now = swapped.unwrap_or(wanted);
    (!now.is_invalid() && now != current).then_some(now)
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: forwards the message unchanged to the toolkit's window procedure.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if msg != WM_SETCURSOR && msg != CURSOR_CHANGED {
        return result;
    }
    CURSORS.with(|c| {
        let Some(Some(c)) = c.get() else {
            return;
        };
        // SAFETY: plain cursor calls on the UI thread.
        unsafe {
            if msg == WM_SETCURSOR {
                // The toolkit has just set its cursor (or let Windows set a resize arrow).
                if let Some(hand) = swap_for(c, GetCursor()) {
                    SetCursor(Some(hand));
                }
            } else {
                // The toolkit only applies a new cursor on the next pointer move (and never while the
                // pointer is captured): apply it now (our hand for a stand-in).
                let wanted = HCURSOR(lparam.0 as _);
                let here = pointer_on(hwnd);
                if let Some(now) = apply_now(
                    wanted,
                    swap_for(c, wanted),
                    GetCursor(),
                    here,
                    here && on_edge(hwnd),
                ) {
                    SetCursor(Some(now));
                }
            }
        }
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_art_is_16_by_16_with_known_cells() {
        for art in [&OPEN, &CLOSED] {
            for row in art {
                assert_eq!(row.len(), 16, "{row:?}");
                assert!(
                    row.bytes().all(|b| matches!(b, b'#' | b'.' | b' ')),
                    "{row:?}"
                );
            }
        }
    }

    #[test]
    fn masks_draw_outline_fill_and_transparency() {
        let (and, xor) = masks(&OPEN, 1);
        assert_eq!(and.len(), 4 * 32);
        // Row 0: "       ##       " -> pixels 7 and 8 black (AND 0, XOR 0), the rest transparent.
        assert_eq!(&and[0..4], &[0b1111_1110, 0b0111_1111, 0xFF, 0xFF]);
        assert_eq!(&xor[0..4], &[0, 0, 0, 0]);
        // Row 1: "   ## #..###    " -> 7 and 8 white (XOR 1).
        assert_eq!(xor[4], 0b0000_0001);
        assert_eq!(xor[5], 0b1000_0000);
        // Below the art: transparent.
        assert!(and[16 * 4..].iter().all(|b| *b == 0xFF));
        let (and2, _) = masks(&OPEN, 2);
        assert_eq!(and2.len(), 8 * 64);
    }

    fn h(n: isize) -> HCURSOR {
        HCURSOR(n as _)
    }

    #[test]
    fn a_new_cursor_shows_at_once_where_the_toolkit_waits_for_the_next_move() {
        let (arrow, hand, beam) = (h(1), h(2), h(3));
        // The pointer came to rest on a button with the move that brought it there: the hand now, not the
        // arrow of where it came from until it moves again.
        assert_eq!(apply_now(hand, None, arrow, true, false), Some(hand));
        assert_eq!(apply_now(arrow, None, beam, true, false), Some(arrow));
        // A stand-in shows our hand.
        assert_eq!(apply_now(h(9), Some(hand), arrow, true, false), Some(hand));
        // Already shown: nothing to do.
        assert_eq!(apply_now(hand, None, hand, true, false), None);
    }

    #[test]
    fn the_screen_is_left_alone_elsewhere_on_an_edge_or_while_hidden() {
        let (arrow, hand) = (h(1), h(2));
        assert_eq!(
            apply_now(hand, None, arrow, false, false),
            None,
            "pointer on another window"
        );
        assert_eq!(
            apply_now(hand, None, arrow, true, true),
            None,
            "Windows' resize arrows"
        );
        assert_eq!(
            apply_now(hand, None, h(0), true, false),
            None,
            "hidden while typing"
        );
        assert_eq!(
            apply_now(h(0), None, arrow, true, false),
            None,
            "the toolkit hides it itself"
        );
    }

    #[test]
    fn the_hands_are_real_cursors_and_the_stand_ins_are_the_stock_ones() {
        assert!(hand(&OPEN, 1).is_some_and(|c| !c.is_invalid()));
        assert!(hand(&CLOSED, 2).is_some_and(|c| !c.is_invalid()));
        let c = build(HWND::default()).expect("cursors");
        assert_ne!(c.hover_stand_in, c.held_stand_in);
        // SAFETY: same shared system cursors the toolkit loads.
        let cross = unsafe {
            LoadImageW(
                None,
                IDC_CROSS,
                IMAGE_CURSOR,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            )
        }
        .expect("cross");
        assert_eq!(c.hover_stand_in.0, cross.0);
    }
}
