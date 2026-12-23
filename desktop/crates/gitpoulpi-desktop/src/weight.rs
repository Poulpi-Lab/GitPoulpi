//! Bold or plain, as the terminal UI's `Modifier::BOLD` at the same place. [`set`] gives an element its
//! weight and its debug selector and, in a debug build, remembers the weight under that selector, so a
//! window test can read what the last frame drew ([`drawn_bold`]): the test text system sets every
//! weight at the same advance, so the width cannot tell. [`note_color`] does the same for a text's
//! colour (the frame's glyphs carry no selector), and [`text_probe`] for the text style a text was laid
//! out in (family, size, style, line height), read where the text sits in the element tree.

use gpui_kit::{FontWeight, Hsla, InteractiveElement, Styled};

#[cfg(debug_assertions)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashMap<String, bool>> =
        std::cell::RefCell::default();
    static COLORS: std::cell::RefCell<std::collections::HashMap<String, Hsla>> =
        std::cell::RefCell::default();
    static TEXTS: std::cell::RefCell<std::collections::HashMap<String, DrawnText>> =
        std::cell::RefCell::default();
}

/// The text style a frame laid a text out in, as [`text_probe`] read it (screen pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnText {
    /// The fonts named for what `family` does not have (`cjk_font`).
    pub fallbacks: Vec<String>,
    pub family: gpui_kit::SharedString,
    pub size: f32,
    pub italic: bool,
    pub line_height: f32,
    /// The font's ascent plus descent at that size: how tall its glyphs can be.
    pub glyph_height: f32,
    /// The weight class (400 regular, 700 bold).
    pub weight: f32,
}

/// In a debug build, remembers under `sel` the text style `window` lays text out in now (what
/// [`text_probe`] reads, for an element that lays out its child itself).
pub fn note_text(sel: &str, window: &gpui_kit::Window) {
    #[cfg(debug_assertions)]
    {
        let drawn = read_text(window);
        TEXTS.with_borrow_mut(|m| {
            m.insert(sel.to_string(), drawn);
        });
    }
    #[cfg(not(debug_assertions))]
    let _ = (sel, window);
}

#[cfg(debug_assertions)]
fn read_text(window: &gpui_kit::Window) -> DrawnText {
    let style = window.text_style();
    let rem = window.rem_size();
    let size = style.font_size.to_pixels(rem);
    let font = window.text_system().resolve_font(&style.font());
    let glyph_height =
        window.text_system().ascent(font, size) - window.text_system().descent(font, size);
    DrawnText {
        fallbacks: style
            .font_fallbacks
            .as_ref()
            .map(|f| f.fallback_list().to_vec())
            .unwrap_or_default(),
        family: style.font_family.clone(),
        size: size.as_f32(),
        italic: style.font_style == gpui_kit::FontStyle::Italic,
        line_height: style.line_height_in_pixels(rem).as_f32(),
        glyph_height: glyph_height.as_f32(),
        weight: style.font_weight.0,
    }
}

/// In a debug build, a child that takes no room and remembers under `sel` the text style the frame has
/// where it sits (put it beside the text, inside the element giving the text its style); nothing in a
/// release build.
pub fn text_probe(sel: &'static str) -> Option<gpui_kit::AnyElement> {
    #[cfg(debug_assertions)]
    {
        use gpui_kit::IntoElement as _;
        Some(
            gpui_kit::canvas(
                move |_, window, _| {
                    let drawn = read_text(window);
                    TEXTS.with_borrow_mut(|m| {
                        m.insert(sel.to_string(), drawn);
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
            .into_any_element(),
        )
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = sel;
        None
    }
}

/// The text style last read under `sel` by [`text_probe`].
pub fn drawn_text(sel: &str) -> Option<DrawnText> {
    #[cfg(debug_assertions)]
    {
        TEXTS.with_borrow(|m| m.get(sel).cloned())
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = sel;
        None
    }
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

/// `el` at `weight` under the debug selector `sel`; it reads as bold ([`drawn_bold`]) from semibold up.
pub fn set_weight<E: Styled + InteractiveElement>(
    el: E,
    sel: impl Into<String>,
    weight: FontWeight,
) -> E {
    let sel: String = sel.into();
    #[cfg(debug_assertions)]
    DRAWN.with_borrow_mut(|m| {
        m.insert(sel.clone(), weight.0 >= FontWeight::SEMIBOLD.0);
    });
    el.debug_selector(move || sel.clone()).font_weight(weight)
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
        TEXTS.with_borrow_mut(|m| m.clear());
    }
}
