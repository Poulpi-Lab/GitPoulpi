//! The header every page of the review shares (the terminal's `ReviewView::header`): the facts row
//! (branches, author, checks, merge state, size, and the pending-comments counter at its right end) and the
//! four metadata chips (assignees, reviewers, labels, milestone), each the picker of its field. The pages
//! below it (Overview, Files, Commits) only draw their own content.

use crate::zoom::zpx;
use gitpoulpi_hosting::{ChecksState, MergeState, PullRequestState};
use gitpoulpi_i18n::msg::hosting_ui as hosting;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::ReviewView;
use crate::panels::item::cards::clean;
use crate::panels::item::render::button;
use crate::theme::Skin;

impl ReviewView {
    /// The state word and colour of the request (the terminal's `state_look`).
    pub(super) fn state_look(&self, skin: &Skin) -> Option<(&'static str, Hsla)> {
        let state = self.loaded.as_ref()?.host.detail.summary.state;
        Some(match state {
            PullRequestState::Open => (hosting::STATE_OPEN.get(), skin.local),
            PullRequestState::Draft => (hosting::STATE_DRAFT.get(), skin.muted),
            PullRequestState::Merged => (hosting::STATE_MERGED.get(), skin.merged),
            PullRequestState::Closed => (hosting::STATE_CLOSED.get(), skin.danger),
        })
    }

    /// The facts as `(text, colour)`, in the terminal's order.
    pub(super) fn header_facts(&self, skin: &Skin) -> Vec<(String, Hsla)> {
        let Some(loaded) = self.loaded.as_ref() else {
            return Vec::new();
        };
        let d = &loaded.host.detail;
        let s = &d.summary;
        // GitLab's request carries no line counts: the files list has them.
        let (adds, dels, files) = match (d.additions, d.deletions, d.changed_files) {
            (Some(a), Some(b), Some(f)) => (Some(a), Some(b), Some(f)),
            _ if !loaded.host.files.is_empty() => (
                Some(loaded.host.files.iter().map(|f| f.additions).sum()),
                Some(loaded.host.files.iter().map(|f| f.deletions).sum()),
                Some(loaded.host.files.len() as u32),
            ),
            _ => (None, None, None),
        };
        let mut facts = vec![(
            format!("{} \u{2190} {}", s.target_branch, s.source_branch),
            skin.local,
        )];
        facts.push((msg::by_author(clean(&s.author)), skin.muted));
        match d.checks {
            Some(ChecksState::Passing) => facts.push((
                format!("\u{2713} {}", msg::CHECKS_PASSING.get()),
                skin.success,
            )),
            Some(ChecksState::Failing) => facts.push((
                format!("\u{2717} {}", msg::CHECKS_FAILING.get()),
                skin.danger,
            )),
            Some(ChecksState::Pending) => facts.push((
                format!("\u{25CF} {}", msg::CHECKS_PENDING.get()),
                skin.warning,
            )),
            None => {}
        }
        match d.merge_state {
            MergeState::Conflicting => {
                facts.push((format!("! {}", msg::MERGE_CONFLICTS.get()), skin.danger))
            }
            MergeState::Clean => facts.push((msg::MERGE_CLEAN.get().to_string(), skin.muted)),
            MergeState::Blocked => facts.push((msg::MERGE_BLOCKED.get().to_string(), skin.warning)),
            MergeState::Unknown => {}
        }
        if let (Some(a), Some(b), Some(f)) = (adds, dels, files) {
            facts.push((msg::size(u64::from(f), a, b), skin.muted));
        }
        facts
    }

    /// The header under the bar: facts with the pending counter, then the chips. `None` until the request
    /// is loaded.
    pub(super) fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::meta::MetaField;
        let loaded = self.loaded.as_ref()?;
        let s = &loaded.host.detail.summary;
        let pending = self.draft.comments.len() as u64;
        let facts = h_flex()
            .debug_selector(|| "rv-facts".to_string())
            .w_full()
            .items_start()
            .gap(zpx(14.0))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(zpx(14.0))
                    .text_xs()
                    .children(
                        self.header_facts(skin)
                            .into_iter()
                            .map(|(text, color)| div().text_color(color).child(text)),
                    ),
            )
            .when(pending > 0, |d| {
                // Comments waiting for Finish review: the terminal's counter, bold on the warning colour.
                d.child(
                    div()
                        .id("rv-pending")
                        .debug_selector(|| "rv-pending".into())
                        .flex_none()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(skin.warning)
                        .child(SharedString::from(msg::pending_counter(pending))),
                )
            });
        // Assignees, reviewers, labels, milestone: each chip is the picker of its field (muted and inert
        // when the provider takes no edits).
        let list = |items: &[String]| -> String {
            if items.is_empty() {
                msg::NONE.get().to_string()
            } else {
                clean(&items.join(", "))
            }
        };
        let none = || msg::NONE.get().to_string();
        let (assignees, reviewers, labels, milestone) = match loaded.host.meta.as_ref() {
            Some(m) => (
                list(&m.assignees),
                list(&m.reviewers),
                list(&m.labels),
                m.milestone.as_ref().map_or_else(none, |m| clean(&m.title)),
            ),
            None => (list(&s.assignees), list(&s.reviewers), none(), none()),
        };
        let editable = self.can_edit_meta();
        let mut chips = div().flex().flex_wrap().gap(zpx(6.0));
        for (i, (field, name, value)) in [
            (MetaField::Assignees, msg::CHIP_ASSIGNEES.get(), assignees),
            (MetaField::Reviewers, msg::CHIP_REVIEWERS.get(), reviewers),
            (MetaField::Labels, msg::CHIP_LABELS.get(), labels),
            (MetaField::Milestone, msg::CHIP_MILESTONE.get(), milestone),
        ]
        .into_iter()
        .enumerate()
        {
            let text = format!("{name}: {value}");
            chips = chips.child(if editable {
                button(("rv-meta", i), text, skin)
                    .debug_selector(move || format!("rv-meta-{i}"))
                    .border_color(crate::weight::note_color(
                        &format!("rv-meta-{i}-frame"),
                        skin.border,
                    ))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.edit_meta(field, window, cx)),
                    )
            } else {
                // Plain muted text, as the terminal UI's: no button frame where nothing can be edited.
                crate::weight::note_color(
                    &format!("rv-meta-{i}-frame"),
                    gpui_kit::transparent_black(),
                );
                div()
                    .id(("rv-meta", i))
                    .debug_selector(move || format!("rv-meta-{i}"))
                    .flex_none()
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(crate::weight::note_color(
                        &format!("rv-meta-{i}"),
                        skin.muted,
                    ))
                    .child(SharedString::from(text))
            });
        }
        // Row 1 (the terminal's): the request's title, bold, and its state as a chip at the right end.
        let title_row = h_flex()
            .debug_selector(|| "rv-heading".to_string())
            .w_full()
            .items_center()
            .gap(zpx(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(format!(
                        "{} {}",
                        s.iid_label,
                        clean(&s.title)
                    ))),
            )
            .children(self.state_look(skin).map(|(word, color)| {
                div()
                    .id("rv-state")
                    .debug_selector(|| "rv-state".to_string())
                    .flex_none()
                    .px(zpx(6.0))
                    .rounded(zpx(3.0))
                    .bg(color)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(skin.on_bright)
                    .child(word)
            }));
        let actions = self.action_row(skin, cx);
        Some(
            v_flex()
                .debug_selector(|| "rv-header".to_string())
                .flex_none()
                .gap(zpx(4.0))
                .px(zpx(8.0))
                .py(zpx(5.0))
                .border_b_1()
                .border_color(skin.border)
                .child(title_row)
                .child(facts)
                .child(chips)
                .child(actions)
                .into_any_element(),
        )
    }
}
