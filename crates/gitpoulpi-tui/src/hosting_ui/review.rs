//! "Review": the entry points of the in-app code review that belong to the
//! sidebar's PULL REQUESTS list - the row menu entry, Enter on a row, and
//! the palette's `Review Pull Request...` (which lists the requests to
//! choose from, the same menu shape as `Open Issue...`). GitHub and GitLab
//! only (`hosting_menu::supports_review`).

use super::*;
use crate::review_view::ReviewTarget;
use gitpoulpi_link::hosting_menu::{self, PullOpening};

impl HostingUi {
    /// What opening a request of the list on screen does (the rules are
    /// `gitpoulpi_link::hosting_menu`'s).
    pub(super) fn pull_opening(&self) -> PullOpening {
        hosting_menu::pull_opening(self.linked_snapshot().and_then(|s| s.kind))
    }

    /// The action Enter, and the row menu's first row, run on `pr`: the
    /// review, else the conversation, else the page.
    pub(super) fn pull_action(&self, pr: &gitpoulpi_hosting::PullRequestSummary) -> HostingAction {
        match self.pull_opening() {
            PullOpening::Review => HostingAction::Review { number: pr.number },
            PullOpening::Conversation => HostingAction::Conversation {
                number: pr.number,
                pr: true,
            },
            PullOpening::Page => HostingAction::OpenUrl(pr.web_url.clone()),
        }
    }

    /// What the review of request `number` opens on, from the list on
    /// screen.
    pub(crate) fn review_target(&self, number: u64) -> Option<ReviewTarget> {
        #[cfg(feature = "review")]
        {
            let snap = self.linked_snapshot()?;
            let pr = snap.prs.iter().find(|p| p.number == number)?;
            let profile = snap.profile_id.clone()?;
            let all = (self.integrations)();
            let integration = all.iter().find(|i| i.id == profile)?.clone();
            hosting_menu::supports_review(integration.kind).then_some(())?;
            // Empty: the review picks the remote whose address is the request's project.
            let remote = snap.remote.clone();
            Some(ReviewTarget {
                integration,
                all,
                project: snap.project.clone(),
                number,
                iid_label: pr.iid_label.clone(),
                title: pr.title.clone(),
                remote,
                web_url: pr.web_url.clone(),
                source_branch: pr.source_branch.clone(),
                source_project: pr.source_project.clone(),
                target_branch: pr.target_branch.clone(),
                patch_set: None,
                compare_patch_set: None,
                repo_root: Some(self.repo_root.clone()),
            })
        }
        #[cfg(not(feature = "review"))]
        {
            let _ = number;
            None
        }
    }

    /// Whether a carried "review request `number`" can run: the list knows
    /// the request, or it is not coming (nothing is loading any more).
    pub(crate) fn review_ready(&self, number: u64) -> bool {
        self.review_target(number).is_some() || (self.snapshot.is_some() && !self.in_flight)
    }

    /// The effect of "review request `number`" (a menu row, Enter, the
    /// Radar's carried action).
    pub(crate) fn review_effect(&self, number: u64) -> HostingEffect {
        match self.review_target(number) {
            Some(target) => HostingEffect::Review(Box::new(target)),
            None => HostingEffect::Message(msg::hosting_ui::WHY_NO_REVIEW.get().to_string()),
        }
    }

    /// The palette command: a list of the requests to choose from.
    pub(super) fn review_command(&mut self, anchor: (u16, u16)) -> HostingEffect {
        let entries: Vec<Entry<HostingAction>> = self
            .linked_snapshot()
            .map(|snap| {
                hosting_menu::request_picker_rows(&snap.prs)
                    .into_iter()
                    .map(|row| {
                        Entry::action(row.label, HostingAction::Review { number: row.number })
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.menu = Some(ContextMenu::new(
            msg::hosting_ui::MENU_PICK_REVIEW.get(),
            entries,
            anchor.0,
            anchor.1,
        ));
        HostingEffect::None
    }
}
