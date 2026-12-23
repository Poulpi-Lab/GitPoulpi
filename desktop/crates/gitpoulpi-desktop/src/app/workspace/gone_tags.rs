//! The tags a remote deleted, in the workspace: the refs feed the watch (`crate::gone_tags`), the notice
//! strip over the Log (`Review...`, `Later`), the dialog and what its answer sends to the daemon. The
//! terminal UI's `gone_tags::apply`: Delete locally is one `TagsDeletedOnRemote { delete: true }` request
//! (one undo entry), the unticked ones are kept (`delete: false`, not undoable), Keep all keeps every one.

use std::rc::Rc;

use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::banner_strips::{Strip, StripAct, StripBtn};
use super::Workspace;
use crate::commands::refs_ops::RefOp;
use crate::commands::status;
use crate::gone_tags::{self, Decision};

impl Workspace {
    /// The refs of this tab landed: the watch learns which tags wait for an answer.
    pub(super) fn sync_gone_tags(&mut self, cx: &mut Context<Self>) {
        let refs = self.refs.read(cx).snapshot().refs;
        gone_tags::sync(&self.backend.repo_root(), &refs);
        cx.notify();
    }

    /// `Git: Review Tags Deleted on the Remote...` (the notice's `Review...`).
    pub(super) fn review_gone_tags(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.backend.repo_root();
        gone_tags::later(&root);
        let me = cx.entity().downgrade();
        let on_decision: gone_tags::OnDecision = Rc::new(move |decision, cx| {
            let _ = me.update(cx, |ws, cx| ws.apply_gone_tags(decision, cx));
        });
        if !gone_tags::open(gone_tags::pending(&root), on_decision, window, cx) {
            self.say(msg::palette::WHY_NO_TAG_DELETED_ON_REMOTE.get(), cx);
        }
        cx.notify();
    }

    /// `Git: Hide the Deleted Tags Notice` (the notice's `Later`).
    pub(super) fn hide_gone_tags_notice(&mut self, cx: &mut Context<Self>) {
        gone_tags::later(&self.backend.repo_root());
        cx.notify();
    }

    /// Carries the dialog's answer out.
    fn apply_gone_tags(&mut self, decision: Decision, cx: &mut Context<Self>) {
        use msg::tag_where as t;
        match decision {
            Decision::Delete { delete, keep } => {
                if !keep.is_empty() {
                    self.backend.submit(Action::TagsDeletedOnRemote {
                        delete: false,
                        names: keep,
                    });
                }
                self.backend.submit(Action::TagsDeletedOnRemote {
                    delete: true,
                    names: delete,
                });
            }
            Decision::KeepAll(names) => {
                status::set(cx, t::msg_gone_kept(names.len() as u64));
                self.backend.submit(Action::TagsDeletedOnRemote {
                    delete: false,
                    names,
                });
            }
            Decision::NothingTicked => status::set(cx, t::MSG_GONE_NOTHING_TICKED.get()),
        }
    }

    /// The notice over the Log: how many tags, on which remotes, Review... and Later.
    pub(super) fn gone_tags_strip(&self) -> Option<Strip> {
        use msg::tag_where as t;
        let (count, remotes) = gone_tags::notice(&self.backend.repo_root())?;
        let button = |id, label: &str, op| StripBtn {
            id,
            label: label.to_string(),
            danger: false,
            act: StripAct::Refs(op),
            disabled: false,
        };
        Some(Strip {
            id: "gone-tags-notice",
            tip: None,
            fold: Vec::new(),
            texts: vec![gone_tags::notice_text(count, &remotes)],
            buttons: vec![
                button(
                    "gone-tags-review",
                    t::GONE_REVIEW.get(),
                    RefOp::ReviewGoneTags,
                ),
                button(
                    "gone-tags-later",
                    t::GONE_LATER.get(),
                    RefOp::HideGoneTagsNotice,
                ),
            ],
        })
    }
}
