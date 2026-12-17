//! Selectable, copyable text in the read-only surfaces the terminal UI paints from rich widgets
//! (`screen_text`): the help, the Activity Log, the commit details, the conversations, the review's note
//! cards. The rules are the terminal UI's:
//!
//! - a drag over the text selects it, painted in the theme's `ui.text_selection_bg`; the pointer is the
//!   I-beam over the text;
//! - `Ctrl+C` (`Cmd+C` on macOS) copies the selection, and the status line says so with the terminal UI's
//!   words ("copied the selection (...)", "copied text (...)" in a conversation);
//! - `Esc` drops the selection first, the view under it stays;
//! - a press alone selects nothing and keeps doing what a click there did; a drag is not a click (a click
//!   handler of a selectable surface asks [`dragged`] first);
//! - no double-click word selection on the plain runs (a double-click means something on some of these
//!   surfaces);
//! - the selection never moves the keyboard ([`keep_focus`] around a rich-text view, which would take it).
//!
//! The text joins the window's text selection (the toolkit's), so the rich-text views (`TextView`) and the
//! plain runs drawn here ([`SelectLine`]) select and copy alike; the window copies the runs a selection
//! covers joined by line breaks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use gitpoulpi_i18n::msg;
use gpui_kit::base::{
    GlobalState, TextSelection, TextSelectionHandle, TextSelectionRegistration, TextSelectionRun,
};
use gpui_kit::{
    App, BorderStyle, Bounds, ClipboardItem, Corners, CursorStyle, Edges, Element, ElementId,
    GlobalElementId, HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    KeystrokeEvent, LayoutId, MouseButton, MouseDownEvent, PaintQuad, Pixels, Point, SharedString,
    Styled as _, StyledText, Subscription, Window,
};

/// The terminal UI's clipboard echo (`clipboard::preview`): one line, control chars as blanks, at most 40
/// chars with an ellipsis.
pub fn preview(value: &str) -> String {
    const MAX: usize = 40;
    let flat: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX {
        return flat.to_string();
    }
    let cut: String = flat.chars().take(MAX - 1).collect();
    format!("{}\u{2026}", cut.trim_end())
}

/// The window's selected text, `None` when nothing is selected.
/// Without the blanks and the line break after the last word (the terminal UI copies rows without their
/// trailing blanks).
pub fn selected(window: &mut Window, cx: &mut App) -> Option<String> {
    let text = TextSelection::selected_text(window, cx);
    let text = text.trim_end();
    (!text.trim_start().is_empty()).then(|| text.to_string())
}

/// A drag selected text: the mouse-up that ends it is not a click. (A press clears the selection, so after
/// a plain click there is none.)
pub fn dragged(window: &mut Window, cx: &mut App) -> bool {
    TextSelection::has_selection(window, cx)
}

/// Puts the selection on the clipboard and says so in the status line (`what` names it). `false` when
/// nothing is selected.
pub fn copy(what: &str, window: &mut Window, cx: &mut App) -> bool {
    let Some(text) = selected(window, cx) else {
        return false;
    };
    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    crate::commands::status::set(cx, msg::input::copied(what, preview(&text)));
    true
}

/// The keys of a selection, ahead of everything else: `Ctrl+C` copies it, `Esc` drops it. `true` when the
/// key was taken (with no selection both keep their usual meaning).
pub fn on_key(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let ks = &event.keystroke;
    let m = &ks.modifiers;
    let copy_key = if cfg!(target_os = "macos") {
        m.platform && !m.control
    } else {
        m.control && !m.platform
    };
    match ks.key.as_str() {
        "c" if copy_key && !m.alt && !m.shift => {
            let what = if IN_CONVERSATION.get() {
                msg::item_view::NOUN_TEXT.get()
            } else {
                msg::input::WHAT_SELECTION.get()
            };
            copy(what, window, cx)
        }
        "escape" if !m.control && !m.alt && !m.shift && !m.platform => {
            if !TextSelection::has_selection(window, cx) {
                return false;
            }
            TextSelection::clear(window, cx);
            cx.refresh_windows();
            true
        }
        _ => false,
    }
}

/// Keeps the keyboard where it was across a press on the rich text inside `el` (a `TextView` takes the
/// focus for itself when a press or a drag starts on it): the terminal UI's selection never moves the
/// focus, and a click on the commit message leaves the Log with the keys. The copy and `Esc` do not need
/// the text view's focus ([`on_key`] serves them from the window's selection).
pub fn keep_focus<E: gpui_kit::InteractiveElement + gpui_kit::ParentElement>(el: E) -> E {
    keep(el, false)
}

/// [`keep_focus`] for a conversation's text (a timeline entry, a review comment): its copy is "copied text
/// (...)", the terminal UI's conversation words.
pub fn conversation<E: gpui_kit::InteractiveElement + gpui_kit::ParentElement>(el: E) -> E {
    keep(el, true)
}

fn keep<E: gpui_kit::InteractiveElement + gpui_kit::ParentElement>(el: E, talk: bool) -> E {
    fn restore(window: &mut Window, cx: &mut App) {
        if let Some(before) = KEPT.with_borrow(|k| k.clone()) {
            if window.focused(cx).as_ref() != Some(&before) {
                before.focus(window, cx);
            }
        }
    }
    el.capture_any_mouse_down(move |ev, window, cx| {
        if ev.button != MouseButton::Left {
            return;
        }
        // No double-click word (or triple-click line) selection in rich text: the terminal UI has it only
        // in the file-content views. The window's selection layer reads this latch in its bubble (its own
        // capture, which cleared it, ran first); the rich text's own multi-click never reads it, so what it
        // selected is dropped in the bubble below. The press still propagates: a double click on the
        // commit message opens Amend.
        if ev.click_count >= 2 {
            GlobalState::suppress_text_selection(cx);
        }
        IN_CONVERSATION.set(talk);
        let before = window.focused(cx);
        KEPT.with_borrow_mut(|k| *k = before);
        window.defer(cx, restore);
    })
    // The rich text's own double-click word selection ran in its bubble, before this one: dropped.
    .on_any_mouse_down(|ev, window, cx| {
        if ev.button == MouseButton::Left
            && ev.click_count >= 2
            && TextSelection::has_selection(window, cx)
        {
            TextSelection::clear(window, cx);
            cx.refresh_windows();
        }
    })
    // The text view takes the focus again when the press grows into a drag: given back on every move
    // and at the release, wherever the pointer is by then.
    .child(
        gpui_kit::canvas(
            |_, _, _| {},
            |_, _, window, _| {
                window.on_mouse_event(|ev: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() && ev.pressed_button == Some(MouseButton::Left) {
                        restore(window, cx);
                    }
                });
                window.on_mouse_event(|ev: &gpui_kit::MouseUpEvent, phase, window, cx| {
                    if phase.bubble() && ev.button == MouseButton::Left {
                        restore(window, cx);
                        KEPT.with_borrow_mut(|k| *k = None);
                    }
                });
            },
        )
        .absolute()
        .size_0(),
    )
}

thread_local! {
    /// What had the keyboard when the left button went down on a [`keep_focus`] area, until it is up.
    static KEPT: RefCell<Option<gpui_kit::FocusHandle>> = const { RefCell::new(None) };
    /// The last press on selectable text was on a conversation's (it names the copy).
    static IN_CONVERSATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// The colour each surface with a selection model of its own (the diff, the File View) last painted
    /// a selection in, by surface.
    static LIT: RefCell<HashMap<&'static str, Hsla>> = RefCell::new(HashMap::new());
}

/// `surface` (a view that keeps its own text selection) painted a selection in `color` (tests read it).
pub fn note_lit(surface: &'static str, color: Hsla) {
    LIT.with_borrow_mut(|l| l.insert(surface, color));
}

/// The colour `surface` last painted a selection in (tests).
pub fn lit_colour(surface: &str) -> Option<Hsla> {
    LIT.with_borrow(|l| l.get(surface).copied())
}

/// What a [`SelectLine`] painted in its last frame (tests read it).
#[derive(Clone)]
pub struct Painted {
    /// The run's whole text.
    pub text: String,
    /// The text painted as selected (empty when none).
    pub selected: String,
    /// The colour the selection was painted in.
    pub color: Hsla,
    layout: gpui_kit::TextLayout,
}

impl Painted {
    /// The window point in the middle of the glyph that starts at byte `index` of the run's text (`index`
    /// = the text's length: just past its end).
    pub fn point_at(&self, index: usize) -> Option<Point<Pixels>> {
        let p = self.layout.position_for_index(index)?;
        Some(Point::new(
            p.x + gpui_kit::px(1.0),
            p.y + self.layout.line_height() / 2.0,
        ))
    }

    /// The text as laid out: a run cut to its width ends with the ellipsis.
    pub fn shown(&self) -> String {
        self.layout.text()
    }

    /// How many lines the run was laid out on (a run wrapped at its width takes several).
    pub fn visual_lines(&self) -> usize {
        self.layout
            .line_layouts()
            .iter()
            .map(|l| l.wrap_boundaries().len() + 1)
            .sum()
    }

    /// Where the run was laid out, in window coordinates.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.layout.bounds()
    }
}

thread_local! {
    /// What each [`SelectLine`] painted last, by its element id.
    static PAINTED: RefCell<HashMap<String, Painted>> = RefCell::new(HashMap::new());
}

/// What the run `id` painted last, `None` when it was never painted.
pub fn painted(id: &str) -> Option<Painted> {
    PAINTED.with_borrow(|p| p.get(id).cloned())
}

/// The id of a painted run whose id starts with `prefix` and whose text contains `needle` (tests).
pub fn find_painted(prefix: &str, needle: &str) -> Option<String> {
    let mut ids: Vec<String> = PAINTED.with_borrow(|p| {
        p.iter()
            .filter(|(k, v)| k.starts_with(prefix) && v.text.contains(needle))
            .map(|(k, _)| k.clone())
            .collect()
    });
    ids.sort();
    ids.into_iter().next()
}

/// Forgets what was painted, so the next frame alone fills it again (a run no longer shown leaves it).
pub fn forget_painted() {
    PAINTED.with_borrow_mut(|p| p.clear());
}

/// The runs whose last paint showed a selection, by id, with what it covered (tests).
pub fn painted_selections() -> Vec<(String, String)> {
    let mut out: Vec<_> = PAINTED.with_borrow(|p| {
        p.iter()
            .filter(|(_, t)| !t.selected.is_empty())
            .map(|(k, v)| (k.clone(), v.selected.clone()))
            .collect()
    });
    out.sort();
    out
}

/// One run of plain, selectable text: laid out like a `StyledText` (it takes the style it inherits), the
/// selection painted under the glyphs in the theme's text selection colour, the I-beam over it.
pub struct SelectLine {
    id: ElementId,
    key: String,
    text: SharedString,
    styled: StyledText,
    order: u64,
    color: Option<Hsla>,
    row: Option<RowPart>,
}

/// A run that shares its visual row with another (a key column and its description): a selection over
/// both copies them on one line, joined by the blanks the terminal UI shows between them, not by the line
/// break that joins two runs.
#[derive(Clone)]
enum RowPart {
    /// The first cell of the row; the next one is the run `next`, `gap` blanks after it.
    Head { next: String, gap: usize },
    /// A later cell; the run `head` starts the row.
    Tail { head: String },
}

/// A selectable run `text`; `id` must be stable and unique in the window.
pub fn line(id: impl Into<SharedString>, text: impl Into<SharedString>) -> SelectLine {
    let key: SharedString = id.into();
    let text = text.into();
    SelectLine {
        id: ElementId::Name(key.clone()),
        key: key.to_string(),
        styled: StyledText::new(text.clone()),
        text,
        order: 0,
        color: None,
        row: None,
    }
}

/// What the run `id` showed as selected in its last paint (empty when nothing).
fn painted_selection(id: &str) -> String {
    PAINTED.with_borrow(|p| p.get(id).map(|t| t.selected.clone()).unwrap_or_default())
}

impl SelectLine {
    /// Where the run sits in reading order among the others of its surface: the copy joins the runs it
    /// covers in this order.
    pub fn order(mut self, order: u64) -> Self {
        self.order = order;
        self
    }

    /// Styles ranges of the text (UTF-8 offsets, in order, not overlapping).
    pub fn highlights(
        mut self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        self.styled = StyledText::new(self.text.clone()).with_highlights(highlights);
        self
    }

    /// The run starts a visual row whose next cell is the run `next`, `gap` blanks further: a selection
    /// over both copies `<this><gap blanks><next>` (the terminal UI's row), not two lines.
    pub fn row_head(mut self, next: impl Into<String>, gap: usize) -> Self {
        self.row = Some(RowPart::Head {
            next: next.into(),
            gap,
        });
        self
    }

    /// The run continues the visual row the run `head` starts (see [`Self::row_head`]).
    pub fn row_tail(mut self, head: impl Into<String>) -> Self {
        self.row = Some(RowPart::Tail { head: head.into() });
        self
    }

    /// The selection colour (the theme's `ui.text_selection_bg` by default).
    pub fn selection_color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    fn paint_range(
        layout: &gpui_kit::TextLayout,
        range: Range<usize>,
        color: Hsla,
        window: &mut Window,
    ) {
        let (Some(start), Some(end)) = (
            layout.position_for_index(range.start),
            layout.position_for_index(range.end),
        ) else {
            return;
        };
        let bounds = layout.bounds();
        let lh = layout.line_height();
        let mut quads = Vec::new();
        if start.y == end.y {
            quads.push(Bounds::from_corners(start, Point::new(end.x, end.y + lh)));
        } else {
            quads.push(Bounds::from_corners(
                start,
                Point::new(bounds.right(), start.y + lh),
            ));
            if end.y > start.y + lh {
                quads.push(Bounds::from_corners(
                    Point::new(bounds.left(), start.y + lh),
                    Point::new(bounds.right(), end.y),
                ));
            }
            quads.push(Bounds::from_corners(
                Point::new(bounds.left(), end.y),
                Point::new(end.x, end.y + lh),
            ));
        }
        for bounds in quads {
            window.paint_quad(PaintQuad {
                bounds,
                background: color.into(),
                corner_radii: Corners::default(),
                border_widths: Edges::default(),
                border_color: gpui_kit::transparent_black(),
                border_style: BorderStyle::default(),
            });
        }
    }
}

/// What a run keeps between frames: its selection participant.
struct Owned {
    handle: TextSelectionHandle,
    // A drag changes the selection without a frame of its own.
    _refresh: Subscription,
}

impl Element for SelectLine {
    type RequestLayoutState = TextSelectionHandle;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let handle = window.with_element_state(
            global_id.expect("a SelectLine has an id"),
            |kept: Option<Owned>, window| {
                let kept = kept.unwrap_or_else(|| {
                    let handle = TextSelectionHandle::new(self.text.to_string(), cx);
                    let refresh = handle.refresh_window_on_change(window, cx);
                    Owned {
                        handle,
                        _refresh: refresh,
                    }
                });
                kept.handle
                    .set_fallback_copy_text(self.text.to_string(), cx);
                // The cells of one visual row copy as one line: the head brings the rest of the row (when
                // the selection reaches it), and a later cell gives nothing of its own then.
                let me = self.key.clone();
                match self.row.clone() {
                    Some(RowPart::Head { next, gap }) => kept.handle.copy_with(
                        move |_| {
                            let own = painted_selection(&me);
                            let rest = painted_selection(&next);
                            if own.is_empty() || rest.is_empty() {
                                own
                            } else {
                                format!("{own}{}{rest}", " ".repeat(gap))
                            }
                        },
                        cx,
                    ),
                    Some(RowPart::Tail { head }) => kept.handle.copy_with(
                        move |_| {
                            if painted_selection(&head).is_empty() {
                                painted_selection(&me)
                            } else {
                                String::new()
                            }
                        },
                        cx,
                    ),
                    None => {}
                }
                (kept.handle.clone(), kept)
            },
        );
        let (layout_id, ()) = self
            .styled
            .request_layout(global_id, inspector_id, window, cx);
        (layout_id, handle)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled
            .prepaint(global_id, inspector_id, bounds, &mut (), window, cx);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let registration = TextSelectionRegistration::new(hitbox.clone(), bounds)
            .with_document_order(self.order)
            .with_text_bounds(vec![bounds])
            .with_rendered_element(handle, window, cx);
        handle.register(registration, window, cx);
        hitbox
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        handle: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        let projection = handle.update_runs(
            &[
                TextSelectionRun::new(self.text.clone(), layout.clone(), bounds)
                    .with_document_order(self.order),
            ],
            cx,
        );
        let color = self.color.unwrap_or_else(|| {
            cx.try_global::<crate::theme::Skin>().map_or(
                gpui_kit::base::Theme::global(cx).tokens.colors.selection,
                |s| s.text_selection,
            )
        });
        let mut shown = String::new();
        for range in projection.ranges().iter().flatten().cloned() {
            if let Some(t) = self.text.get(range.clone()) {
                shown.push_str(t);
            }
            Self::paint_range(&layout, range, color, window);
        }
        let before = PAINTED.with_borrow_mut(|p| {
            p.insert(
                self.key.clone(),
                Painted {
                    text: self.text.to_string(),
                    selected: shown.clone(),
                    color,
                    layout: layout.clone(),
                },
            )
        });
        if before.is_some_and(|b| b.selected != shown) {
            window.refresh();
        }
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        let pressed = hitbox.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, _| {
            if phase.capture() && ev.button == MouseButton::Left && pressed.is_hovered(window) {
                IN_CONVERSATION.set(false);
            }
        });
        // No double-click word (or triple-click line) selection here: the terminal UI's surfaces keep the
        // double-click for themselves. Called before the window's selection layer, which painted first.
        let over = hitbox.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase.bubble()
                && ev.button == MouseButton::Left
                && ev.click_count >= 2
                && over.is_hovered(window)
            {
                GlobalState::suppress_text_selection(cx);
            }
        });
        self.styled.paint(
            global_id,
            inspector_id,
            bounds,
            &mut (),
            &mut (),
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::preview;

    #[test]
    fn the_echo_is_the_terminal_uis() {
        assert_eq!(preview("  beta gamma \n"), "beta gamma");
        assert_eq!(preview("a\nb"), "a b");
        let long = "x".repeat(60);
        assert_eq!(preview(&long), format!("{}\u{2026}", "x".repeat(39)));
    }
}
