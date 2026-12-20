//! Movable and resizable dialogs, as the terminal UI's `dialog_kit::frame` (`Win::movable` / `Win::resizable`):
//!
//! * **Mouse**: drag the title bar to move (the open hand, the closed hand while it moves); a resizable
//!   dialog also resizes by its four edges and four corners (their resize arrows), never under its minimum
//!   nor past the window. A double click on the title bar puts the dialog back at its own size and place.
//!   A drag goes on outside the dialog; the close cross keeps its press. The dialog stays whole inside the
//!   window, a window made smaller included.
//! * **Keyboard twin**: `Ctrl+N m` (or the palette row) starts the *arrange* mode on the dialog on top:
//!   arrows move, Shift+arrows resize (resizable ones), `0` resets, Enter or Esc leave it. The palette has
//!   a reset row too.
//! * **Where it is kept**: `ui.dialog_geometry` (`session`, the default: kept while the app runs; `saved`:
//!   also written to one file and restored at the next launch; `never`: forgotten as soon as the dialog
//!   closes). One setting for every dialog, each dialog keyed by its own id.
//!
//! The toolkit's dialog only has a top margin and a width, so the place is the surface's margins, its size
//! the dialog's width and height. A dialog adopts the frame with `.movable(..)` / `.resizable(..)` in its
//! `open_dialog` closure in place of `.content(..)`.
//!
//! * **The body follows the size** (the terminal's body follows the window rect): a resizable dialog's view
//!   takes [`FrameFill::fills_frame`] on its root (or [`FrameFill::frame_body`] when the root has a height
//!   of its own) and its scrolling body [`FrameFill::frame_body`] in place of a fixed height. At the
//!   dialog's own size nothing changes; once the user sizes it, the body takes the room given or taken.
//! * **The grips lie outside the content**: over the border and just past it, painted above the dialog
//!   (deferred, so the surface's clip does not cut them), so a scrollbar at the dialog's edge keeps its
//!   press. Only the dialog on top has them; a dialog flush with the window's edge has that grip moved in.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_config::DialogGeometry;
use gpui_kit::component::dialog::{Dialog, DialogEntrance};
use gpui_kit::{
    canvas, deferred, div, px, App, AppContext as _, Bounds, Context, Global,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point, Render,
    SharedString, StatefulInteractiveElement as _, Styled, Window,
};

/// A terminal cell in pixels at zoom 1: the unit of the terminal's minimum sizes and arrange steps.
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 18.0;
/// What one arrow key moves or resizes by in the arrange mode (the terminal's `KEY_STEP_X` / `KEY_STEP_Y`).
const KEY_STEP_X: f32 = 2.0 * CELL_W;
const KEY_STEP_Y: f32 = CELL_H;
/// Height of the title bar a press takes hold of, in pixels at zoom 1.
const BAR_H: f32 = 40.0;
/// Room kept on the right for the close cross, which keeps its press.
const CLOSE_W: f32 = 44.0;
/// How thick the edge grips of a resizable dialog are.
const EDGE: f32 = 6.0;
/// The dialog's border, between its surface and its content.
const BORDER: f32 = 1.0;

/// A dialog's place and size, in window pixels (the surface).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geo {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The size was set by the user: the dialog is that big, not as big as its content.
    pub sized: bool,
}

impl Geo {
    /// Whole inside the window (never bigger than the toolkit lets a dialog be), at least `min`.
    fn clamped(mut self, area: Area, min: (f32, f32)) -> Self {
        self.w = self.w.max(min.0.min(area.max_w)).min(area.max_w);
        self.h = self.h.max(min.1.min(area.max_h)).min(area.max_h);
        self.x = self.x.clamp(0.0, (area.w - self.w).max(0.0));
        self.y = self.y.clamp(0.0, (area.h - self.h).max(0.0));
        self
    }

    /// The edges a resize moves stopped at the window's edges, so a resize past them keeps the other edges
    /// where they are (a move clamp would push the dialog instead).
    fn edges_in(mut self, view: Area) -> Self {
        if self.x < 0.0 {
            self.w += self.x;
            self.x = 0.0;
        }
        if self.y < 0.0 {
            self.h += self.y;
            self.y = 0.0;
        }
        self.w = self.w.min(view.w - self.x);
        self.h = self.h.min(view.h - self.y);
        self
    }
}

/// The window a dialog lives in: its size, and the largest a dialog may be in it (the toolkit keeps its edge
/// margin clear around a dialog: a bigger one would be cut by the toolkit, not by the frame).
#[derive(Debug, Clone, Copy)]
struct Area {
    w: f32,
    h: f32,
    max_w: f32,
    max_h: f32,
}

impl Area {
    fn of(window: &Window, cx: &App) -> Self {
        use gpui_kit::component::ActiveTheme as _;
        let (w, h) = view_of(window);
        let margin = cx.theme().spacing_tokens().lg.as_f32() * 2.0;
        Area {
            w,
            h,
            max_w: (w - margin).max(0.0),
            max_h: (h - margin).max(0.0),
        }
    }
}

/// The part of the frame a press can take hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    Title,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Grip {
    /// The grip moves the dialog's left edge, its top edge, its right edge, its bottom edge.
    fn edges(self) -> (bool, bool, bool, bool) {
        match self {
            Grip::Title => (false, false, false, false),
            Grip::Left => (true, false, false, false),
            Grip::Right => (false, false, true, false),
            Grip::Top => (false, true, false, false),
            Grip::Bottom => (false, false, false, true),
            Grip::TopLeft => (true, true, false, false),
            Grip::TopRight => (false, true, true, false),
            Grip::BottomLeft => (true, false, false, true),
            Grip::BottomRight => (false, false, true, true),
        }
    }

    /// The arrow the grip shows.
    fn cursor(self) -> gpui_kit::CursorStyle {
        use gpui_kit::CursorStyle as C;
        match self {
            Grip::Title => crate::util::grab::HOVER,
            Grip::Left | Grip::Right => C::ResizeColumn,
            Grip::Top | Grip::Bottom => C::ResizeRow,
            Grip::TopLeft | Grip::BottomRight => C::ResizeUpLeftDownRight,
            Grip::TopRight | Grip::BottomLeft => C::ResizeUpRightDownLeft,
        }
    }
}

/// How a dialog adopts the frame (the terminal's `Win`).
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    id: &'static str,
    /// `Some((cols, rows))`: resizable, never smaller than that many terminal cells.
    min: Option<(u16, u16)>,
    /// The dialog is centred in the window by the toolkit.
    centered: bool,
}

impl Frame {
    /// Move only (a small prompt or question whose size follows its text).
    pub const fn movable(id: &'static str) -> Self {
        Self {
            id,
            min: None,
            centered: false,
        }
    }

    /// Move and resize, never smaller than `cols` x `rows` terminal cells.
    pub const fn resizable(id: &'static str, cols: u16, rows: u16) -> Self {
        Self {
            id,
            min: Some((cols, rows)),
            centered: false,
        }
    }

    /// The toolkit centres this dialog (`Dialog::centered`).
    pub const fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// Whether the toolkit centres this dialog (the caller asks `Dialog::centered` too).
    pub const fn is_centered(&self) -> bool {
        self.centered
    }

    fn min_px(&self) -> (f32, f32) {
        let (c, r) = self.min.unwrap_or((1, 1));
        (
            zpx(f32::from(c) * CELL_W).as_f32(),
            zpx(f32::from(r) * CELL_H).as_f32(),
        )
    }
}

/// A dialog as the last paint registered it.
#[derive(Debug, Clone, Copy)]
struct Live {
    id: &'static str,
    /// Where the surface was drawn.
    rect: Geo,
    min: Option<(f32, f32)>,
    /// The toolkit centres it in the window.
    centered: bool,
}

struct Drag {
    id: &'static str,
    grip: Grip,
    start_mouse: Point<Pixels>,
    start: Geo,
}

#[derive(Default)]
struct Store {
    geos: HashMap<&'static str, Geo>,
    /// Ids kept only while the dialog is open (`never`).
    ephemeral: HashSet<&'static str>,
    /// The saved file has been read (once per process).
    loaded: bool,
    /// The open dialogs, the one on top last.
    live: Vec<Live>,
    /// Dialogs on their way out (their exit transition still paints them): never the dialog on top again,
    /// so a palette row that runs as the palette closes arranges the dialog under it.
    leaving: HashSet<&'static str>,
    drag: Option<Drag>,
    arrange: Option<&'static str>,
    /// The margin offsets the last render gave each dialog, and from them where its top stands with none
    /// (the toolkit snaps a tall dialog to the window's edge margin, so the default is read, not computed).
    applied_top: HashMap<&'static str, f32>,
    /// The readings fed back into the next frame's margins (the default top, the drawn width and height),
    /// see [`Settled`].
    settled: HashMap<(&'static str, Reading), Settled>,
    /// The framed dialogs this render built, in the toolkit's layer order (the one on top last). The
    /// toolkit calls every builder before it lays any dialog out, so a dialog's content reads here whether
    /// it is on top; the first paint clears it for the next render.
    pass: Vec<&'static str>,
}

impl Global for Store {}

fn store(cx: &mut App) -> &mut Store {
    if !cx.has_global::<Store>() {
        cx.set_global(Store::default());
    }
    cx.global_mut::<Store>()
}

/// `ui.dialog_geometry` (the config's `DialogGeometry`, `session` by default).
fn mode(cx: &App) -> DialogGeometry {
    if cx.has_global::<crate::prefs::PrefsStore>() {
        crate::prefs::PrefsStore::get(cx).ui().dialog_geometry
    } else {
        DialogGeometry::default()
    }
}

// -- the saved file ------------------------------------------------------------------------------------

/// The file `saved` keeps every dialog's geometry in: its own, as the terminal's counts cells.
fn saved_path() -> Option<PathBuf> {
    gitpoulpi_config::ConfigPaths::discover()
        .map(|p| p.data_dir().join("dialog_geometry_desktop.txt"))
}

/// `id x y w h sized` per line.
fn parse_saved(text: &str) -> HashMap<String, Geo> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [id, x, y, w, h, sized] = parts[..] else {
            continue;
        };
        if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (x.parse(), y.parse(), w.parse(), h.parse()) {
            out.insert(
                id.to_string(),
                Geo {
                    x,
                    y,
                    w,
                    h,
                    sized: sized == "1",
                },
            );
        }
    }
    out
}

fn render_saved(geos: &HashMap<&'static str, Geo>) -> String {
    let mut ids: Vec<&&str> = geos.keys().collect();
    ids.sort();
    ids.into_iter()
        .map(|id| {
            let g = geos[*id];
            format!(
                "{id} {} {} {} {} {}\n",
                g.x,
                g.y,
                g.w,
                g.h,
                u8::from(g.sized)
            )
        })
        .collect()
}

/// Reads the saved file once, in `saved` mode; what the session already holds wins.
fn load_saved(cx: &mut App) {
    if store(cx).loaded {
        return;
    }
    store(cx).loaded = true;
    let Some(path) = saved_path() else { return };
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let known: HashMap<String, &'static str> = KNOWN.iter().map(|k| (k.to_string(), *k)).collect();
    for (id, geo) in parse_saved(&text) {
        if let Some(id) = known.get(&id) {
            store(cx).geos.entry(*id).or_insert(geo);
        }
    }
}

/// Writes every kept (not `never`) geometry to the one file.
fn persist(cx: &mut App) {
    let Some(path) = saved_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = gitpoulpi_config::secure_fs::create_private_dir_all(dir);
    }
    let s = store(cx);
    let kept: HashMap<&'static str, Geo> = s
        .geos
        .iter()
        .filter(|(id, _)| !s.ephemeral.contains(*id))
        .map(|(id, g)| (*id, *g))
        .collect();
    let _ = gitpoulpi_config::secure_fs::write_private(&path, render_saved(&kept).as_bytes());
}

/// Every id a dialog adopts the frame with (a saved id of another build is ignored).
const KNOWN: &[&str] = &[
    "confirm",
    "conflict_popup",
    "tag_delete",
    "gone_tags",
    "reword",
    "ai_popup",
    "ai_sent",
    "clone",
    "form",
    "help",
    "about",
    "folder_picker",
    "issue_flow",
    "flow",
    "meta_picker",
    "group_run",
    "jobs",
    "activity_log",
    "undo_history",
    "workspace_search",
    "workspace_form",
    "updates",
    "keys_capture",
    "palette",
    "picker",
];

// -- what is kept ----------------------------------------------------------------------------------------

/// Whether the user gave dialog `id` its size (a grip or Shift+arrows): its body then fills the frame
/// (a body with no fixed height, such as a pane that is as tall as its text, reads it to grow).
pub fn is_sized(cx: &mut App, id: &'static str) -> bool {
    geo_of(cx, id).is_some_and(|g| g.sized)
}

/// Where dialog `id` was put, `None` until it is moved or resized.
pub fn geo_of(cx: &mut App, id: &'static str) -> Option<Geo> {
    if mode(cx) == DialogGeometry::Saved {
        load_saved(cx);
    }
    store(cx).geos.get(id).copied()
}

/// Keeps `geo` for `id` (`never`: only while the dialog is open).
fn set_geo(cx: &mut App, id: &'static str, geo: Geo) {
    let never = mode(cx) == DialogGeometry::Never;
    let s = store(cx);
    s.geos.insert(id, geo);
    if never {
        s.ephemeral.insert(id);
    } else {
        s.ephemeral.remove(id);
    }
}

/// Puts dialog `id` back at its default place and size.
pub fn reset(cx: &mut App, id: &'static str) {
    let saved = mode(cx) == DialogGeometry::Saved;
    let s = store(cx);
    s.geos.remove(id);
    s.ephemeral.remove(id);
    if saved {
        persist(cx);
    }
}

/// A dialog closed: it leaves the open ones, and `never` forgets where it was.
fn closed(cx: &mut App, id: &'static str) {
    let s = store(cx);
    s.live.retain(|l| l.id != id);
    s.leaving.remove(id);
    if s.arrange == Some(id) {
        s.arrange = None;
    }
    if s.ephemeral.remove(id) {
        s.geos.remove(id);
    }
}

/// The dialog on top is closing: from now on the one under it is the dialog on top (the palette calls it
/// before it runs a row, as the row may be "arrange" or "reset" of the dialog under it).
pub fn top_leaves(cx: &mut App) {
    let s = store(cx);
    if let Some(l) = s.live.pop() {
        s.leaving.insert(l.id);
        if s.arrange == Some(l.id) {
            s.arrange = None;
        }
    }
}

/// A dialog that left opens again before its exit transition ended: it is a dialog on top again.
pub fn opens_again(cx: &mut App, id: &'static str) {
    store(cx).leaving.remove(id);
}

// -- the arrange mode ------------------------------------------------------------------------------------

/// Starts the arrange mode on the dialog on top. `false`: none is open.
pub fn arrange_top(window: &mut Window, cx: &mut App) -> bool {
    let s = store(cx);
    s.drag = None;
    let Some(id) = s.live.last().map(|l| l.id) else {
        return false;
    };
    s.arrange = Some(id);
    window.refresh();
    true
}

/// Puts the dialog on top back at its default place and size. `false`: none is open.
pub fn reset_top(window: &mut Window, cx: &mut App) -> bool {
    let Some(id) = store(cx).live.last().map(|l| l.id) else {
        return false;
    };
    store(cx).drag = None;
    reset(cx, id);
    window.refresh();
    true
}

/// The id of the dialog on top.
pub fn top_id(cx: &mut App) -> Option<&'static str> {
    store(cx).live.last().map(|l| l.id)
}

/// Whether `at` (window pixels) lies on the dialog on top, its edge grips included.
pub fn on_top_dialog(at: Point<Pixels>, cx: &mut App) -> bool {
    let Some(l) = store(cx).live.last().copied() else {
        return false;
    };
    let m = zpx(EDGE).as_f32() + BORDER;
    let (x, y) = (at.x.as_f32(), at.y.as_f32());
    x >= l.rect.x - m
        && x <= l.rect.x + l.rect.w + m
        && y >= l.rect.y - m
        && y <= l.rect.y + l.rect.h + m
}

/// Where the dialog on top was drawn (`x, y, w, h`, window pixels) and whether the toolkit centres it in
/// the window (the terminal UI's `dialog_kit::centered`).
pub fn top_place(cx: &mut App) -> Option<((f32, f32, f32, f32), bool)> {
    store(cx)
        .live
        .last()
        .map(|l| ((l.rect.x, l.rect.y, l.rect.w, l.rect.h), l.centered))
}

/// Whether a framed dialog is open.
pub fn any_live(cx: &mut App) -> bool {
    !store(cx).live.is_empty()
}

/// [`any_live`] where the app is only read.
pub fn any_live_in(cx: &App) -> bool {
    cx.try_global::<Store>().is_some_and(|s| !s.live.is_empty())
}

/// Whether the arrange mode is on.
pub fn is_arranging(cx: &mut App) -> bool {
    store(cx).arrange.is_some()
}

/// A key while the arrange mode is on. `true`: the frame took it (every key is taken, as in the terminal).
pub fn on_key(ks: &gpui_kit::Keystroke, window: &mut Window, cx: &mut App) -> bool {
    let Some(id) = store(cx).arrange else {
        return false;
    };
    let Some(live) = store(cx).live.iter().find(|l| l.id == id).copied() else {
        store(cx).arrange = None;
        return false;
    };
    let shift = ks.modifiers.shift;
    let (dx, dy) = match ks.key.as_str() {
        "left" => (-KEY_STEP_X, 0.0),
        "right" => (KEY_STEP_X, 0.0),
        "up" => (0.0, -KEY_STEP_Y),
        "down" => (0.0, KEY_STEP_Y),
        "0" => {
            reset(cx, id);
            window.refresh();
            return true;
        }
        "enter" | "escape" => {
            store(cx).arrange = None;
            if mode(cx) == DialogGeometry::Saved {
                persist(cx);
            }
            window.refresh();
            return true;
        }
        _ => return true,
    };
    let (dx, dy) = (zpx(dx).as_f32(), zpx(dy).as_f32());
    let view = Area::of(window, cx);
    let min = live.min.unwrap_or((1.0, 1.0));
    let mut g = live.rect;
    if shift && live.min.is_some() {
        g.w += dx;
        g.h += dy;
        g.sized = true;
    } else if !shift {
        g.x += dx;
        g.y += dy;
    } else {
        return true;
    }
    set_geo(cx, id, g.clamped(view, min));
    window.refresh();
    true
}

fn view_of(window: &Window) -> (f32, f32) {
    let s = window.viewport_size();
    (s.width.as_f32(), s.height.as_f32())
}

// -- the dialog ----------------------------------------------------------------------------------------------

/// What a drag of a grip carries: nothing, the move is read from the pointer. Its end (the ghost going
/// away) ends the gesture.
struct Held;

struct Ghost;

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_0()
    }
}

/// The state that lives as long as the dialog is drawn: its going away is the dialog closing.
struct Open;

/// Gives `dialog` its frame: its place and size, and, laid under `view`, the title bar and (resizable) the
/// grips. `view` is the dialog's content; its first row is the one that carries the title.
pub fn attach<V>(dialog: Dialog, frame: Frame, view: V, window: &Window, cx: &mut App) -> Dialog
where
    V: IntoElement + Clone + 'static,
{
    let id = frame.id;
    let mut dialog = dialog;
    {
        let s = store(cx);
        // A render that was never painted leaves its list behind: keep it from growing.
        if s.pass.len() > 64 {
            s.pass.clear();
        }
        s.pass.push(id);
    }
    store(cx).applied_top.remove(id);
    if let Some(mut g) = geo_of(cx, id) {
        let (vw, vh) = view_of(window);
        let area = Area::of(window, cx);
        // A dialog at its own size is as big as it was last drawn (its content may have grown since the
        // place was kept): that is the size that must fit in the window.
        if !g.sized {
            if let Some(l) = store(cx).live.iter().find(|l| l.id == id) {
                (g.w, g.h) = (l.rect.w, l.rect.h);
            }
        }
        let g = g.clamped(area, frame.min_px());
        // The toolkit centres a dialog on its width and puts it a tenth of the window down (or centres it
        // on its height): the margins carry the rest.
        let top_default = store(cx)
            .settled
            .get(&(id, Reading::Top))
            .map(|r| r.kept)
            .unwrap_or(if frame.centered {
                (vh - g.h) / 2.0
            } else {
                vh / 10.0
            });
        let left_default = (vw - g.w) / 2.0;
        if g.sized {
            dialog = dialog.w(px(g.w)).h(px(g.h));
        }
        // The toolkit's opening slide moves the top it puts the dialog at in every frame, and the margin is
        // worked out from the top read in the frame before: the dialog the user placed would bounce while it
        // slides in (and on its way out). It fades in and out where it was put instead.
        dialog = dialog.entrance(DialogEntrance::Fade);
        dialog = dialog.ml(px(g.x - left_default));
        dialog = dialog.mt(px(g.y - top_default));
        store(cx).applied_top.insert(id, g.y - top_default);
    }
    dialog.content(move |content, window, cx| {
        // The frame's state dies with the dialog: that is when `never` forgets and the open list drops it.
        let key = SharedString::from(format!("dialog-frame-{id}"));
        window.use_keyed_state(key, cx, |_, cx| {
            cx.on_release(move |_: &mut Open, cx| closed(cx, id))
                .detach();
            Open
        });
        let arranging = store(cx).arrange == Some(id);
        let skin = cx.global::<crate::theme::Skin>().clone();
        let resizable = frame.min.is_some();
        let on_top = store(cx).pass.last() == Some(&id);
        let room = room_outside(cx, id, window);
        content
            .relative()
            // The view below may be squeezed under its content's height once the user sizes the dialog.
            .min_h_0()
            .child(
                canvas(
                    move |b, window, cx| record(cx, frame, b, window.scale_factor()),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(grip(id, Grip::Title))
            .child(view.clone())
            .children(crate::commands::dialog_badges::overlay(id, cx))
            .when_resizable(resizable && on_top, id, room)
            .when(arranging, |d| {
                let hint = gitpoulpi_i18n::msg::dialog_frame::arrange_hint("Enter");
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_2()
                        .border_color(skin.warning)
                        .child(
                            div()
                                .debug_selector(|| "dialog-arrange-banner".to_string())
                                .absolute()
                                .bottom_0()
                                .left(zpx(12.0))
                                .px(zpx(6.0))
                                .bg(skin.bg)
                                .text_xs()
                                .text_color(skin.warning)
                                .child(SharedString::from(format!(" {hint} "))),
                        ),
                )
            })
    })
}

use gpui_kit::prelude::FluentBuilder as _;

/// The shrink factor of a body that follows the frame (and of the parts around it), against the fixed
/// rows' 1.
const BODY_SHRINK: f32 = 10_000.0;

/// How a resizable dialog's view follows the frame's size (the terminal's body follows the window rect).
pub trait FrameFill: Styled + Sized {
    /// The view's root, or a part between it and the body: as tall as its content at the dialog's own size,
    /// as tall as the room it is given once the user sized the dialog (squeezed, it gives the room before
    /// the fixed rows beside it, as [`FrameFill::frame_body`]).
    fn fills_frame(self) -> Self {
        self.flex_grow(1.0).flex_shrink(BODY_SHRINK).min_h_0()
    }

    /// A part that scrolls (a list, a text area, a preview), or a root with a height of its own: `height`
    /// at the dialog's own size, then it takes whatever room the user gives or takes. Squeezed, it gives
    /// the room alone: a flex item gives in proportion to its shrink factor times its height, so the
    /// fixed rows beside it (a title, a footer) keep theirs.
    ///
    /// The height is the item's own (not only its flex basis): the dialog at its own size is then measured
    /// with it, never with the whole content of what scrolls inside.
    fn frame_body(self, height: impl Into<gpui_kit::Length>) -> Self {
        let mut me = self;
        me.style().size.height = Some(height.into());
        me.flex_grow(1.0).flex_shrink(BODY_SHRINK).min_h_0()
    }
}

impl<T: Styled> FrameFill for T {}

/// How far each edge grip is moved in by what the window lacks outside the dialog, so a dialog flush with
/// the window's edge can still be taken by that edge.
#[derive(Debug, Clone, Copy, Default)]
struct Room {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

fn room_outside(cx: &mut App, id: &'static str, window: &Window) -> Room {
    let Some(live) = store(cx).live.iter().find(|l| l.id == id).copied() else {
        return Room::default();
    };
    let (vw, vh) = view_of(window);
    let edge = zpx(EDGE).as_f32();
    let r = live.rect;
    Room {
        left: (edge - r.x).max(0.0),
        top: (edge - r.y).max(0.0),
        right: (edge - (vw - r.x - r.w)).max(0.0),
        bottom: (edge - (vh - r.y - r.h)).max(0.0),
    }
}

/// A small extension so the grips read as one step of the chain.
trait ResizeGrips: Sized {
    fn when_resizable(self, resizable: bool, id: &'static str, room: Room) -> Self;
}

impl ResizeGrips for gpui_kit::component::dialog::DialogContent {
    fn when_resizable(self, resizable: bool, id: &'static str, room: Room) -> Self {
        if !resizable {
            return self;
        }
        // Painted after every dialog: the surface's clip would cut what lies past the border, and the grips
        // stay out of the content so a scrollbar at the edge keeps its press. The corners last: they win
        // where they overlap an edge.
        self.child(deferred(
            div().absolute().inset_0().children(
                [
                    Grip::Left,
                    Grip::Right,
                    Grip::Top,
                    Grip::Bottom,
                    Grip::TopLeft,
                    Grip::TopRight,
                    Grip::BottomLeft,
                    Grip::BottomRight,
                ]
                .map(|g| edge_grip(id, g, room)),
            ),
        ))
    }
}

/// A reading the next frame's margins are worked out from, so it may not take every value it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Reading {
    /// Where the toolkit puts the dialog's top with no margin.
    Top,
    Width,
    Height,
}

/// A reading that settles: the value kept and the one kept before it.
///
/// The toolkit snaps every edge to a device pixel. At a fractional scale (1.6: a device pixel is 0.625 of
/// a logical one) the margin worked out from a reading moves the snapped edge, which changes the next
/// reading, which moves the margin back: the reading flipped between two values a device pixel apart,
/// frame after frame, and a dialog the user had placed went up and down by a device pixel or two with
/// every redraw (the text cursor's blink, twice a second, for as long as the palette stayed open). A
/// reading that comes back to the value kept before the current one, within the snapping's slack, is that
/// flip: the current value stays. Any other reading is taken, so a reading that converges (the end of a
/// slide, a resized window) still ends exact.
#[derive(Debug, Clone, Copy)]
struct Settled {
    kept: f32,
    before: Option<f32>,
}

/// How far apart (in device pixels) two readings of the same place may be from the snapping alone.
const SNAP_SLACK: f32 = 2.0;

fn settle(store: &mut Store, key: (&'static str, Reading), new: f32, scale: f32) -> f32 {
    let near = |a: f32, b: f32, dp: f32| (a - b).abs() * scale <= dp + 0.01;
    match store.settled.get_mut(&key) {
        Some(r) if r.before.is_some_and(|b| near(new, b, 0.0)) && near(new, r.kept, SNAP_SLACK) => {
            r.kept
        }
        Some(r) => {
            if !near(new, r.kept, 0.0) {
                r.before = Some(r.kept);
                r.kept = new;
            }
            new
        }
        None => {
            store.settled.insert(
                key,
                Settled {
                    kept: new,
                    before: None,
                },
            );
            new
        }
    }
}

/// Where the surface was drawn: what a drag starts from and the arrange mode steps from.
///
/// The default top and the size are read back from this drawing and fed into the next frame's margins
/// ([`attach`]): they settle ([`Settled`]).
fn record(cx: &mut App, frame: Frame, b: Bounds<Pixels>, scale: f32) {
    // The content sits inside the surface's border.
    let mut rect = Geo {
        x: b.origin.x.as_f32() - BORDER,
        y: b.origin.y.as_f32() - BORDER,
        w: b.size.width.as_f32() + 2.0 * BORDER,
        h: b.size.height.as_f32() + 2.0 * BORDER,
        sized: false,
    };
    {
        let s = store(cx);
        rect.w = settle(s, (frame.id, Reading::Width), rect.w, scale);
        rect.h = settle(s, (frame.id, Reading::Height), rect.h, scale);
    }
    let live = Live {
        id: frame.id,
        rect,
        min: frame.min.map(|_| frame.min_px()),
        centered: frame.centered,
    };
    // The `Ctrl+N` badges: the controls the content records from here on are this dialog's.
    let surface = Bounds::new(
        Point::new(px(rect.x), px(rect.y)),
        gpui_kit::size(px(rect.w), px(rect.h)),
    );
    crate::commands::dialog_badges::begin(frame.id, b, surface, cx);
    let s = store(cx);
    // The layout of this render is done: the next render builds its own list.
    s.pass.clear();
    // A dialog on its way out is painted until its exit transition ends; it is no longer open.
    if s.leaving.contains(frame.id) {
        return;
    }
    let applied = s.applied_top.get(frame.id).copied().unwrap_or(0.0);
    settle(s, (frame.id, Reading::Top), rect.y - applied, scale);
    match s.live.iter_mut().find(|l| l.id == frame.id) {
        Some(l) => *l = live,
        None => s.live.push(live),
    }
}

/// An edge or corner grip, laid against the content: over the border and `EDGE` past it, moved in by what
/// the window lacks (`room`, from [`room_outside`]). It takes the press from what lies under it (the
/// backdrop would close the dialog).
fn edge_grip(id: &'static str, which: Grip, room: Room) -> impl IntoElement {
    let out = zpx(EDGE).as_f32() + BORDER;
    let el = grip_el(id, which).occlude();
    let corner = px(out);
    let (l, t, r, b) = (
        px(room.left - out),
        px(room.top - out),
        px(room.right - out),
        px(room.bottom - out),
    );
    let el = match which {
        Grip::Title => el,
        Grip::Left => el.top_0().bottom_0().left(l).w(px(out)),
        Grip::Right => el.top_0().bottom_0().right(r).w(px(out)),
        Grip::Top => el.left_0().right_0().top(t).h(px(out)),
        Grip::Bottom => el.left_0().right_0().bottom(b).h(px(out)),
        Grip::TopLeft => el.left(l).top(t).size(corner),
        Grip::TopRight => el.right(r).top(t).size(corner),
        Grip::BottomLeft => el.left(l).bottom(b).size(corner),
        Grip::BottomRight => el.right(r).bottom(b).size(corner),
    };
    // The arrow, and its marker for the pointer tests (`grab::under_pointer`).
    let el = el
        .cursor(which.cursor())
        .child(crate::util::grab::shape_probe(which.cursor()));
    with_gesture(el, id, which)
}

/// The title bar along the top, left of the close cross.
fn grip(id: &'static str, which: Grip) -> impl IntoElement {
    let el = grip_el(id, which)
        .top_0()
        .left_0()
        .right(zpx(CLOSE_W))
        .h(zpx(BAR_H))
        .grab_hover();
    with_gesture(el, id, which)
}

fn grip_el(id: &'static str, which: Grip) -> gpui_kit::Stateful<gpui_kit::Div> {
    let name = format!("dialog-{}-{id}", grip_name(which));
    div()
        .id(SharedString::from(name.clone()))
        .debug_selector(move || name.clone())
        .absolute()
}

/// The press and the drag of a grip.
fn with_gesture(
    el: gpui_kit::Stateful<gpui_kit::Div>,
    id: &'static str,
    which: Grip,
) -> impl IntoElement {
    el.on_mouse_down(MouseButton::Left, move |ev, window, cx| {
        // A double click on the title bar: the dialog's own size and place again.
        if which == Grip::Title && ev.click_count >= 2 {
            let s = store(cx);
            s.arrange = None;
            s.drag = None;
            reset(cx, id);
            window.refresh();
            return;
        }
        let s = store(cx);
        s.arrange = None;
        let Some(live) = s.live.iter().find(|l| l.id == id).copied() else {
            return;
        };
        let start = geo_of_live(cx, id, live);
        store(cx).drag = Some(Drag {
            id,
            grip: which,
            start_mouse: ev.position,
            start,
        });
    })
    .on_drag(Held, move |_, _, window, cx| {
        // The title bar carries the dialog (the closed hand while it moves); the edges and corners resize it
        // and keep their arrows.
        if which == Grip::Title {
            crate::util::grab::held(window, cx);
        }
        cx.new(|cx: &mut Context<Ghost>| {
            // The ghost goes away when the drag ends: the gesture ends, and `saved` writes the file.
            cx.on_release(|_: &mut Ghost, cx| end_drag(cx)).detach();
            Ghost
        })
    })
    .on_drag_move::<Held>(move |ev, window, cx| {
        let Some(d) = store(cx)
            .drag
            .as_ref()
            .filter(|d| d.id == id && d.grip == which)
        else {
            return;
        };
        let (start, from) = (d.start, d.start_mouse);
        let live = store(cx).live.iter().find(|l| l.id == id).copied();
        let min = live.and_then(|l| l.min).unwrap_or((1.0, 1.0));
        let (dx, dy) = (
            (ev.event.position.x - from.x).as_f32(),
            (ev.event.position.y - from.y).as_f32(),
        );
        let view = Area::of(window, cx);
        let g = if which == Grip::Title {
            Geo {
                x: start.x + dx,
                y: start.y + dy,
                ..start
            }
        } else {
            resized(start, which, (dx, dy), min, view)
        };
        set_geo(cx, id, g.clamped(view, min));
        window.refresh();
    })
}

/// `start` resized by grip `which` moved by `(dx, dy)`: only the grip's edges move, never under `min`, never
/// past the window's edges (the other edges stay where they are).
fn resized(start: Geo, which: Grip, (dx, dy): (f32, f32), min: (f32, f32), view: Area) -> Geo {
    let (left, top, right, bottom) = which.edges();
    let (mut x0, mut y0) = (start.x, start.y);
    let (mut x1, mut y1) = (start.x + start.w, start.y + start.h);
    if left {
        x0 = (x0 + dx).max(0.0).min(x1 - min.0.min(x1));
    }
    if right {
        x1 = (x1 + dx).min(view.w).max(x0 + min.0.min(view.w - x0));
    }
    if top {
        y0 = (y0 + dy).max(0.0).min(y1 - min.1.min(y1));
    }
    if bottom {
        y1 = (y1 + dy).min(view.h).max(y0 + min.1.min(view.h - y0));
    }
    // Never bigger than a dialog may be: the moved edge gives way.
    if x1 - x0 > view.max_w {
        if left {
            x0 = x1 - view.max_w;
        } else {
            x1 = x0 + view.max_w;
        }
    }
    if y1 - y0 > view.max_h {
        if top {
            y0 = y1 - view.max_h;
        } else {
            y1 = y0 + view.max_h;
        }
    }
    Geo {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
        sized: true,
    }
    .edges_in(view)
}

/// Where dialog `id` stands now: where it was put, else where it was drawn.
fn geo_of_live(cx: &mut App, id: &'static str, live: Live) -> Geo {
    let at = live.rect;
    match store(cx).geos.get(id) {
        Some(g) => Geo {
            x: at.x,
            y: at.y,
            w: at.w,
            h: at.h,
            sized: g.sized,
        },
        None => at,
    }
}

fn end_drag(cx: &mut App) {
    if store(cx).drag.take().is_some() && mode(cx) == DialogGeometry::Saved {
        persist(cx);
    }
}

fn grip_name(g: Grip) -> &'static str {
    match g {
        Grip::Title => "bar",
        Grip::Left => "grip-left",
        Grip::Right => "grip-right",
        Grip::Top => "grip-top",
        Grip::Bottom => "grip-bottom",
        Grip::TopLeft => "grip-top-left",
        Grip::TopRight => "grip-top-right",
        Grip::BottomLeft => "grip-bottom-left",
        Grip::BottomRight => "grip-bottom-right",
    }
}

/// `dialog.movable("id", view, window, cx)` in place of `.content(..)`: the dialog's content, in a movable
/// frame; `.resizable(..)` also gives it grips.
pub trait Movable {
    fn movable<V>(self, id: &'static str, view: V, window: &Window, cx: &mut App) -> Self
    where
        V: IntoElement + Clone + 'static;

    /// With the frame as the caller built it (`Frame::resizable(..)`, `.centered()`).
    fn framed<V>(self, frame: Frame, view: V, window: &Window, cx: &mut App) -> Self
    where
        V: IntoElement + Clone + 'static;
}

impl Movable for Dialog {
    fn movable<V>(self, id: &'static str, view: V, window: &Window, cx: &mut App) -> Self
    where
        V: IntoElement + Clone + 'static,
    {
        attach(self, Frame::movable(id), view, window, cx)
    }

    fn framed<V>(self, frame: Frame, view: V, window: &Window, cx: &mut App) -> Self
    where
        V: IntoElement + Clone + 'static,
    {
        attach(self, frame, view, window, cx)
    }
}
