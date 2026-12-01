//! The editor's frame: the bar (back, the file, Save, Undo, Redo, Find, Go to line), the search and
//! go-to-line fields, the text surface and the status bar (grammar, position, the three menu chips).

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_i18n::msg::editor as msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, input::Input, v_flex, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{status, surface, EditorPanel};
use crate::theme::Skin;

pub(crate) const CONTEXT: &str = "GpEditorInput";

/// A text button of a bar: hand cursor, hover tint, dimmed when `on` is false.
pub(crate) fn bar_button(
    id: impl Into<gpui_kit::ElementId>,
    label: &str,
    on: bool,
    skin: &Skin,
) -> Stateful<Div> {
    bar_button_hovering(id, label, on, skin, skin.hover)
}

/// [`bar_button`] with its own colour under the pointer.
pub(crate) fn bar_button_hovering(
    id: impl Into<gpui_kit::ElementId>,
    label: &str,
    on: bool,
    skin: &Skin,
    hover: gpui_kit::Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(zpx(8.0))
        .h(zpx(22.0))
        .flex()
        .items_center()
        .flex_none()
        .text_xs()
        .rounded(zpx(3.0))
        .when(on, |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
        .text_color(if on { skin.text } else { skin.muted })
        .child(label.to_string())
}

/// The close control: an arrow back to the view underneath.
pub(crate) fn back_button(id: impl Into<gpui_kit::ElementId>, skin: &Skin) -> Stateful<Div> {
    let hover = skin.hover;
    div()
        .id(id)
        .p(zpx(4.0))
        .rounded(zpx(3.0))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(
            Icon::new(AssetIcon::ArrowLeft)
                .size(zpx(14.0))
                .text_color(skin.text),
        )
}

impl Render for EditorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let dirty = self.doc.is_dirty();
        let can_undo = self.doc.can_undo();
        let can_redo = self.doc.can_redo();
        let (line, col) = self.position();
        let grammar = self.grammar();
        let eol = status::eol_label(self.doc.eol());
        let encoding = self.doc.charset().name().to_string();
        let indent = status::indent_label(&self.doc);
        let (count, at) = self.match_count();
        let chip = |id: &'static str, label: String, kind: StatusMenu, cx: &mut Context<Self>| {
            bar_button(id, &label, true, &skin)
                .on_click(cx.listener(move |this, _, window, cx| this.open_menu(kind, window, cx)))
        };
        let bar = h_flex()
            .flex_none()
            .min_h(zpx(30.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .child(
                back_button("editor-close", &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .min_w_0()
                    .child(msg::title(self.path.display())),
            )
            .when(dirty, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(skin.warning)
                        .child(msg::MODIFIED.get()),
                )
            })
            .child(div().flex_1())
            .child(
                bar_button("editor-save", msg::SAVE.get(), dirty, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            )
            .child(
                bar_button("editor-undo", msg::UNDO.get(), can_undo, &skin)
                    .on_click(cx.listener(|this, _, _, cx| this.undo_edit(cx))),
            )
            .child(
                bar_button("editor-redo", msg::REDO.get(), can_redo, &skin)
                    .on_click(cx.listener(|this, _, _, cx| this.redo_edit(cx))),
            )
            .child(
                bar_button("editor-find", msg::FIND.get(), true, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.open_find(window, cx))),
            )
            .child(
                bar_button(
                    "editor-goto",
                    gitpoulpi_i18n::msg::desktop::GO_TO_LINE.get(),
                    true,
                    &skin,
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_goto(window, cx))),
            );

        let find_bar =
            self.find.as_ref().map(|f| {
                h_flex()
                    .flex_none()
                    .px(zpx(8.0))
                    .py(zpx(3.0))
                    .gap(zpx(6.0))
                    .items_center()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .w(zpx(260.0))
                            .child(Input::new(&f.input).small().cleanable(true)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(if f.query.is_empty() {
                                msg::FIND_HELP.get().to_string()
                            } else if count == 0 {
                                msg::FIND_NONE.get().to_string()
                            } else if let Some(i) = at {
                                msg::find_at(i as u64, count as u64)
                            } else {
                                msg::find_matches(count as u64)
                            }),
                    )
                    .child(bar_button("find-prev", "\u{2191}", true, &skin).on_click(
                        cx.listener(|this, _, window, cx| this.find_step(false, window, cx)),
                    ))
                    .child(bar_button("find-next", "\u{2193}", true, &skin).on_click(
                        cx.listener(|this, _, window, cx| this.find_step(true, window, cx)),
                    ))
                    .child(
                        bar_button("find-close", "\u{2715}", true, &skin).on_click(
                            cx.listener(|this, _, window, cx| this.close_find(window, cx)),
                        ),
                    )
            });
        let goto_bar = self.goto.as_ref().map(|input| {
            h_flex()
                .flex_none()
                .px(zpx(8.0))
                .py(zpx(3.0))
                .gap(zpx(6.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .child(div().w(zpx(160.0)).child(Input::new(input).small()))
                .child(
                    bar_button("goto-close", "\u{2715}", true, &skin)
                        .on_click(cx.listener(|this, _, window, cx| this.close_goto(window, cx))),
                )
        });

        let body = surface::render(self, window, cx);
        if self.hl_pending {
            window.request_animation_frame();
        }
        let status_bar = h_flex()
            .flex_none()
            .px(zpx(8.0))
            .gap(zpx(4.0))
            .items_center()
            .border_t_1()
            .border_color(skin.border)
            .text_xs()
            .text_color(skin.muted)
            .child(div().child(msg::position(line as u64, col as u64)))
            .child(div().flex_1())
            .child(div().px(zpx(6.0)).child(grammar))
            .child(chip("chip-enc", encoding, StatusMenu::Encoding, cx))
            .child(chip("chip-eol", eol, StatusMenu::LineEndings, cx))
            .child(chip("chip-indent", indent, StatusMenu::Indentation, cx));

        v_flex()
            .id("editor-panel")
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.surface.focus)
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    this.on_key(ev, window, cx)
                }),
            )
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(3.0))
            .child(bar)
            .children(find_bar)
            .children(goto_bar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_1().min_w_0().h_full().child(body))
                    .when(Self::minimap_on(cx), |d| d.child(self.minimap(&skin, cx))),
            )
            .child(status_bar)
    }
}

impl EditorPanel {
    /// Keys of the editor: Esc closes the search, the go-to-line field or the editor; the editing keys go
    /// to the text surface; everything else (the shared keymap's chords) is the window's.
    fn on_key(&mut self, ev: &gpui_kit::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.key == "escape" && !ks.modifiers.control && !ks.modifiers.alt {
            cx.stop_propagation();
            if self.find.is_some() {
                self.close_find(window, cx);
            } else if self.goto.is_some() {
                self.close_goto(window, cx);
            } else {
                self.request_close(window, cx);
            }
            return;
        }
        // Ctrl+L: go to line (the registry has no key for it; the bar has the button).
        if ks.modifiers.control && !ks.modifiers.alt && ks.key == "l" {
            cx.stop_propagation();
            self.open_goto(window, cx);
            return;
        }
        if !self.surface.focus.is_focused(window) {
            return;
        }
        if super::input::key_down(self, ev, cx) {
            cx.stop_propagation();
        }
    }
}
