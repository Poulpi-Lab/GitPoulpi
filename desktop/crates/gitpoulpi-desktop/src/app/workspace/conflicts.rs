//! Conflicts: Show Predicted Conflicts. The daemon's `PredictConflicts` (which base branch, an in-memory
//! merge, cached by head and base) is asked on demand and answered in a dialog: the files a merge with the
//! base would conflict on, then Merge, Rebase onto the base or Close. Both buttons are the branch menu's own
//! actions on the base branch (journaled, so one Undo takes each back; a conflicting merge stops in the
//! merge view like any other).

use gitpoulpi_core::domain::conflict_prevention::{ConflictPrediction, PredictionStatus};
use gitpoulpi_core::domain::{OperationKind, Ref, RefKind};
use gitpoulpi_i18n::msg::{conflict_prevention as t, menu_ref};
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

/// The most file rows the dialog lists at once (the terminal UI's popup shows ten).
const MAX_FILES: usize = 10;

/// The branch called `name` (`main`, or `origin/main` for a remote-tracking one), as a ref.
fn find_ref<'a>(refs: &'a [Ref], name: &str) -> Option<&'a Ref> {
    refs.iter().find(|r| match &r.kind {
        RefKind::LocalBranch { name: n } => n == name,
        RefKind::RemoteBranch { remote, name: n } => format!("{remote}/{n}") == name,
        RefKind::Tag { .. } => false,
    })
}

impl Workspace {
    /// Asks the daemon what a merge with the base branch would conflict on and shows the answer.
    pub fn show_predicted_conflicts(&mut self, cx: &mut Context<Self>) {
        let head = gitpoulpi_app::ref_rules::head_oid(&self.snapshot(cx).refs);
        let asked = self.backend.call_typed::<ConflictPrediction>(
            OperationKind::PredictConflicts,
            serde_json::json!({ "debounce_ms": 0 }),
        );
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _ = this.update(cx, |_, cx| match answer {
                Ok(p) => with_workspace(cx, move |ws, window, cx| {
                    ws.predicted_conflicts(p, head, window, cx)
                }),
                Err(why) => status::set_error(cx, why.to_string()),
            });
        })
        .detach();
    }

    fn predicted_conflicts(
        &mut self,
        p: ConflictPrediction,
        head: Option<gitpoulpi_core::domain::Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match p.status {
            PredictionStatus::Disabled => self.say(t::OFF_NOTE.get(), cx),
            // Only an answer for the commit that is checked out now counts.
            PredictionStatus::Conflicts
                if head.is_some_and(|h| p.head.as_deref() == Some(h.to_hex().as_str())) =>
            {
                self.conflicts_dialog(p, window, cx)
            }
            PredictionStatus::Superseded => self.show_predicted_conflicts(cx),
            _ => self.say(t::NONE_NOTE.get(), cx),
        }
    }

    fn conflicts_dialog(
        &mut self,
        p: ConflictPrediction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let base = p.base_ref.clone().unwrap_or_default();
        let mut lines = vec![t::popup_intro(&base)];
        // The terminal UI's list: ten rows, the last one says more follow (the dialog does not scroll).
        let shown = p.files.len().min(MAX_FILES);
        lines.extend(p.files.iter().take(shown).enumerate().map(|(i, f)| {
            if i + 1 == shown && p.files.len() > shown {
                format!("{f}  ...")
            } else {
                f.clone()
            }
        }));
        let spec = Spec {
            title: t::POPUP_TITLE.get().to_string(),
            lines,
            choices: vec![
                Choice::new(t::POPUP_MERGE.get()),
                Choice::new(t::POPUP_REBASE.get()),
                Choice::new(t::POPUP_CLOSE.get()),
            ],
            hint: gitpoulpi_i18n::msg::footer::CONFIRM_HINT
                .get()
                .trim()
                .to_string(),
            highlight_first: true,
            yes_no_keys: false,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix < 2 {
                    let base = base.clone();
                    with_workspace(cx, move |ws, _, cx| {
                        ws.merge_or_rebase_base(&base, ix == 1, cx)
                    });
                }
            },
            || {},
        );
    }

    /// The popup's two buttons: the base branch merged into this one, or this one rebased onto it.
    fn merge_or_rebase_base(&mut self, base: &str, rebase: bool, cx: &mut Context<Self>) {
        let Some(found) = find_ref(&self.snapshot(cx).refs, base).cloned() else {
            return self.say(
                gitpoulpi_i18n::msg::git_actions::NO_SUCH_LOCAL_BRANCH.get(),
                cx,
            );
        };
        if rebase {
            self.backend.submit(Action::Rebase(found));
            self.say(menu_ref::rebasing_onto(base), cx);
        } else {
            self.backend.submit(Action::Merge(found));
            self.say(menu_ref::merging(base), cx);
        }
    }
}
