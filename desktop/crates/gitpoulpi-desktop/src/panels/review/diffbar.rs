//! The Files page's code frame, as the terminal UI draws it (`review_view/diffpane.rs`): the file's path
//! on the frame, then the Diff view's own bar `↑ ↓ | Inline | Split | Hunks | WS | Wrap | Map | Auto ▾`
//! (the lit toggles on the accent), then the code. Each button runs the `Review:` command its key runs.

use gitpoulpi_app::palette::vocab::review::ReviewCmd;
use gitpoulpi_i18n::msg::diff_view as d;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::ReviewView;
use crate::panels::diff::DiffPane;
use crate::panels::editor::view::bar_button_hovering;
use crate::theme::Skin;
use crate::zoom::zpx;

impl ReviewView {
    /// The frame around the diff: its title (the path), the bar, the code.
    pub(super) fn code_frame(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let path = self.diff.read(cx).title();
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
            .child(self.diff_bar(skin, cx))
            .child(div().flex_1().min_h_0().child(self.diff.clone()))
            .into_any_element()
    }

    /// `↑ ↓ | Inline | Split | Hunks | WS | Wrap | Map | Auto ▾`.
    fn diff_bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let pane = self.diff.read(cx);
        let split = pane.is_split();
        let hunks = pane.hunks_only();
        let ws = pane.shows_whitespace();
        let wrap = pane.wraps();
        let encoding = pane.encoding().map(|c| c.name());
        let map = DiffPane::minimap_on(cx);
        let mut row = h_flex()
            .debug_selector(|| "rv-diff-bar".to_string())
            .flex_none()
            .gap(zpx(4.0))
            .px(zpx(4.0))
            .py(zpx(2.0))
            .items_center();
        let encoding_label = format!(
            "{} \u{25BE}",
            encoding.unwrap_or_else(|| d::B_ENCODING_AUTO.get())
        );
        let items: [(&'static str, String, bool, ReviewCmd); 9] = [
            ("prev-hunk", "\u{2191}".into(), false, ReviewCmd::PrevHunk),
            ("next-hunk", "\u{2193}".into(), false, ReviewCmd::NextHunk),
            (
                "mode-inline",
                format!("\u{25A5} {}", d::B_INLINE.get()),
                !split,
                ReviewCmd::ToggleLayout,
            ),
            (
                "mode-split",
                format!("\u{25A6} {}", d::B_SPLIT.get()),
                split,
                ReviewCmd::ToggleLayout,
            ),
            (
                "hunks",
                format!("\u{25A4} {}", d::B_HUNKS.get()),
                hunks,
                ReviewCmd::ToggleHunksOnly,
            ),
            (
                "ws",
                format!("\u{00B6} {}", d::B_WS.get()),
                ws,
                ReviewCmd::ToggleWhitespace,
            ),
            (
                "wrap",
                format!("\u{21B5} {}", d::B_WRAP.get()),
                wrap,
                ReviewCmd::ToggleWrap,
            ),
            (
                "map",
                format!("\u{25A7} {}", d::B_MAP.get()),
                map,
                ReviewCmd::ToggleMinimap,
            ),
            (
                "encoding",
                encoding_label,
                encoding.is_some(),
                ReviewCmd::ChooseEncoding,
            ),
        ];
        for (id, label, lit, cmd) in items {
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
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if !noop {
                    this.run_cmd(cmd, window, cx);
                }
            }));
            row = row.child(b);
        }
        row.into_any_element()
    }
}
