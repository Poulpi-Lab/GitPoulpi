//! The editor's frame, as the terminal UI draws it: the bar over it (Save, Undo, Redo, Find, Map,
//! `[x] Follow selection`, then the position, the encoding, line-break and indentation chips and the
//! grammar on the right; the search or go-to-line field takes the buttons' place while it is open), and
//! the bordered text with its title (`Edit - path @ working tree`, the modified mark) and the close cross.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_app::palette::PaletteCommand;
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

/// The close cross of a view's title row, the one every view and pane closes with (the terminal UI's
/// `close_cross`): never an arrow back. `id` is also its debug selector.
pub(crate) fn close_cross(id: &'static str, skin: &Skin) -> Stateful<Div> {
    let hover = skin.hover;
    div()
        .debug_selector(move || id.to_string())
        .id(id)
        .flex_none()
        .p(zpx(4.0))
        .rounded(zpx(3.0))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(
            Icon::new(AssetIcon::Close)
                .size(zpx(14.0))
                .text_color(skin.text),
        )
}

/// A chip of the editor's bar, the view bar's look: filled at rest, lighter under the pointer, the accent
/// when lit, dim text and no fill when it cannot act.
fn chip(id: &'static str, label: &str, on: bool, lit: bool, skin: &Skin) -> Stateful<Div> {
    let b = gpui_kit::InteractiveElement::debug_selector(
        bar_button_hovering(id, label, on, skin, skin.button_hover),
        move || id.to_string(),
    );
    b.when(on && !lit, |d| d.bg(skin.button).text_color(skin.on_button))
        .when(lit, |d| {
            d.bg(skin.accent)
                .text_color(skin.on_accent)
                .font_weight(FontWeight::BOLD)
        })
}

/// Runs a command once the click that asked for it is done with the window.
fn later(command: crate::commands::Command, window: &mut Window, cx: &mut gpui_kit::App) {
    window.defer(cx, move |window, cx| {
        crate::commands::run(command, window, cx);
    });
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
        let map_on = Self::minimap_on(cx);
        let ws_on = self.whitespace_on();
        let follow = gitpoulpi_app::editor_prefs::follow_selection();
        // The status chips are comboboxes: `value ▾` on the button fill, the list hanging from where the chip
        // was painted (`status.rs`).
        self.forget_chips();
        let cells = [
            StatusMenu::Encoding,
            StatusMenu::LineEndings,
            StatusMenu::Indentation,
        ]
        .map(|k| (k, self.chip_cell(k)));
        let status_chip =
            |id: &'static str, label: String, kind: StatusMenu, cx: &mut Context<Self>| {
                let cell = cells
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map(|(_, c)| c.clone())
                    .unwrap_or_default();
                bar_button_hovering(
                    id,
                    &format!("{label} \u{25BE}"),
                    true,
                    &skin,
                    skin.button_hover,
                )
                .debug_selector(move || id.to_string())
                .bg(skin.button)
                .text_color(skin.on_button)
                .relative()
                .child(
                    gpui_kit::canvas(move |b, _, _| cell.set(b), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.open_menu(kind, window, cx)))
            };

        // The left of the bar: the buttons, or the open search / go-to-line field in their place.
        let left: Vec<gpui_kit::AnyElement> = if let Some(f) = self.find.as_ref() {
            vec![
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(skin.accent)
                    .child(msg::FIND.get())
                    .into_any_element(),
                div()
                    .w(zpx(260.0))
                    .child(Input::new(&f.input).small())
                    .into_any_element(),
                chip("find-prev", "\u{2191}", true, false, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.find_step(false, window, cx)))
                    .into_any_element(),
                chip("find-next", "\u{2193}", true, false, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.find_step(true, window, cx)))
                    .into_any_element(),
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
                    })
                    .into_any_element(),
            ]
        } else if let Some(input) = self.goto.as_ref() {
            vec![
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(skin.accent)
                    .child(gitpoulpi_i18n::msg::desktop::GO_TO_LINE.get())
                    .into_any_element(),
                div()
                    .w(zpx(160.0))
                    .child(Input::new(input).small())
                    .into_any_element(),
            ]
        } else {
            let mark = if follow { "[x]" } else { "[ ]" };
            let hover = skin.hover;
            vec![
                chip("editor-save", msg::SAVE.get(), dirty, false, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .into_any_element(),
                chip("editor-undo", msg::UNDO.get(), can_undo, false, &skin)
                    .on_click(cx.listener(|this, _, _, cx| this.undo_edit(cx)))
                    .into_any_element(),
                chip("editor-redo", msg::REDO.get(), can_redo, false, &skin)
                    .on_click(cx.listener(|this, _, _, cx| this.redo_edit(cx)))
                    .into_any_element(),
                chip("editor-find", msg::FIND.get(), true, false, &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.open_find(window, cx)))
                    .into_any_element(),
                chip(
                    "editor-map",
                    &format!("\u{25A7} {}", gitpoulpi_i18n::msg::diff_view::B_MAP.get()),
                    true,
                    map_on,
                    &skin,
                )
                .on_click(|_, window, cx| {
                    later(
                        crate::commands::Command::Action(Action::EditorToggleMinimap),
                        window,
                        cx,
                    )
                })
                .into_any_element(),
                // WS: spaces, tabs and line ends drawn as `·`, `→` and `¬` (`Ctrl+Shift+Space`).
                chip(
                    "editor-ws",
                    &format!("\u{00B6} {}", gitpoulpi_i18n::msg::diff_view::B_WS.get()),
                    true,
                    ws_on,
                    &skin,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_whitespace(cx);
                    // The text keeps the keys (Ctrl+Shift+Space, typing) after the click, once the click is done.
                    let focus = this.surface.focus.clone();
                    window.defer(cx, move |window, cx| focus.focus(window, cx));
                }))
                .into_any_element(),
                div()
                    .id("editor-follow")
                    .debug_selector(|| "editor-follow".to_string())
                    .flex_none()
                    .px(zpx(4.0))
                    .text_xs()
                    .rounded(zpx(3.0))
                    .text_color(skin.text)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(format!("{mark} {}", msg::FOLLOW_SELECTION.get()))
                    .on_click(|_, window, cx| {
                        later(
                            crate::commands::Command::Palette(
                                PaletteCommand::EditorToggleFollowSelection,
                            ),
                            window,
                            cx,
                        )
                    })
                    .into_any_element(),
            ]
        };
        // The right of the bar: highlighting note, position, then the chips, then the grammar. What does not
        // fit is dropped in the terminal UI's order (`editor/render.rs`): the highlighting note first, then the
        // grammar, the position, the indentation, the line breaks, the encoding last.
        let shown = {
            let (bar_w, left_w) = self.bar_fit.get();
            let text_w = |t: &str| crate::app::toolbar_text_width(window, t);
            // A status chip: its value and the dropdown mark on the button fill.
            let chip_w =
                |t: &str| text_w(&format!("{t} \u{25BE}")) + zpx(16.0).as_f32() + zpx(4.0).as_f32();
            let muted_w = |t: &str| text_w(t) + zpx(8.0).as_f32() + zpx(4.0).as_f32();
            let highlighting = msg::HIGHLIGHTING.get();
            let position = msg::position(line as u64, col as u64);
            // (width, present), in drop order.
            let mut parts = [
                (muted_w(highlighting), self.hl_pending),
                (muted_w(&grammar), !grammar.is_empty()),
                (muted_w(&position), true),
                (chip_w(&indent), true),
                (chip_w(&eol), true),
                (chip_w(&encoding), true),
            ];
            // Before the first frame nothing is known: everything is shown.
            if bar_w > 0.0 {
                let room = bar_w - left_w - zpx(12.0).as_f32() - zpx(8.0).as_f32();
                let total = |p: &[(f32, bool)]| p.iter().filter(|x| x.1).map(|x| x.0).sum::<f32>();
                for i in 0..parts.len() {
                    if total(&parts) < room {
                        break;
                    }
                    parts[i].1 = false;
                }
            }
            parts.map(|p| p.1)
        };
        let [show_hl, show_grammar, show_pos, show_indent, show_eol, show_enc] = shown;
        let fit = self.bar_fit.clone();
        let fit_left = self.bar_fit.clone();
        let muted = |text: String| {
            div()
                .flex_none()
                .px(zpx(4.0))
                .text_xs()
                .text_color(skin.muted)
                .child(text)
        };
        let bar = h_flex()
            .debug_selector(|| "editor-bar".to_string())
            .flex_none()
            .min_h(zpx(28.0))
            .px(zpx(6.0))
            .gap(zpx(4.0))
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            .relative()
            .child(
                gpui_kit::canvas(
                    move |b, _, _| fit.set((b.size.width.as_f32(), fit.get().1)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(zpx(4.0))
                    .items_center()
                    .child(
                        gpui_kit::canvas(
                            move |b, _, _| fit_left.set((fit_left.get().0, b.size.width.as_f32())),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .relative()
                    .children(left),
            )
            .child(div().flex_1())
            .when(show_hl, |d| {
                d.child(muted(msg::HIGHLIGHTING.get().to_string()))
            })
            .when(show_pos, |d| {
                d.child(muted(msg::position(line as u64, col as u64)))
            })
            .when(show_enc, |d| {
                d.child(status_chip("chip-enc", encoding, StatusMenu::Encoding, cx))
            })
            .when(show_eol, |d| {
                d.child(status_chip("chip-eol", eol, StatusMenu::LineEndings, cx))
            })
            .when(show_indent, |d| {
                d.child(status_chip(
                    "chip-indent",
                    indent,
                    StatusMenu::Indentation,
                    cx,
                ))
            })
            .when(show_grammar, |d| {
                d.child(muted(grammar).debug_selector(|| "editor-grammar".to_string()))
            });

        // The frame's title row: the file, the modified mark, the close cross.
        let title = h_flex()
            .debug_selector(|| "editor-title".to_string())
            .flex_none()
            .min_h(zpx(26.0))
            .px(zpx(8.0))
            .gap(zpx(8.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            // The terminal UI's border title: plain, in the focused border's colour.
            .child(
                crate::weight::set(div(), "editor-title-text", false)
                    .text_color(crate::weight::note_color(
                        "editor-title-text",
                        skin.border_focused,
                    ))
                    .truncate()
                    .min_w_0()
                    .child(msg::title(self.path.display())),
            )
            .when(dirty, |d| {
                d.child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::BOLD)
                        .text_color(skin.warning)
                        .child(format!("\u{25CF} {}", msg::MODIFIED.get())),
                )
            })
            .child(div().flex_1())
            .child(
                close_cross("editor-close", &skin)
                    .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            );

        let body = surface::render(self, window, cx);
        if self.hl_pending {
            window.request_animation_frame();
        }
        let frame = v_flex()
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(skin.border_focused)
            .rounded(zpx(3.0))
            .child(title)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_1().min_w_0().h_full().child(body))
                    .when(map_on, |d| d.child(self.minimap(&skin, cx))),
            );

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
            .child(bar)
            .child(frame)
            .children(self.status_list_overlay(window, cx))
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
        // Ctrl+Shift+Space: the WS button (visible whitespace). The registry has no key for it; an Alt+letter
        // is a menu mnemonic first (Alt+V opens View) and the Ctrl+letters are taken (Ctrl+Shift+W is read
        // as Ctrl+W, Close tab).
        if ks.modifiers.control && ks.modifiers.shift && !ks.modifiers.alt && ks.key == "space" {
            cx.stop_propagation();
            self.toggle_whitespace(cx);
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
