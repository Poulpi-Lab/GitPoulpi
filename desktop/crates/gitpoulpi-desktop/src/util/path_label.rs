//! A path drawn into the room it has: cut in the middle so the file name stays visible, the directory part
//! in the muted text colour and the file name in the normal one (the terminal UI's `file_rows::name_spans`
//! and `fit_label`). The cut is `gitpoulpi_app::path_elide::middle_by` with the real shaped width of the
//! font, the room is what the row's flex layout leaves the label (marker, LFS tag and the hover button keep
//! their place). A cut label shows its whole path in a tooltip.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gitpoulpi_app::path_elide;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, point, AnyView, App, AppContext as _, ContentMask, Context, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window,
};

thread_local! {
    /// What each label painted last (by id), for the tests: the text the row really shows.
    static PAINTED: RefCell<HashMap<String, Vec<(String, Hsla)>>> = RefCell::new(HashMap::new());
}

/// The text label `id` painted last, cut as it was.
pub fn painted(id: &str) -> Option<String> {
    PAINTED.with(|p| {
        p.borrow()
            .get(id)
            .map(|pieces| pieces.iter().map(|(t, _)| t.as_str()).collect())
    })
}

/// The pieces label `id` painted last with the colour each one was drawn in.
pub fn painted_pieces(id: &str) -> Option<Vec<(String, Hsla)>> {
    PAINTED.with(|p| p.borrow().get(id).cloned())
}

/// The sentinel a title template is split at.
const MARK: &str = "\u{1}";

/// `format(MARK)` split around the mark: the words before and after the path in a title.
pub fn around(format: impl Fn(&str) -> String) -> (String, String) {
    let t = format(MARK);
    match t.split_once(MARK) {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (t, String::new()),
    }
}

/// One path label's look and text.
#[derive(Clone)]
pub struct PathLook {
    /// The element id (also the key of [`painted`]).
    pub id: SharedString,
    /// The path as the row shows it (the whole path, or a Tree row's bare name).
    pub path: String,
    /// What follows the path and is never cut (`" <- old/name.rs"`).
    pub suffix: String,
    /// Words before and after the path in a title (`Diff (unstaged): ` ...), never cut.
    pub pre: String,
    pub post: String,
    /// The path as the tooltip names it.
    pub full: String,
    /// The directory part is muted (file lists); titles keep one colour.
    pub mute_dirs: bool,
    pub text: Hsla,
    pub muted: Hsla,
}

impl PathLook {
    /// A file row's label: the muted directories, the file name, then the rename's old name.
    pub fn row(
        id: SharedString,
        path: String,
        suffix: String,
        full: String,
        text: Hsla,
        muted: Hsla,
    ) -> Self {
        Self {
            id,
            path,
            suffix,
            pre: String::new(),
            post: String::new(),
            full,
            mute_dirs: true,
            text,
            muted,
        }
    }

    /// A pane title: words around a path, one colour.
    pub fn title(id: SharedString, path: String, pre: String, post: String, text: Hsla) -> Self {
        Self {
            id,
            full: path.clone(),
            path,
            suffix: String::new(),
            pre,
            post,
            mute_dirs: false,
            text,
            muted: text,
        }
    }
}

/// Where a shown (cut) path splits into its directory part and its name: after the last `/`.
pub fn split_dir(shown: &str) -> (&str, &str) {
    match shown.rfind('/') {
        Some(i) => shown.split_at(i + 1),
        None => ("", shown),
    }
}

/// The path cut to `max` pixels, `measure` its width.
pub fn fit(path: &str, max: f32, measure: &dyn Fn(&str) -> f32) -> String {
    path_elide::middle_by(path, max, measure)
}

/// The full-path tooltip; it shows only when the label was cut at its last paint.
struct PathTip {
    inner: AnyView,
    cut: Rc<Cell<bool>>,
}

impl Render for PathTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().when(self.cut.get(), |d| d.child(self.inner.clone()))
    }
}

/// The label as an element filling the room its parent gives it.
pub fn path_label(look: PathLook) -> impl IntoElement {
    let cut = Rc::new(Cell::new(false));
    let tip_cut = cut.clone();
    let full = look.full.clone();
    let id = look.id.clone();
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h_full()
        .tooltip(move |window, cx| {
            if tip_cut.get() {
                crate::panels::log::tips::note(&full);
            }
            let inner = crate::util::tip::guard(
                crate::util::tip::tooltip(full.clone()).build(window, cx),
                window,
                cx,
            );
            let cut = tip_cut.clone();
            cx.new(|_| PathTip { inner, cut }).into()
        })
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window: &mut Window, cx: &mut App| {
                    let style = window.text_style();
                    let font = style.font();
                    let size = style.font_size.to_pixels(window.rem_size());
                    let run_of = |len: usize, color: Hsla| TextRun {
                        len,
                        font: font.clone(),
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let measure = |text: &str| -> f32 {
                        window
                            .text_system()
                            .shape_line(
                                text.to_string().into(),
                                size,
                                &[run_of(text.len(), Hsla::default())],
                                None,
                            )
                            .width
                            .as_f32()
                    };
                    let around_w = measure(&format!("{}{}{}", look.pre, look.suffix, look.post));
                    // Never below eight digits' width (or the path itself, when shorter), as the terminal UI's
                    // `fit_label`: a tiny room clips the label instead of squeezing the name to nothing.
                    let floor = (measure("0") * 8.0).min(measure(&look.path));
                    let room = (bounds.size.width.as_f32() - around_w).max(floor);
                    let shown = fit(&look.path, room, &measure);
                    cut.set(shown != look.path);
                    let (dir, name) = if look.mute_dirs {
                        split_dir(&shown)
                    } else {
                        ("", shown.as_str())
                    };
                    let mut text = String::new();
                    let mut runs = Vec::new();
                    let mut pieces = Vec::new();
                    for (piece, color) in [
                        (look.pre.as_str(), look.text),
                        (dir, look.muted),
                        (name, look.text),
                        (look.suffix.as_str(), look.text),
                        (look.post.as_str(), look.text),
                    ] {
                        if !piece.is_empty() {
                            text.push_str(piece);
                            runs.push(run_of(piece.len(), color));
                            pieces.push((piece.to_string(), color));
                        }
                    }
                    PAINTED.with(|p| {
                        p.borrow_mut().insert(look.id.to_string(), pieces);
                    });
                    if text.is_empty() {
                        return;
                    }
                    let line = window
                        .text_system()
                        .shape_line(text.into(), size, &runs, None);
                    let lh = window.line_height();
                    let y = bounds.origin.y + (bounds.size.height - lh) / 2.0;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        let _ = line.paint(
                            point(bounds.origin.x, y.max(bounds.origin.y)),
                            lh,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    });
                },
            )
            .size_full(),
        )
}

/// A plain text tooltip of an owned `text` (tests read it through `tips::last_shown`).
pub fn owned_tip(text: String) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        crate::panels::log::tips::note(&text);
        crate::util::tip::guard(
            crate::util::tip::tooltip(text.clone()).build(window, cx),
            window,
            cx,
        )
    }
}

/// A plain text tooltip.
pub fn text_tip(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        crate::panels::log::tips::note(text);
        crate::util::tip::guard(
            crate::util::tip::tooltip(text).build(window, cx),
            window,
            cx,
        )
    }
}
