//! The image view: a picture of a file (the File View on an image), or the before and after of an image
//! diff, side by side or one at a time. Zoom, fit, 1:1, scroll and the shared zoom of the two panes are
//! `gitpoulpi_app::image_view::viewport`; what a picture is, in words, is `image_view::info`. The bytes
//! come from the link (`FileInsightKind::ImageBytes`), GPUI draws the picture itself.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gitpoulpi_app::image_view::info::{describe, Info};
use gitpoulpi_app::image_view::viewport::{Size, Viewport, Zoom, ZOOM_STEP};
use gitpoulpi_core::domain::{human_size, sniff_image, BlobBody, ImageFormat as Format, Oid};
use gitpoulpi_i18n::msg::image_view as iv;
use gitpoulpi_link::{
    DiffContentSide, FileInsightKind, FileInsightOutcome, FileInsightPayload, FileInsightRequest,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, AnyElement, Bounds, Context, EventEmitter, FocusHandle, Focusable, Image,
    ImageFormat, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels,
    Render, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{ViewEvent, IMAGE_CONTEXT};
use crate::commands::view_ops::ImageOp;
use crate::daemon::Shared;
use crate::panels::editor::view::{bar_button, close_cross};
use crate::strings::file_views as text;
use crate::theme::Skin;

/// Narrower than this the two panes are drawn one at a time (without changing the setting).
const MIN_SPLIT_PX: f32 = 420.0;
/// Pixels one keyboard scroll step moves.
pub(super) const KEY_PAN: f32 = 60.0;
pub(super) const CHECKER: f32 = 10.0;

/// What the view shows: one file, one or two of its sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSpec {
    pub path: PathBuf,
    /// The revision the sides read (a commit, or HEAD for the working changes; zero while unborn).
    pub at: Oid,
    /// `None`: the side does not exist (a new or a deleted file).
    pub before: Option<DiffContentSide>,
    pub after: Option<DiffContentSide>,
    /// The "after" is the file on disk, which an editor can change in place.
    pub on_disk: bool,
}

impl ImageSpec {
    /// The File View of a picture at `at`, or on disk.
    pub fn file(path: PathBuf, at: Oid, on_disk: bool, staged: bool) -> Self {
        let side = if on_disk && staged {
            DiffContentSide::Index
        } else if on_disk {
            DiffContentSide::WorkingTree
        } else {
            DiffContentSide::Commit
        };
        Self {
            path,
            at,
            before: None,
            after: Some(side),
            on_disk,
        }
    }

    /// Both sides of a diff: `before` / `after` named as the diff's source stands for them.
    pub fn diff(
        path: PathBuf,
        at: Oid,
        before: Option<DiffContentSide>,
        after: Option<DiffContentSide>,
    ) -> Self {
        let on_disk = after == Some(DiffContentSide::WorkingTree);
        Self {
            path,
            at,
            before,
            after,
            on_disk,
        }
    }

    pub(super) fn sides(&self) -> [Option<DiffContentSide>; 2] {
        [self.before, self.after]
    }

    pub fn is_diff(&self) -> bool {
        self.before.is_some() || self.after.is_none()
    }
}

/// Where a side's bytes live, in words.
pub(super) fn place(side: DiffContentSide) -> String {
    match side {
        DiffContentSide::Commit | DiffContentSide::CommitAt(_) => String::new(),
        DiffContentSide::Parent | DiffContentSide::ParentOf(_) => {
            iv::WHERE_PARENT.get().to_string()
        }
        DiffContentSide::Head => iv::WHERE_HEAD.get().to_string(),
        DiffContentSide::Index | DiffContentSide::Stage(_) => iv::WHERE_INDEX.get().to_string(),
        DiffContentSide::WorkingTree => iv::WHERE_WORKTREE.get().to_string(),
    }
}

/// One picture.
#[derive(Clone)]
pub struct Pic {
    pub image: Arc<Image>,
    pub info: Arc<Info>,
    pub raw: Arc<Vec<u8>>,
}

#[derive(Clone)]
pub(super) enum Side {
    Loading,
    /// The side does not exist.
    Empty,
    Ready(Pic),
    /// Nothing to draw, and why.
    Card(String),
}

pub struct ImagePanel {
    pub(super) backend: Shared,
    pub(super) spec: ImageSpec,
    pub(super) sides: [Side; 2],
    pub(super) asked: [Option<FileInsightRequest>; 2],
    pub(super) viewport: Viewport,
    /// Side by side (the setting), or one picture at a time.
    pub(super) split: bool,
    /// The side the inline view shows: 0 before, 1 after.
    pub(super) inline_side: usize,
    /// The before pane's share of the width, in percent.
    pub(super) share: u16,
    pub(super) bounds: [Rc<Cell<Bounds<Pixels>>>; 2],
    /// Where the panes as a whole were drawn.
    pub(super) body: Rc<Cell<Bounds<Pixels>>>,
    pub(super) focus: FocusHandle,
    pub(super) last_drag: Option<gpui_kit::Point<Pixels>>,
    pub(super) sync: bool,
    pub(super) max_bytes: u64,
}

impl EventEmitter<ViewEvent> for ImagePanel {}

impl ImagePanel {
    pub fn new(backend: Shared, spec: ImageSpec, cx: &mut Context<Self>) -> Self {
        // `ui.image_view_*` are per-interface keys: the desktop's own `[ui]`, not `config.toml`'s.
        let ui = crate::prefs::PrefsStore::get(cx).ui();
        let split = ui.diff_layout == gitpoulpi_config::DiffLayout::Split;
        let (sync, max_mib) = (ui.image_view_sync, ui.image_view_max_mib);
        let mut this = Self {
            backend,
            spec,
            sides: [Side::Empty, Side::Empty],
            asked: [None, None],
            viewport: Viewport::fit(),
            split,
            inline_side: 1,
            share: 50,
            bounds: [Rc::default(), Rc::default()],
            body: Rc::default(),
            focus: cx.focus_handle(),
            last_drag: None,
            sync,
            max_bytes: u64::from(max_mib) * 1024 * 1024,
        };
        this.inline_side = usize::from(this.spec.after.is_some());
        this.load();
        this
    }

    pub(super) fn load(&mut self) {
        for (i, side) in self.spec.sides().into_iter().enumerate() {
            match side {
                None => {
                    self.sides[i] = Side::Empty;
                    self.asked[i] = None;
                }
                Some(side) => {
                    let request = FileInsightRequest {
                        path: self.spec.path.clone(),
                        at: self.spec.at,
                        kind: FileInsightKind::ImageBytes(side),
                        worktree: false,
                        staged: false,
                    };
                    self.sides[i] = Side::Loading;
                    self.asked[i] = Some(request.clone());
                    self.backend.with_link(|l| l.request_file_insight(request));
                }
            }
        }
    }

    pub fn spec(&self) -> &ImageSpec {
        &self.spec
    }

    /// Reads the sides again (the file on disk changed under the view).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.load();
        cx.notify();
    }

    /// Takes the answer to one of this view's reads; hands anything else back.
    pub fn offer(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        let Some(i) = self
            .asked
            .iter()
            .position(|a| a.as_ref() == Some(&outcome.request))
        else {
            return Some(outcome);
        };
        self.asked[i] = None;
        self.sides[i] = match outcome.result {
            Err(e) => Side::Card(iv::read_failed(e)),
            Ok(FileInsightPayload::ImageBytes(bytes)) => match bytes.body {
                BlobBody::Bytes(raw)
                | BlobBody::Lfs {
                    object: Some(raw), ..
                } => decode(raw),
                BlobBody::TooLarge => Side::Card(iv::over_cap(human_size(self.max_bytes))),
                BlobBody::Lfs { .. } => Side::Card(iv::LFS_NOT_LOCAL.get().to_string()),
            },
            Ok(_) => Side::Card(iv::NOT_AN_IMAGE.get().to_string()),
        };
        cx.notify();
        None
    }

    // -- facts ---------------------------------------------------------------------------------------

    pub fn contains_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Both a before and an after: the diff's keys (Tab, the divider) apply.
    pub fn is_diff(&self) -> bool {
        self.spec.before.is_some() && self.spec.after.is_some()
    }

    pub fn is_split(&self) -> bool {
        self.split
    }

    pub fn shown_inline_side(&self) -> usize {
        self.inline_side
    }

    pub fn divider_pct(&self) -> u16 {
        self.share
    }

    pub(super) fn primary_side(&self) -> usize {
        self.primary()
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// The picture of side `i`, once it has arrived.
    pub fn pic(&self, i: usize) -> Option<&Pic> {
        match self.sides.get(i)? {
            Side::Ready(p) => Some(p),
            _ => None,
        }
    }

    /// The side the zoom commands reference: the one inline, else the after.
    pub(super) fn primary(&self) -> usize {
        if self.is_diff() && !self.two_panes() {
            self.inline_side
        } else {
            usize::from(self.spec.after.is_some())
        }
    }

    /// One viewport for both sides: the setting, and always inline (the terminal UI's `synced`), so the
    /// other side shows the same part of the picture at the same size.
    pub(super) fn synced(&self) -> bool {
        self.sync || !self.two_panes()
    }

    /// The side the shared viewport's scale is measured in: the after when synced (the terminal UI's
    /// `shared_idx`), so the before flipped to inline is drawn at the after's size, else the side the
    /// zoom commands act on.
    pub(super) fn reference(&self) -> usize {
        if self.is_diff() && self.synced() && self.pic(1).is_some() {
            1
        } else {
            self.primary()
        }
    }

    /// The reference picture's size in the pane of the side the zoom commands act on.
    fn reference_geometry(&self) -> Option<(Size, Size)> {
        let (_, pane) = self.geometry(self.primary())?;
        let r = self.pic(self.reference())?;
        Some((Size::px(r.info.width, r.info.height), pane))
    }

    /// Both panes side by side: a diff, the split layout, and room for two (a split too narrow is drawn
    /// inline without changing the setting).
    pub(super) fn two_panes(&self) -> bool {
        let width = self.body.get().size.width.as_f32();
        self.is_diff() && self.split && (width == 0.0 || width >= MIN_SPLIT_PX)
    }

    pub(super) fn geometry(&self, i: usize) -> Option<(Size, Size)> {
        let pic = self.pic(i)?;
        let b = self.bounds[i].get();
        let pane = Size::new(
            b.size.width.as_f32().max(1.0),
            b.size.height.as_f32().max(1.0),
        );
        Some((Size::px(pic.info.width, pic.info.height), pane))
    }

    /// The description line: each side's facts, joined.
    pub fn info_line(&self) -> String {
        let parts: Vec<String> = (0..2)
            .filter_map(|i| self.pic(i).map(|p| describe(&p.info)))
            .collect();
        parts.join(" \u{2192} ")
    }

    /// The zoom as a percentage.
    pub fn zoom_text(&self) -> String {
        let Some((img, pane)) = self.geometry(self.primary()) else {
            return String::new();
        };
        let scale = match self.reference_geometry() {
            Some((r, _)) if self.primary() != self.reference() => {
                self.viewport.view_synced(img, r, pane, false).scale
            }
            _ => self.viewport.scale(img, pane, false),
        };
        text::zoom_percent(scale)
    }

    // -- zoom and scroll -------------------------------------------------------------------------------

    pub(super) fn zoom(&mut self, factor: f32, anchor: Option<(f32, f32)>, cx: &mut Context<Self>) {
        if let Some((img, pane)) = self.reference_geometry() {
            self.viewport = self.viewport.zoom_by(factor, img, pane, false, anchor);
            cx.notify();
        }
    }

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom(ZOOM_STEP, None, cx);
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom(1.0 / ZOOM_STEP, None, cx);
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.viewport = Viewport::fit();
        cx.notify();
    }

    pub fn actual_size(&mut self, cx: &mut Context<Self>) {
        self.viewport = Viewport::actual_size();
        cx.notify();
    }

    pub(super) fn pan(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        if let Some((img, pane)) = self.reference_geometry() {
            self.viewport = self.viewport.pan_by((dx, dy), img, pane, false);
            cx.notify();
        }
    }

    // -- the diff's layout ---------------------------------------------------------------------------

    /// `Tab`: the other side of the inline view.
    pub fn flip_side(&mut self, cx: &mut Context<Self>) {
        if self.is_diff() {
            self.inline_side = 1 - self.inline_side;
            cx.notify();
        }
    }

    /// Split or Inline; `None` toggles.
    pub fn set_split(&mut self, split: Option<bool>, cx: &mut Context<Self>) {
        self.split = split.unwrap_or(!self.split);
        cx.notify();
    }

    /// The divider moves by `delta` percent (the before pane takes room with a positive one).
    pub fn move_divider(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.share = (i32::from(self.share) + i32::from(delta)).clamp(15, 85) as u16;
        cx.notify();
    }

    pub fn reset_divider(&mut self, cx: &mut Context<Self>) {
        self.share = 50;
        cx.notify();
    }

    /// Runs one command of the image view (the keys, the buttons and the palette).
    pub fn run(&mut self, op: ImageOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            ImageOp::ZoomIn => self.zoom_in(cx),
            ImageOp::ZoomOut => self.zoom_out(cx),
            ImageOp::Fit => self.fit(cx),
            ImageOp::ActualSize => self.actual_size(cx),
            ImageOp::FlipSide => self.flip_side(cx),
            ImageOp::WidenBefore => self.move_divider(5, cx),
            ImageOp::WidenAfter => self.move_divider(-5, cx),
            ImageOp::ResetSplit => self.reset_divider(cx),
            ImageOp::EditIn => self.edit_in(window, cx),
            ImageOp::EditDefault => self.edit_default(cx),
        }
    }

    pub(super) fn root(&self) -> PathBuf {
        self.backend.repo_root()
    }

    // -- keys ------------------------------------------------------------------------------------------

    pub(super) fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let step = if ks.modifiers.shift {
            KEY_PAN * 6.0
        } else {
            KEY_PAN
        };
        match ks.key.as_str() {
            "up" | "k" => self.pan(0.0, -step, cx),
            "down" | "j" => self.pan(0.0, step, cx),
            "left" | "h" => self.pan(-step, 0.0, cx),
            "right" | "l" => self.pan(step, 0.0, cx),
            "pageup" => self.pan(0.0, -step * 6.0, cx),
            "pagedown" => self.pan(0.0, step * 6.0, cx),
            "m" => self.set_split(None, cx),
            "escape" => cx.emit(ViewEvent::Close),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// What a merge card shows for the bytes of one side's picture: the decoded picture, or why there is none
/// (the same words the image view says).
pub fn thumb_of(body: BlobBody, max_bytes: u64) -> crate::panels::merge::thumbs::Slot {
    use crate::panels::merge::thumbs::Slot;
    match body {
        BlobBody::Bytes(raw)
        | BlobBody::Lfs {
            object: Some(raw), ..
        } => match decode(raw) {
            Side::Ready(p) => Slot::Ready(p.image),
            Side::Card(text) => Slot::Note(text),
            _ => Slot::Note(iv::NO_PREVIEW.get().to_string()),
        },
        BlobBody::TooLarge => Slot::Note(iv::over_cap(human_size(max_bytes))),
        BlobBody::Lfs { .. } => Slot::Note(iv::LFS_NOT_LOCAL.get().to_string()),
    }
}

fn decode(raw: Vec<u8>) -> Side {
    let Some(head) = sniff_image(&raw) else {
        return Side::Card(iv::NOT_AN_IMAGE.get().to_string());
    };
    let info = Info {
        format: Some(head.format),
        width: head.width,
        height: head.height,
        size: raw.len() as u64,
        lfs: false,
        frames: head.frames,
    };
    let format = match head.format {
        Format::Png => ImageFormat::Png,
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Gif => ImageFormat::Gif,
        Format::Webp => ImageFormat::Webp,
        Format::Bmp => ImageFormat::Bmp,
        _ => {
            return Side::Card(format!(
                "{} - {}",
                describe(&info),
                msg::desktop::FILE_VIEWS_CANNOT_DRAW.get()
            ))
        }
    };
    if info.width == 0 || info.height == 0 {
        return Side::Card(iv::NO_PREVIEW.get().to_string());
    }
    Side::Ready(Pic {
        image: Arc::new(Image::from_bytes(format, raw.clone())),
        info: Arc::new(info),
        raw: Arc::new(raw),
    })
}

impl Focusable for ImagePanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ImagePanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let diff = self.is_diff();
        let two = self.two_panes();
        let panes: AnyElement = if two {
            let (a, b) = (self.share, 100 - self.share);
            h_flex()
                .size_full()
                .child(
                    div()
                        .w(gpui_kit::relative(f32::from(a) / 100.0))
                        .h_full()
                        .child(self.pane(0, &skin, cx)),
                )
                .child(div().w(zpx(1.0)).h_full().flex_none().bg(skin.border))
                .child(
                    div()
                        .w(gpui_kit::relative(f32::from(b) / 100.0))
                        .h_full()
                        .child(self.pane(1, &skin, cx)),
                )
                .into_any_element()
        } else {
            let i = if diff {
                self.inline_side
            } else {
                usize::from(self.spec.after.is_some())
            };
            // The other pane's bounds stay unknown: a viewport read for it must not divide by zero.
            self.pane(i, &skin, cx)
        };
        let body = self.body.clone();
        let btn = |id: &'static str,
                   label: &str,
                   cx: &mut Context<Self>,
                   f: fn(&mut ImagePanel, &mut Context<ImagePanel>)| {
            bar_button(id, label, true, &skin)
                .on_click(cx.listener(move |this, _, _, cx| f(this, cx)))
        };
        v_flex()
            .id("image-panel")
            .size_full()
            .key_context(IMAGE_CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .child(
                h_flex()
                    .flex_none()
                    .min_h(zpx(30.0))
                    .px(zpx(8.0))
                    .gap(zpx(6.0))
                    .items_center()
                    .flex_wrap()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        // The view title: plain, in the focused border's colour.
                        crate::weight::set(div(), "image-title-text", false)
                            .text_color(crate::weight::note_color(
                                "image-title-text",
                                skin.border_focused,
                            ))
                            .truncate()
                            .min_w_0()
                            .child(self.spec.path.display().to_string()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .truncate()
                            .child(self.info_line()),
                    )
                    .child(div().flex_1())
                    .child(btn("zoom-out", text::ZOOM_OUT, cx, |p, cx| p.zoom_out(cx)))
                    .child(
                        div()
                            .text_xs()
                            .w(zpx(44.0))
                            .text_center()
                            .child(self.zoom_text()),
                    )
                    .child(btn("zoom-in", text::ZOOM_IN, cx, |p, cx| p.zoom_in(cx)))
                    .child(
                        btn("fit", iv::FIT.get(), cx, |p, cx| p.fit(cx))
                            .when(matches!(self.viewport.zoom, Zoom::Fit), |d| {
                                d.bg(skin.hover)
                            }),
                    )
                    .child(btn("actual", text::ACTUAL, cx, |p, cx| p.actual_size(cx)))
                    .when(diff, |d| {
                        d.child(btn(
                            "layout",
                            if self.split {
                                iv::SPLIT.get()
                            } else {
                                iv::INLINE.get()
                            },
                            cx,
                            |p, cx| p.set_split(None, cx),
                        ))
                        .when(!two, |d| {
                            d.child(btn(
                                "flip",
                                if self.inline_side == 0 {
                                    iv::BEFORE.get()
                                } else {
                                    iv::AFTER.get()
                                },
                                cx,
                                |p, cx| p.flip_side(cx),
                            ))
                        })
                    })
                    .child(btn(
                        "open-default",
                        msg::desktop::FILE_VIEWS_OPEN_DEFAULT.get(),
                        cx,
                        |p, cx| p.edit_default(cx),
                    ))
                    .child(
                        bar_button(
                            "edit-in",
                            msg::desktop::FILE_VIEWS_EDIT_IN.get(),
                            true,
                            &skin,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.edit_in(window, cx))),
                    )
                    // Closed with the cross at the right end, as every view is.
                    .child(
                        close_cross("image-close", &skin)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        canvas(move |b, _, _| body.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(panes),
            )
    }
}
