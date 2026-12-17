//! The right pane while two or more Log rows are selected: "Comparing" with a Swap button, the counts of
//! what changed, one card per selected row (a click moves the Log cursor to that row), then the usual changed
//! files list of what differs between the oldest and the newest.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, Context, FontWeight, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::{Mode, RightEvent, RightPanel};
use crate::panels::log::compare::{CardKind, CompareSpec, EndMark};
use crate::theme::Skin;

impl RightPanel {
    /// Shows the comparison of the selected rows.
    pub fn show_compare(&mut self, spec: CompareSpec, cx: &mut Context<Self>) {
        self.selected = None;
        let fut = self.backend.target_diff(spec.target.clone());
        self.load_with(Mode::Compare(spec), fut, cx);
    }

    /// The comparison on show, if the pane is comparing.
    pub fn compare_spec(&self) -> Option<&CompareSpec> {
        match &self.mode {
            Mode::Compare(spec) => Some(spec),
            _ => None,
        }
    }

    pub(super) fn compare_view(
        &self,
        spec: &CompareSpec,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let now = gitpoulpi_core::time::unix_now();
        let swappable = spec.can_swap;
        let swap = div()
            .id("compare-swap")
            .debug_selector(|| "compare-swap".to_string())
            .px(zpx(8.0))
            .h(zpx(20.0))
            .flex()
            .items_center()
            .rounded(zpx(2.0))
            .text_xs()
            .border_1()
            .border_color(skin.border)
            .when(swappable, |d| {
                d.cursor_pointer()
                    .text_color(skin.accent)
                    .hover(|d| d.bg(skin.hover))
            })
            .when(!swappable, |d| d.text_color(skin.muted))
            .child(msg::compare::SWAP.get())
            .on_click(cx.listener(|_, _, _, cx| cx.emit(RightEvent::SwapCompare)));
        let cards = spec.cards.iter().map(|c| {
            let row = c.row;
            let tag = c.mark.map(|m| match m {
                EndMark::From => msg::compare::FROM_TAG.get(),
                EndMark::To => msg::compare::TO_TAG.get(),
            });
            let age = match c.kind {
                CardKind::Wip => String::new(),
                _ => gitpoulpi_app::compare::relative_age(now, c.timestamp),
            };
            v_flex()
                .id(("compare-card", row))
                .px(zpx(8.0))
                .py(zpx(3.0))
                .gap(zpx(1.0))
                .border_b_1()
                .border_color(skin.border)
                .hover(|d| d.bg(skin.hover))
                .child(
                    h_flex()
                        .gap(zpx(6.0))
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .truncate()
                                .child(match c.kind {
                                    CardKind::Wip => msg::compare::WORKING_TREE.get().to_string(),
                                    _ => c.author_name.clone(),
                                }),
                        )
                        .child(div().text_xs().text_color(skin.muted).child(age))
                        .child(div().flex_1())
                        .when_some(tag, |d, t| {
                            d.child(
                                div()
                                    .px(zpx(5.0))
                                    .text_xs()
                                    .rounded(zpx(2.0))
                                    .bg(skin.accent)
                                    .text_color(skin.on_button)
                                    .child(t),
                            )
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .truncate()
                        .child(match c.id {
                            Some(id) if c.kind == CardKind::Commit => {
                                format!("{} {}", crate::daemon::commit_ops::short(id), c.summary)
                            }
                            _ if c.kind == CardKind::Wip => {
                                msg::compare::UNCOMMITTED.get().to_string()
                            }
                            _ => c.summary.clone(),
                        }),
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(RightEvent::GoToRow(row))))
        });
        // The terminal UI's comparison (`commit_detail.rs` with `compare_cards`): "Comparing" with Swap on
        // its right, the counts of what changed between the two ends, then the cards (the range note
        // first when three or more rows are selected). The ends are named on their cards, not on lines
        // of their own.
        let (modified, added, deleted, renamed) = self.shown_counts();
        // The pane's first box: its title leaves the collapse chevron its room.
        let header = super::widgets::boxed_first(skin, msg::compare::TITLE.get().into(), None)
            .child(
                v_flex()
                    .px(zpx(8.0))
                    .pb(zpx(6.0))
                    .gap(zpx(3.0))
                    .child(
                        h_flex()
                            .items_center()
                            .child(
                                div()
                                    .debug_selector(|| "compare-header".to_string())
                                    .text_color(skin.accent)
                                    .child(msg::compare::HEADER.get()),
                            )
                            .child(div().flex_1())
                            .child(swap),
                    )
                    .child(self.counts_row(modified, added, deleted, renamed, skin))
                    .child(
                        v_flex()
                            .id("compare-cards")
                            .debug_selector(|| "compare-cards".to_string())
                            .max_h(zpx(180.0))
                            .overflow_y_scroll()
                            // No box: a hairline above the cards, one under each.
                            .border_t_1()
                            .border_color(skin.border)
                            .when(spec.rows > 2, |d| {
                                d.child(
                                    div()
                                        .px(zpx(8.0))
                                        .py(zpx(3.0))
                                        .text_xs()
                                        .text_color(skin.muted)
                                        .truncate()
                                        .child(msg::compare::range_note(spec.rows as u64)),
                                )
                            })
                            .children(cards),
                    ),
            );
        self.changed_files(header, skin, cx)
    }
}
