//! Bold or plain, as the terminal UI's `Modifier::BOLD` at the same place. [`set`] gives an element its
//! weight and its debug selector and, in a debug build, remembers the weight under that selector, so a
//! window test can read what the last frame drew ([`drawn_bold`]): the test text system sets every
//! weight at the same advance, so the width cannot tell. [`note_color`] does the same for a text's
//! colour (the frame's glyphs carry no selector).

use gpui_kit::{FontWeight, Hsla, InteractiveElement, Styled};

#[cfg(debug_assertions)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashMap<String, bool>> =
        std::cell::RefCell::default();
    static COLORS: std::cell::RefCell<std::collections::HashMap<String, Hsla>> =
        std::cell::RefCell::default();
}

/// `el`, bold when `bold` (the terminal UI's bold), else at the regular weight, under the debug selector
/// `sel`.
pub fn set<E: Styled + InteractiveElement>(el: E, sel: impl Into<String>, bold: bool) -> E {
    let sel: String = sel.into();
    #[cfg(debug_assertions)]
    DRAWN.with_borrow_mut(|m| {
        m.insert(sel.clone(), bold);
    });
    el.debug_selector(move || sel.clone()).font_weight(if bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    })
}

/// Remembers (debug builds) that the text drawn under `sel` has `color`; returns the colour.
pub fn note_color(sel: &str, color: Hsla) -> Hsla {
    #[cfg(debug_assertions)]
    COLORS.with_borrow_mut(|m| {
        m.insert(sel.to_string(), color);
    });
    #[cfg(not(debug_assertions))]
    let _ = sel;
    color
}

/// Whether the element last drawn under `sel` through [`set`] was bold (`None`: never drawn that way, or
/// a release build).
pub fn drawn_bold(sel: &str) -> Option<bool> {
    #[cfg(debug_assertions)]
    {
        DRAWN.with_borrow(|m| m.get(sel).copied())
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = sel;
        None
    }
}

/// The colour last noted under `sel` through [`note_color`].
pub fn drawn_color(sel: &str) -> Option<Hsla> {
    #[cfg(debug_assertions)]
    {
        COLORS.with_borrow(|m| m.get(sel).copied())
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = sel;
        None
    }
}

/// Forgets every weight and colour remembered (so an earlier frame does not answer for the next one).
pub fn forget() {
    #[cfg(debug_assertions)]
    {
        DRAWN.with_borrow_mut(|m| m.clear());
        COLORS.with_borrow_mut(|m| m.clear());
    }
}
