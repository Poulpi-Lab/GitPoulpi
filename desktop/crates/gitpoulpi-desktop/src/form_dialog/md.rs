//! The Markdown editor of a form's description (the New issue and Create pull request forms), as the
//! terminal UI's `MdEditor`: a bar over the text with Write, Preview and Split at the left and "✦ Write with
//! AI" at the right (while the form has the help and AI is on), the text box, the rendered preview, or both
//! side by side. `Alt+P` swaps Write and Preview, `Alt+L` turns Split on and off; Split needs a wide editor,
//! as the terminal's needs 100 columns, and says so when the form is narrower.

use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, input::Textarea, text::TextView};
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::{FormView, Slot};
use crate::theme::Skin;
use crate::zoom::zpx;

/// The editor's three views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MdMode {
    Write,
    Preview,
    Split,
}

/// Narrower than this (a form's width), Split does not fit: the terminal's `SPLIT_MIN_WIDTH` of 100
/// columns, at the width of a cell.
const SPLIT_MIN_WIDTH: f32 = 840.0;

/// The description field and its view.
pub(super) struct MdField {
    pub(super) field: usize,
    pub(super) mode: MdMode,
    /// The form is wide enough for Split.
    pub(super) split_fits: bool,
    /// A short line on the bar: why Split did nothing (the terminal's `MdEditor` note).
    pub(super) note: Option<String>,
}

impl FormView {
    /// Makes field `field` (a multi-line one) the form's Markdown editor; `width` is the form's.
    pub fn set_markdown(&mut self, field: usize, width: f32, cx: &mut Context<Self>) {
        self.md = Some(MdField {
            field,
            mode: MdMode::Write,
            split_fits: width >= SPLIT_MIN_WIDTH,
            note: None,
        });
        cx.notify();
    }

    /// The line on the editor's bar (why Split did nothing), if any.
    pub fn md_note(&self) -> Option<&str> {
        self.md.as_ref()?.note.as_deref()
    }

    /// The editor's view, when the form has one.
    pub fn md_mode(&self) -> Option<MdMode> {
        self.md.as_ref().map(|m| m.mode)
    }

    /// Whether field `ix` is the Markdown editor.
    pub(super) fn is_markdown(&self, ix: usize) -> bool {
        self.md.as_ref().is_some_and(|m| m.field == ix)
    }

    /// Shows `mode`; Split that does not fit leaves the view as it is and says why.
    pub fn set_md_mode(&mut self, mode: MdMode, cx: &mut Context<Self>) {
        let Some(md) = self.md.as_mut() else {
            return;
        };
        md.note = None;
        if mode == MdMode::Split && !md.split_fits {
            md.note = Some(msg::md_editor::SPLIT_NEEDS_WIDTH.get().to_string());
            return cx.notify();
        }
        md.mode = mode;
        cx.notify();
    }

    /// `Alt+P`: Write and Preview swap; from Split it goes to Preview.
    pub fn toggle_md_preview(&mut self, cx: &mut Context<Self>) {
        let next = match self.md_mode() {
            Some(MdMode::Preview) => MdMode::Write,
            Some(_) => MdMode::Preview,
            None => return,
        };
        self.set_md_mode(next, cx);
    }

    /// `Alt+L`: Split on, or back to Write.
    pub fn toggle_md_split(&mut self, cx: &mut Context<Self>) {
        let next = match self.md_mode() {
            Some(MdMode::Split) => MdMode::Write,
            Some(_) => MdMode::Split,
            None => return,
        };
        self.set_md_mode(next, cx);
    }

    /// The bar over the text: the three views at the left, "✦ Write with AI" at the right.
    pub(super) fn md_bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let md = self.md.as_ref().expect("a Markdown field");
        let mode = md.mode;
        let split_fits = md.split_fits;
        let note = md.note.clone();
        // The terminal UI's view buttons: filled cells, the current one on the accent, Split dim when it
        // does not fit.
        let mode_button = |id: &'static str, label: &str, this: MdMode| {
            let off = this == MdMode::Split && !split_fits;
            super::styled_button(id, label.to_string(), false, off, mode == this, skin)
                .h(zpx(24.0))
                .px(zpx(8.0))
                .text_xs()
        };
        h_flex()
            .debug_selector(|| "form-md-bar".into())
            .gap(zpx(4.0))
            .items_center()
            .child(
                mode_button(
                    "form-md-write",
                    msg::md_editor::MODE_WRITE.get(),
                    MdMode::Write,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_md_mode(MdMode::Write, cx))),
            )
            .child(
                mode_button(
                    "form-md-preview",
                    msg::md_editor::MODE_PREVIEW.get(),
                    MdMode::Preview,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_md_mode(MdMode::Preview, cx))),
            )
            .child(
                mode_button(
                    "form-md-split",
                    msg::md_editor::MODE_SPLIT.get(),
                    MdMode::Split,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_md_mode(MdMode::Split, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .pl(zpx(4.0))
                    .text_xs()
                    .text_color(skin.warning)
                    .debug_selector(|| "form-md-note".into())
                    .children(note),
            )
            .children(self.write_button(skin, cx))
            .into_any_element()
    }

    /// The text box, its rendered preview, or both, by the view.
    pub(super) fn md_body(&self, ix: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(Slot::Area(area)) = self.inputs.get(ix) else {
            return div().into_any_element();
        };
        let editor = Textarea::new(area);
        let text = area.read(cx).value().to_string();
        let preview = || {
            let body = if text.trim().is_empty() {
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(msg::md_editor::PREVIEW_EMPTY.get())
                    .into_any_element()
            } else {
                TextView::markdown(
                    "form-md-text",
                    crate::util::md_alerts::labelled(&text).into_owned(),
                )
                .selectable(true)
                .into_any_element()
            };
            div()
                .id("form-md-rendered")
                .debug_selector(|| "form-md-rendered".into())
                .flex_1()
                .min_w_0()
                .min_h(zpx(72.0))
                .p(zpx(6.0))
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .child(body)
        };
        match self.md_mode().unwrap_or(MdMode::Write) {
            MdMode::Write => editor.into_any_element(),
            MdMode::Preview => preview().into_any_element(),
            MdMode::Split => h_flex()
                .gap(zpx(8.0))
                .items_start()
                .child(div().flex_1().min_w_0().child(editor))
                .child(preview())
                .into_any_element(),
        }
    }
}
