//! The Files page's code frame, as the terminal UI draws it (`review_view/diffpane.rs`): the file's path
//! on the frame, then the Diff view's own bar `↑ ↓ | Inline | Split | Hunks | WS | Wrap | Map | Auto ▾`
//! (the lit toggles on the accent), then the code. Each button runs the `Review:` command its key runs.
//! The buttons the bar has no room for go behind a `⋯`, least important first, and its list runs them (the
//! terminal UI's `fit_bar` and `BarMenu::overflow`).

use gitpoulpi_app::palette::vocab::review::ReviewCmd;
use gitpoulpi_i18n::msg::diff_view as d;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, AppContext as _, Context, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use super::ReviewView;
use crate::combo_popup::{ComboEvent, ComboPopup, ComboRow};
use crate::panels::diff::DiffPane;
use crate::panels::editor::view::bar_button_hovering;
use crate::theme::Skin;
use crate::util::bar_fit::{fit_bar_with_menu, Fit};
use crate::zoom::zpx;

/// One button of the bar: its id, label, whether it is lit, what it runs, and its priority (the terminal
/// UI's `DiffBarButton::priority`: the highest number goes behind the `⋯` first).
struct BarItem {
    id: &'static str,
    label: String,
    lit: bool,
    cmd: ReviewCmd,
    priority: u8,
    /// A row of the `⋯` menu only, never a button (Ignore whitespace, as in the terminal UI).
    menu_only: bool,
}

impl ReviewView {
    /// The frame around the diff: its title (the path), the bar, the code.
    pub(super) fn code_frame(
        &self,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = self.diff.read(cx).title();
        let at = self.code_at.clone();
        v_flex()
            .debug_selector(|| "rv-code-frame".to_string())
            .relative()
            .child(
                gpui_kit::canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(3.0))
            .child(
                div()
                    .debug_selector(|| "rv-code-title".to_string())
                    .flex_none()
                    .px(zpx(8.0))
                    .pt(zpx(2.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(path)),
            )
            .child(self.diff_bar(skin, window, cx))
            .child(div().flex_1().min_h_0().child(self.diff.clone()))
            .into_any_element()
    }

    /// The code frame of a request whose code could not be read: the selected file's name as the frame's
    /// title, then why in the danger colour (the terminal UI's diff pane with an error `waiting`: no bar).
    pub(super) fn code_missing_frame(
        &self,
        why: &str,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = if self.files.is_empty() {
            String::new()
        } else {
            self.diff.read(cx).title()
        };
        v_flex()
            .debug_selector(|| "rv-code-frame".to_string())
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(3.0))
            .child(
                div()
                    .debug_selector(|| "rv-code-title".to_string())
                    .flex_none()
                    .px(zpx(8.0))
                    .pt(zpx(2.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(path)),
            )
            .child(
                div()
                    .debug_selector(|| "rv-code-missing".into())
                    .px(zpx(8.0))
                    .pt(zpx(2.0))
                    .text_xs()
                    .text_color(crate::weight::note_color("rv-code-missing", skin.danger))
                    .child(SharedString::from(why.to_string())),
            )
            .into_any_element()
    }

    fn bar_items(&self, cx: &Context<Self>) -> Vec<BarItem> {
        let pane = self.diff.read(cx);
        let split = pane.is_split();
        let encoding = pane.encoding().map(|c| c.name());
        let item = |id, label: String, lit, cmd, priority| BarItem {
            id,
            label,
            lit,
            cmd,
            priority,
            menu_only: false,
        };
        vec![
            item(
                "prev-hunk",
                "\u{2191}".into(),
                false,
                ReviewCmd::PrevHunk,
                1,
            ),
            item(
                "next-hunk",
                "\u{2193}".into(),
                false,
                ReviewCmd::NextHunk,
                2,
            ),
            item(
                "mode-inline",
                format!("\u{25A5} {}", d::B_INLINE.get()),
                !split,
                ReviewCmd::ToggleLayout,
                3,
            ),
            item(
                "mode-split",
                format!("\u{25A6} {}", d::B_SPLIT.get()),
                split,
                ReviewCmd::ToggleLayout,
                4,
            ),
            item(
                "hunks",
                format!("\u{25A4} {}", d::B_HUNKS.get()),
                pane.hunks_only(),
                ReviewCmd::ToggleHunksOnly,
                5,
            ),
            item(
                "ws",
                format!("\u{00B6} {}", d::B_WS.get()),
                pane.shows_whitespace(),
                ReviewCmd::ToggleWhitespace,
                7,
            ),
            item(
                "wrap",
                format!("\u{21B5} {}", d::B_WRAP.get()),
                pane.wraps(),
                ReviewCmd::ToggleWrap,
                6,
            ),
            item(
                "map",
                format!("\u{25A7} {}", d::B_MAP.get()),
                DiffPane::minimap_on(cx),
                ReviewCmd::ToggleMinimap,
                7,
            ),
            item(
                "encoding",
                format!(
                    "{} \u{25BE}",
                    encoding.unwrap_or_else(|| d::B_ENCODING_AUTO.get())
                ),
                encoding.is_some(),
                ReviewCmd::ChooseEncoding,
                7,
            ),
            BarItem {
                menu_only: true,
                ..item(
                    "ignore-ws",
                    format!(
                        "{} {}",
                        if pane.ignores_whitespace() {
                            "[x]"
                        } else {
                            "[ ]"
                        },
                        d::B_IGNORE_WS.get()
                    ),
                    pane.ignores_whitespace(),
                    ReviewCmd::ToggleIgnoreWhitespace,
                    7,
                )
            },
        ]
    }

    /// `↑ ↓ | Inline | Split | Hunks | WS | Wrap | Map | Auto ▾`, and `⋯` when they do not all fit.
    fn diff_bar(&self, skin: &Skin, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (menu_only, items): (Vec<BarItem>, Vec<BarItem>) =
            self.bar_items(cx).into_iter().partition(|i| i.menu_only);
        // Set again below while the encoding button is drawn: hidden behind the `⋯`, its list hangs there.
        self.bar_enc_at.set(gpui_kit::Bounds::default());
        // Which fit: measured at the width the bar was last painted at.
        let size = zpx(12.0);
        let font = {
            let mut f = window.text_style().font();
            f.weight = FontWeight::BOLD;
            f
        };
        let measure = |text: &str| -> f32 {
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.to_string().into(), size, &[run], None)
                .width
                .as_f32()
        };
        let pad = 2.0 * zpx(8.0).as_f32();
        let gap = zpx(4.0).as_f32();
        let widths: Vec<(f32, u8)> = items
            .iter()
            .map(|i| (measure(&i.label) + pad, i.priority))
            .collect();
        let avail = self.bar_width.get();
        let fit = if avail > 0.0 {
            // The `⋯` is always there: its menu holds the rows no button stands for.
            fit_bar_with_menu(
                &widths,
                avail - 2.0 * zpx(4.0).as_f32(),
                gap,
                measure("\u{22EF}") + pad,
            )
        } else {
            Fit::all(items.len())
        };
        let measured = self.bar_width.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |b, _, cx| {
                let w = b.size.width.as_f32();
                if (measured.get() - w).abs() > 0.5 {
                    measured.set(w);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let mut row = h_flex()
            .debug_selector(|| "rv-diff-bar".to_string())
            .relative()
            .flex_none()
            .gap(zpx(4.0))
            .px(zpx(4.0))
            .py(zpx(2.0))
            .items_center()
            .overflow_hidden()
            .child(probe);
        let mut hidden: Vec<(&'static str, String)> = Vec::new();
        for (item, keep) in items.into_iter().zip(&fit.kept) {
            let BarItem {
                id,
                label,
                lit,
                cmd,
                ..
            } = item;
            if !*keep {
                hidden.push((id, label));
                continue;
            }
            // Inline and Split are the two sides of one switch: the lit one does nothing.
            let noop = matches!(id, "mode-inline" | "mode-split") && lit;
            // A lit toggle keeps the accent under the pointer.
            let b = bar_button_hovering(
                SharedString::from(format!("rv-bar-{id}")),
                &label,
                true,
                skin,
                if lit { skin.accent } else { skin.button_hover },
            )
            .debug_selector(move || format!("rv-bar-{id}"))
            .when(!lit, |d| d.bg(skin.button).text_color(skin.on_button))
            .when(lit, |d| {
                d.bg(skin.accent)
                    .text_color(skin.on_accent)
                    .font_weight(FontWeight::BOLD)
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if !noop {
                    this.run_cmd(cmd, window, cx);
                }
            }));
            // The encoding list hangs from its button.
            let b = if id == "encoding" {
                let at = self.bar_enc_at.clone();
                b.relative().child(
                    gpui_kit::canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
            } else {
                b
            };
            row = row.child(b);
        }
        hidden.extend(menu_only.into_iter().map(|i| (i.id, i.label)));
        if !hidden.is_empty() {
            let at = self.bar_more_at.clone();
            row = row.child(
                bar_button_hovering("rv-bar-more", "\u{22EF}", true, skin, skin.button_hover)
                    .debug_selector(|| "rv-bar-more".to_string())
                    .bg(skin.button)
                    .text_color(skin.on_button)
                    .relative()
                    .child(
                        gpui_kit::canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_bar_more(hidden.clone(), window, cx)
                    })),
            );
        }
        row.into_any_element()
    }

    /// The list of the buttons behind the `⋯`, hung under it; a row runs what its button's click runs.
    fn open_bar_more(
        &mut self,
        hidden: Vec<(&'static str, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::Focusable as _;
        let rows = hidden
            .iter()
            .map(|(id, label)| ComboRow::new(label.clone(), *id, false))
            .collect();
        let field = self.bar_more_at.get();
        let back_to = window.focused(cx);
        let view = cx.new(|cx| ComboPopup::new(rows, field, "rv-bar-more", cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            move |this, _, ev: &ComboEvent, window, cx| {
                let ev = ev.clone();
                this.close_bar_more(window, cx);
                if let ComboEvent::Picked(id) = ev {
                    let cmd = this
                        .bar_items(cx)
                        .into_iter()
                        .find(|i| i.id == id)
                        .map(|i| i.cmd);
                    if let Some(cmd) = cmd {
                        this.run_cmd(cmd, window, cx);
                    }
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.bar_more = Some(crate::combo_popup::Open {
            view,
            target: (),
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn close_bar_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.bar_more.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// The `⋯` list while it is open.
    pub(super) fn bar_more_overlay(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        self.bar_more
            .as_ref()
            .map(|o| crate::combo_popup::overlay(&o.view, window, cx))
    }

    /// The `⋯` list's labels while it is open (tests).
    pub fn bar_more_labels(&self, cx: &gpui_kit::App) -> Option<Vec<String>> {
        self.bar_more.as_ref().map(|o| {
            o.view
                .read(cx)
                .rows()
                .iter()
                .map(|r| r.label.clone())
                .collect()
        })
    }
}
