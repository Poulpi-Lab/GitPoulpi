//! The toolbar's pull request chip: `GL !53` (the checked-out branch's request, coloured by its state) or
//! the dim `+ PR` (a pushed branch with none). Restated from the terminal UI's `hosting_ui::rows::chip`,
//! `chip_tooltip` and `open_chip_menu`: the same texts, the same conditions, the same menu.

use gitpoulpi_hosting::{PullRequestState, PullRequestSummary};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::{chip_visible, provider_tag, state_word};

use super::act::HostingAct;
use super::menus::{HostingMenu, MenuRow};
use super::state::HostingUi;
use crate::ref_menu::Item;

/// What the toolbar draws for the chip.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarChip {
    /// The label, without padding: `GL !53`, `+ PR`.
    pub text: String,
    /// The label one step narrower (`● #12`, `+`).
    pub short: String,
    /// The icon alone (the state glyph, `+`).
    pub icon: String,
    /// The request's state (its colour); `None` for the dim `+ PR` chip.
    pub state: Option<PullRequestState>,
}

impl ToolbarChip {
    /// Whether it shows a linked request (else it starts one).
    pub fn linked(&self) -> bool {
        self.state.is_some()
    }
}

/// The glyph of a request's state.
pub fn state_glyph(state: PullRequestState) -> &'static str {
    match state {
        PullRequestState::Open => "\u{25CF}",
        PullRequestState::Draft => "\u{25CB}",
        PullRequestState::Merged => "\u{25C6}",
        PullRequestState::Closed => "\u{2715}",
    }
}

fn row(label: String, act: HostingAct) -> MenuRow {
    (
        Item::Action {
            label,
            op: None,
            disabled: None,
            danger: false,
            key: None,
        },
        Some(act),
    )
}

impl HostingUi {
    /// The branch's request, unless it is finished and `ui.hide_finished_pr_chip` (`hide_finished`) hides it.
    fn shown_head_pr(&self, hide_finished: bool) -> Option<&PullRequestSummary> {
        self.head_pr()
            .filter(|pr| chip_visible(pr.state, hide_finished))
    }

    /// The toolbar chip, when there is something to say.
    pub fn chip(&self, hide_finished: bool) -> Option<ToolbarChip> {
        let snap = self.linked_snapshot().filter(|s| s.can_pulls)?;
        if let Some(pr) = self.shown_head_pr(hide_finished) {
            return Some(ToolbarChip {
                text: format!("{} {}", provider_tag(snap.kind), pr.iid_label),
                short: format!("{} {}", state_glyph(pr.state), pr.iid_label),
                icon: state_glyph(pr.state).to_string(),
                state: Some(pr.state),
            });
        }
        // No request, or a finished one hidden: the dim "new request" chip, as if the branch had none.
        let inputs = self.inputs()?;
        let known_none = snap.head_branch == inputs.head_branch && snap.problem.is_none();
        (inputs.head_pushed && known_none && inputs.head_branch.is_some()).then(|| ToolbarChip {
            text: format!("+ {}", msg::hosting_ui::PR_ABBR.get()),
            short: "+".to_string(),
            icon: "+".to_string(),
            state: None,
        })
    }

    /// The tooltip over the chip, one line per row.
    pub fn chip_tooltip(&self, hide_finished: bool) -> Vec<String> {
        let Some(pr) = self.shown_head_pr(hide_finished) else {
            return vec![
                msg::hosting_ui::TIP_NO_PR.get().to_string(),
                msg::hosting_ui::TIP_START_PR.get().to_string(),
            ];
        };
        vec![
            format!("{} {}", pr.iid_label, pr.title),
            msg::hosting_ui::tip_pr_detail(
                state_word(pr.state),
                &pr.source_branch,
                &pr.target_branch,
                &pr.author,
            ),
            msg::hosting_ui::TIP_CLICK_OPEN.get().to_string(),
        ]
    }

    /// The branch the dim chip starts a request for.
    pub fn chip_branch(&self) -> Option<String> {
        self.inputs().and_then(|i| i.head_branch.clone())
    }

    /// The chip's menu (right-click): the request's rows or "start one", Refresh and the profile switch.
    pub fn chip_menu(&self) -> Option<HostingMenu> {
        let snap = self.linked_snapshot()?;
        let mut rows: Vec<MenuRow> = Vec::new();
        let title;
        if let Some(pr) = self.head_pr() {
            title = format!("{} {}", pr.iid_label, pr.title);
            rows.push(row(
                msg::hosting_ui::OPEN_BROWSER.get().into(),
                HostingAct::OpenUrl(pr.web_url.clone()),
            ));
            rows.push(row(
                msg::hosting_ui::COPY_URL.get().into(),
                HostingAct::CopyText {
                    what: msg::hosting_ui::NOUN_PR_URL.get().into(),
                    text: pr.web_url.clone(),
                },
            ));
        } else {
            title = msg::hosting_ui::MENU_PR.get().to_string();
            if let Some(branch) = self.chip_branch() {
                rows.push(row(
                    msg::hosting_ui::START_PR.get().into(),
                    HostingAct::StartPullRequest(branch),
                ));
            }
        }
        rows.push(row(
            msg::hosting_ui::REFRESH.get().into(),
            HostingAct::Refresh,
        ));
        rows.push((Item::Separator, None));
        // The profile switch: one row per enabled hosting profile, then "automatic".
        let current = snap.profile_id.as_deref();
        let mut sub: Vec<MenuRow> = self
            .profiles()
            .iter()
            .filter(|i| {
                i.enabled && i.kind.category() == gitpoulpi_config::IntegrationCategory::Hosting
            })
            .map(|i| {
                let label = if i.name.trim().is_empty() {
                    i.host().unwrap_or_else(|| i.id.clone())
                } else {
                    i.name.clone()
                };
                row(
                    if current == Some(i.id.as_str()) {
                        msg::hosting_ui::profile_current(&label)
                    } else {
                        label
                    },
                    HostingAct::UseProfile(i.id.clone()),
                )
            })
            .collect();
        sub.push(row(
            msg::hosting_ui::AUTOMATIC_PROFILE.get().into(),
            HostingAct::AutomaticProfile,
        ));
        let acts = sub.iter().map(|(_, a)| a.clone()).collect();
        rows.push((
            Item::Submenu {
                label: msg::hosting_ui::switch_profile(&snap.profile_label),
                items: sub.into_iter().map(|(i, _)| i).collect(),
            },
            Some(HostingAct::Sub(acts)),
        ));
        Some(HostingMenu { title, rows })
    }
}
