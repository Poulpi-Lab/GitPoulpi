//! OS mouse-pointer shape hinting via the Kitty/WezTerm `OSC 22` escape
//! sequence. `crossterm` only exposes the *text caret* style
//! (`SetCursorStyle`/DECSCUSR), never the OS pointer glyph, but the terminal
//! emulator that owns the window can be told to change the pointer via an
//! escape sequence read from the application's own output stream.
//!
//! Kitty defined `OSC 22 ; <css-cursor-name> ST` to set the OS pointer to
//! one of ~30 standard CSS cursor names while it hovers the application's
//! content area (a bare `OSC 22 ; ST` resets to the default arrow). foot and
//! Ghostty read the same names. WezTerm has an **open, unmerged** PR
//! (wezterm/wezterm#8092) implementing the same protocol, with every name
//! this enum requests (`grab` and `grabbing` included; its Windows build shows
//! the plain hand for both, the OS having no closed-hand cursor), so on a
//! WezTerm build without it this is a no-op. It is not a
//! Windows-specific `SetCursor`/`user32.dll` hack: the terminal emulator
//! owns its window's cursor handling and a child console process cannot
//! reach past it, so OSC 22 is the only path. That is also why this needs no
//! `cfg`-gated platform split: the sequence travels over the same stdout
//! stream everywhere, and a terminal that does not understand it ignores it
//! (as for any unrecognized OSC terminated with ST), so emitting it
//! unconditionally is safe.
//!
//! `crossterm`'s `SetCursorStyle` (text-caret shape) is a separate concern
//! and untouched: the app hides/repositions the real text cursor for its own
//! UI. The affordance that works on every terminal is the in-content hover
//! highlight (see `HOVER_BG` in `lib.rs`).

use std::io::Write;

/// The OS pointer shapes this app has a reason to request. Kept narrow (not
/// all ~30 CSS names): only names every `OSC 22` terminal above knows, so
/// nothing requested is dropped by an "unsupported value" fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorShape {
    /// The default OS arrow - nothing interactive under the pointer.
    Default,
    /// A generally-clickable element (toolbar buttons, commit rows, menu
    /// items, pills).
    Pointer,
    /// Hovering a horizontal pane-divider or a Log column's resize
    /// boundary drag zone.
    ColResize,
    /// A vertical (row) resize zone: the border between two Refs sidebar
    /// sections.
    RowResize,
    /// The open hand (`grab`): over an item that can only be dragged, with no
    /// click action of its own (a name in the Log's header or in the commit
    /// column's header: a click there does nothing, a drag moves the column).
    ///
    /// An item that is dragged *and* clicked (a tab, a ref pill) keeps
    /// `Pointer` at rest, and a list row keeps the arrow: the open hand would
    /// say a click there does nothing. Pinned by
    /// `hovering_a_ref_shows_the_pointing_finger_not_the_open_hand`.
    Grab,
    /// The closed hand (`grabbing`): something is being carried, from the
    /// moment a drag starts until it is dropped or canceled, whatever is under
    /// the pointer meanwhile: a ref, a header name, a tab, a Settings list
    /// row, a rebase step, a composed file, a board card
    /// (`event_loop::input::pointer::carrying`).
    ///
    /// Every terminal that shows `OSC 22` shapes knows both hands (kitty,
    /// foot, Ghostty, the WezTerm PR); mintty gets its move cross for both,
    /// its nearest. The drag's in-content feedback (the lit drop target, the
    /// ghost, the footer banner) carries the gesture everywhere else.
    Grabbing,
    /// A dialog's title bar: it can be dragged (`move`).
    Move,
    /// A dialog's bottom right corner (`nwse-resize`).
    NwseResize,
    /// A dialog's bottom left corner (`nesw-resize`).
    NeswResize,
    /// Text the pointer can act on as text: an editable field (search box,
    /// filter, Settings text row, dialog input, composer) or selectable
    /// read-only text (the code of the Diff view, the File View and Blame):
    /// the I-beam, OSC 22 `text`.
    Text,
}

impl CursorShape {
    /// The OSC 22 CSS cursor name for this shape, or `None` for `Default`
    /// (which resets via an empty-parameter OSC 22 instead of naming
    /// "default": both are valid per the Kitty spec, but the reset form is
    /// the more widely implemented).
    fn css_name(self) -> Option<&'static str> {
        match self {
            CursorShape::Default => None,
            CursorShape::Pointer => Some("pointer"),
            CursorShape::ColResize => Some("ew-resize"),
            CursorShape::RowResize => Some("ns-resize"),
            CursorShape::Grab => Some("grab"),
            CursorShape::Grabbing => Some("grabbing"),
            CursorShape::Text => Some("text"),
            CursorShape::Move => Some("move"),
            CursorShape::NwseResize => Some("nwse-resize"),
            CursorShape::NeswResize => Some("nesw-resize"),
        }
    }
}

/// Writes the `OSC 22` sequence for `shape` to `w` and flushes. The caller
/// (the `MouseEventKind::Moved` handler in `lib.rs`) calls this only when the
/// desired shape changed since the last frame, to avoid spamming the
/// terminal's input parser on every pixel of mouse movement.
pub(crate) fn emit_cursor_shape<W: Write>(w: &mut W, shape: CursorShape) -> std::io::Result<()> {
    emit_gated(w, shape, pointer_shapes_allowed())
}

/// Set once any non-default shape has been sent, so the exit paths reset the
/// pointer only when this process changed it.
static SHAPE_SENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether `OSC 22` may be written at all: not behind screen, zellij or herdr
/// (they swallow or print it; zellij 0.45 and screen 5 measured), and not on a
/// terminal that has no pointer to change. Behind tmux it is written inside a
/// DCS passthrough (`terminal_image::passthrough`): measured with kitty and
/// foot, the shape reaches the window with `allow-passthrough on`, and with
/// the option off tmux drops the wrapper.
pub(crate) fn pointer_shapes_allowed() -> bool {
    static ALLOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ALLOWED.get_or_init(|| {
        let bare = std::env::var("TERM").is_ok_and(|t| matches!(t.as_str(), "linux" | "dumb"));
        !bare
            && (!crate::terminal_image::inside_multiplexer()
                || crate::terminal_image::passthrough::wrapping())
    })
}

fn emit_gated<W: Write>(w: &mut W, shape: CursorShape, allowed: bool) -> std::io::Result<()> {
    if !allowed {
        return Ok(());
    }
    if shape != CursorShape::Default {
        SHAPE_SENT.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    write_osc(w, shape)
}

/// Sends `shape` only when it differs from `last` (the state the terminal is
/// in), and records it. `true` when the shape changed. The Radar's mouse path
/// and the unit tests use it.
pub(crate) fn emit_on_change<W: Write>(
    w: &mut W,
    last: &mut CursorShape,
    shape: CursorShape,
    allowed: bool,
) -> std::io::Result<bool> {
    if shape == *last {
        return Ok(false);
    }
    emit_gated(w, shape, allowed)?;
    *last = shape;
    Ok(true)
}

/// [`emit_on_change`] with the terminal gate (`pointer_shapes_allowed`).
pub(crate) fn set_pointer_shape<W: Write>(
    w: &mut W,
    last: &mut CursorShape,
    shape: CursorShape,
) -> std::io::Result<bool> {
    emit_on_change(w, last, shape, pointer_shapes_allowed())
}

/// Gives the pointer back to the terminal (exit, panic): the default shape,
/// and only if this process ever changed it.
pub(crate) fn reset_pointer<W: Write>(w: &mut W) {
    if SHAPE_SENT.swap(false, std::sync::atomic::Ordering::Relaxed) && pointer_shapes_allowed() {
        let _ = write_osc(w, CursorShape::Default);
        let _ = w.flush();
    }
}

/// mintty reads `OSC 22` too, but only its own list of Windows cursor names
/// (`hand`, `ibeam`, `sizewe`, ...); a CSS name such as `pointer` falls back to
/// the arrow there (measured on mintty 3.8.3, November 2026, and in its
/// `set_cursor_style`). It has neither the open nor the closed hand of a drag:
/// the move cross is the nearest for both.
fn mintty_name(shape: CursorShape) -> Option<&'static str> {
    match shape {
        CursorShape::Default => None,
        CursorShape::Pointer => Some("hand"),
        CursorShape::ColResize => Some("sizewe"),
        CursorShape::RowResize => Some("sizens"),
        CursorShape::Grab | CursorShape::Grabbing | CursorShape::Move => Some("sizeall"),
        CursorShape::NwseResize => Some("sizenwse"),
        CursorShape::NeswResize => Some("sizenesw"),
        CursorShape::Text => Some("ibeam"),
    }
}

/// Whether the terminal is mintty, told from its own `TERM_PROGRAM`.
fn is_mintty() -> bool {
    static MINTTY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MINTTY.get_or_init(|| {
        std::env::var("TERM_PROGRAM").is_ok_and(|p| p.eq_ignore_ascii_case("mintty"))
    })
}

fn write_osc<W: Write>(w: &mut W, shape: CursorShape) -> std::io::Result<()> {
    write_osc_for(w, shape, is_mintty())
}

/// The `OSC 22` for `shape` (mintty's own names when `mintty`), wrapped for
/// tmux passthrough when behind tmux (unchanged otherwise).
fn write_osc_for<W: Write>(w: &mut W, shape: CursorShape, mintty: bool) -> std::io::Result<()> {
    let name = if mintty {
        mintty_name(shape)
    } else {
        shape.css_name()
    };
    let seq = match name {
        Some(name) => format!("\u{1b}]22;{name}\u{1b}\\"),
        None => "\u{1b}]22;\u{1b}\\".to_string(),
    };
    w.write_all(crate::terminal_image::passthrough::passthrough(seq).as_bytes())?;
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_names_match_wezterm_pr_8092s_supported_set() {
        assert_eq!(CursorShape::Pointer.css_name(), Some("pointer"));
        assert_eq!(CursorShape::ColResize.css_name(), Some("ew-resize"));
        assert_eq!(CursorShape::RowResize.css_name(), Some("ns-resize"));
        assert_eq!(CursorShape::Default.css_name(), None);
    }

    /// The two hands of a drag: open over a drag-only item, closed while
    /// something is carried; mintty has neither and gets its move cross.
    #[test]
    fn the_drag_hands_are_the_css_open_and_closed_hands() {
        assert_eq!(CursorShape::Grab.css_name(), Some("grab"));
        assert_eq!(CursorShape::Grabbing.css_name(), Some("grabbing"));
        let mut out = Vec::new();
        write_osc_for(&mut out, CursorShape::Grabbing, false).unwrap();
        assert_eq!(out, b"\x1b]22;grabbing\x1b\\");
        let mut m = Vec::new();
        write_osc_for(&mut m, CursorShape::Grabbing, true).unwrap();
        assert_eq!(m, b"\x1b]22;sizeall\x1b\\");
    }

    #[test]
    fn a_text_field_is_the_css_text_cursor() {
        assert_eq!(CursorShape::Text.css_name(), Some("text"));
    }

    #[test]
    fn emit_writes_a_terminated_osc_22_sequence() {
        let mut buf = Vec::new();
        emit_gated(&mut buf, CursorShape::Pointer, true).unwrap();
        assert_eq!(buf, b"\x1b]22;pointer\x1b\\");
    }

    /// Entering a boundary sends one `ew-resize`, moving along it sends
    /// nothing, leaving sends one reset; a gated terminal gets no bytes.
    #[test]
    fn the_pointer_shape_is_sent_on_a_change_only() {
        let mut out = Vec::new();
        let mut last = CursorShape::Default;
        let mut send = |shape| emit_on_change(&mut out, &mut last, shape, true).unwrap();
        assert!(send(CursorShape::ColResize));
        assert!(!send(CursorShape::ColResize));
        assert!(!send(CursorShape::ColResize));
        assert!(send(CursorShape::Default));
        assert!(!send(CursorShape::Default));
        assert_eq!(out, b"\x1b]22;ew-resize\x1b\\\x1b]22;\x1b\\");

        let mut quiet = Vec::new();
        let mut last = CursorShape::Default;
        assert!(emit_on_change(&mut quiet, &mut last, CursorShape::ColResize, false).unwrap());
        assert!(quiet.is_empty());
    }

    /// mintty drops CSS names (they read as the arrow there), so it gets its
    /// own Windows cursor names; every other terminal keeps the CSS ones.
    #[test]
    fn mintty_gets_its_own_cursor_names_and_others_keep_css() {
        let mut m = Vec::new();
        write_osc_for(&mut m, CursorShape::Pointer, true).unwrap();
        assert_eq!(m, b"\x1b]22;hand\x1b\\");
        let mut m = Vec::new();
        write_osc_for(&mut m, CursorShape::Default, true).unwrap();
        assert_eq!(m, b"\x1b]22;\x1b\\");
        let mut o = Vec::new();
        write_osc_for(&mut o, CursorShape::Pointer, false).unwrap();
        assert_eq!(o, b"\x1b]22;pointer\x1b\\");
        for shape in [
            CursorShape::ColResize,
            CursorShape::RowResize,
            CursorShape::Grab,
            CursorShape::Grabbing,
            CursorShape::Move,
            CursorShape::NwseResize,
            CursorShape::NeswResize,
            CursorShape::Text,
        ] {
            assert!(mintty_name(shape).is_some());
        }
    }

    #[test]
    fn emit_default_writes_an_empty_reset_sequence() {
        let mut buf = Vec::new();
        emit_gated(&mut buf, CursorShape::Default, true).unwrap();
        assert_eq!(buf, b"\x1b]22;\x1b\\");
    }
}
