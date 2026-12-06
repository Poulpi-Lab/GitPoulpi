//! What an agent's proposals (`ui propose ...`) need of one tab: each opens the dialog or editor a click on the
//! matching menu entry opens, filled with the agent's text and marked "Proposed by <agent>". Opening only sets
//! what a user would have typed; nothing here can submit anything. The surfaces' own confirm paths tell the
//! proposal's [`Mark`] what the user confirmed, and [`Workspace::agent_proposal_standing`] says whether the
//! surface is still there, so the window (`app/tabs/agent_propose.rs`) can settle the record.

use gitpoulpi_core::domain::{ConflictPicks, Oid, OperationKind, SplitPart, SplitSource};
use gitpoulpi_i18n::msg;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AppContext as _, Context, WeakEntity, Window};

use super::agent::AgentFail;
use super::{Center, Workspace};
use crate::agent_view::proposal::{Kind, Mark};
use crate::form_dialog::FormView;
use crate::history::facts::{self, Block};
use crate::history::{reword, split::SplitView};

/// What the tab remembers of the proposal it shows.
#[derive(Default)]
pub struct State {
    /// The form dialog (new branch, new tag) the proposal opened.
    pub(super) form: Option<WeakEntity<FormView>>,
    /// The split editor waits for the daemon to number the commit's changes.
    split_pending: bool,
    /// A proposal the editor could not take (the file moved, the plan did not fit): why.
    failed: Option<String>,
    /// A conflict proposal waiting for the merge view to be built.
    pub(super) conflict: Option<ConflictProposal>,
}

/// The conflict resolution an agent proposed, waiting for the file to open.
pub struct ConflictProposal {
    pub path: std::path::PathBuf,
    pub expected: [Option<Oid>; 3],
    pub picks: Option<Vec<ConflictPicks>>,
    pub content: Option<String>,
    pub mark: Mark,
}

/// Whether the surface of a proposal is still there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Open,
    Closed,
    Failed(String),
}

fn en<R>(f: impl FnOnce() -> R) -> R {
    gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, f)
}

impl Workspace {
    /// The Log shown, the commit `oid` selected; `NotFound` when the Log does not have it.
    fn agent_select_for_proposal(
        &mut self,
        oid: Oid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.log.read(cx).row_of(oid).is_none() {
            return Err(AgentFail::NotFound(en(|| {
                msg::agent_reason::LOG_COMMIT_TIMEOUT.get().to_string()
            })));
        }
        self.agent_show_log(window, cx);
        self.log.update(cx, |l, cx| l.select_oid(oid, cx));
        Ok(())
    }

    /// Whether a dialog or a history view already holds the user's attention.
    fn agent_proposal_busy(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        window.has_active_dialog(cx) || self.center == Center::Rewrite
    }

    fn agent_busy_refusal() -> AgentFail {
        AgentFail::Refused(en(|| msg::split_ui::AI_DIALOG_OPEN.get().to_string()))
    }

    /// The Reword popup over `commit`, its fields set to `message`.
    pub fn agent_propose_reword(
        &mut self,
        commit: Oid,
        message: &str,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.agent_proposal_busy(window, cx) {
            return Err(Self::agent_busy_refusal());
        }
        let (graph, refs) = self.log.read(cx).history_facts();
        let seed = match facts::reword_seed(&graph, &refs, commit) {
            Ok(seed) => seed,
            Err(Block::Say(why)) => return Err(AgentFail::NotFound(why)),
            Err(Block::OffBranch { .. }) => {
                return Err(AgentFail::NotFound(en(|| {
                    msg::edit_off_branch::body_none(gitpoulpi_core::domain::short(commit))
                })))
            }
        };
        self.agent_select_for_proposal(commit, window, cx)?;
        let view = reword::open_form(
            window,
            cx,
            self.backend.clone(),
            seed,
            gitpoulpi_app::palette::vocab::reword_ui::AmendScope::Message,
        );
        let message = message.to_string();
        view.update(cx, |v, cx| v.propose(mark, &message, window, cx));
        Ok(())
    }

    /// The New Branch form on `start_point`'s row, named `name`.
    pub fn agent_propose_branch(
        &mut self,
        name: &str,
        start_point: Oid,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.agent_proposal_busy(window, cx) {
            return Err(Self::agent_busy_refusal());
        }
        self.agent_select_for_proposal(start_point, window, cx)?;
        mark.set_proposed(name);
        let form = self.new_branch_form_marked(start_point, true, name, Some(mark), window, cx);
        self.agent_prop.form = Some(form.downgrade());
        Ok(())
    }

    /// The New Tag form on `target`'s row; with a message, the annotated form with its message filled.
    pub fn agent_propose_tag(
        &mut self,
        name: &str,
        target: Oid,
        message: Option<&str>,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.agent_proposal_busy(window, cx) {
            return Err(Self::agent_busy_refusal());
        }
        self.agent_select_for_proposal(target, window, cx)?;
        let typed = (name, message.unwrap_or(""));
        mark.set_proposed(&format!("{}\n{}", typed.0, typed.1));
        let form = self.new_tag_form_marked(
            target,
            true,
            message.is_some(),
            typed,
            Some(mark),
            window,
            cx,
        );
        self.agent_prop.form = Some(form.downgrade());
        Ok(())
    }

    /// The commit composer's Summary and Description, filled. Refused when it holds the user's own draft.
    pub fn agent_propose_message(
        &mut self,
        summary: &str,
        body: &str,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.right.read(cx).has_message(cx) {
            return Err(AgentFail::Refused(en(|| {
                msg::agent_reason::COMPOSER_DRAFT.get().to_string()
            })));
        }
        // The working changes row and the Status pane, as `ui show wip`.
        self.agent_show_log(window, cx);
        self.agent_select_wip(cx);
        let (summary, body) = (summary.to_string(), body.to_string());
        self.right.update(cx, |r, cx| {
            r.agent_propose_message(&summary, &body, mark, window, cx)
        });
        Ok(())
    }

    /// The split editor over `commit`, its parts filled from `parts` once the daemon has numbered the
    /// commit's changes. Nothing is split until the user applies it.
    pub fn agent_propose_split(
        &mut self,
        commit: Oid,
        parts: Vec<SplitPart>,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        if self.agent_proposal_busy(window, cx) {
            return Err(Self::agent_busy_refusal());
        }
        let (graph, refs) = self.log.read(cx).history_facts();
        if let Err(why) = gitpoulpi_app::reword::split_precheck(&graph, &refs, commit) {
            return Err(AgentFail::NotFound(why));
        }
        self.agent_select_for_proposal(commit, window, cx)?;
        let fut = self.backend.call_typed::<SplitSource>(
            OperationKind::SplitSource,
            serde_json::json!({ "commit": commit }),
        );
        self.agent_prop.split_pending = true;
        self.agent_prop.failed = None;
        cx.spawn_in(window, async move |this, cx| {
            let answer = fut.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.agent_split_arrived(answer, parts, mark, window, cx)
            });
        })
        .detach();
        Ok(())
    }

    fn agent_split_arrived(
        &mut self,
        answer: Result<SplitSource, gitpoulpi_core::Error>,
        parts: Vec<SplitPart>,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agent_prop.split_pending = false;
        match answer {
            Ok(source) => {
                // Another dialog opened meanwhile: the proposal is dropped, never forced over it.
                if window.has_active_dialog(cx) || self.center == Center::Rewrite {
                    self.agent_prop.failed =
                        Some(en(|| msg::split_ui::AI_DIALOG_OPEN.get().to_string()));
                    return;
                }
                let backend = self.backend.clone();
                let view = cx.new(|cx| SplitView::from_ai(backend, source, Ok(parts), window, cx));
                view.update(cx, |v, _| v.propose(mark));
                self.show_split(view, window, cx);
            }
            Err(error) => {
                self.agent_prop.failed = Some(crate::daemon::host::failure_text(&error));
            }
        }
        cx.notify();
    }

    /// The history rewrite workbench open with `recipe` in it. The user previews and applies.
    #[cfg(feature = "history-rewrite")]
    pub fn agent_propose_rewrite(
        &mut self,
        recipe: gitpoulpi_core::domain::rewrite::Recipe,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        use gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry;
        if self.agent_proposal_busy(window, cx) {
            return Err(Self::agent_busy_refusal());
        }
        self.open_rewrite(RewriteEntry::Workbench, window, cx);
        match self.hist.rewrite.clone() {
            Some(view) => {
                view.update(cx, |v, cx| v.propose(recipe, mark, window, cx));
                Ok(())
            }
            None => Err(Self::agent_busy_refusal()),
        }
    }

    /// The merge editor open on `path` with the agent's picks or content in the Output. The file is read by the
    /// daemon; the editor takes the proposal when it is built (`agent_take_conflict_proposal`).
    pub fn agent_propose_conflict(
        &mut self,
        proposal: ConflictProposal,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        let file = self
            .right
            .read(cx)
            .conflicted_paths()
            .into_iter()
            .find(|p| {
                *p == proposal.path
                    || p.to_string_lossy().replace('\\', "/") == proposal.path.to_string_lossy()
            });
        let Some(file) = file else {
            return Err(AgentFail::NotFound(en(|| {
                msg::agent_reason::not_conflicted(proposal.path.display())
            })));
        };
        let dirty = self
            .views
            .merge
            .as_ref()
            .is_some_and(|m| m.read(cx).is_dirty())
            || self
                .views
                .editor
                .as_ref()
                .is_some_and(|e| e.read(cx).is_dirty());
        if dirty {
            return Err(AgentFail::Refused(en(|| {
                msg::agent_reason::merge_editor_busy(file.display())
            })));
        }
        self.views.opening = None;
        self.agent_prop.failed = None;
        self.agent_prop.conflict = Some(ConflictProposal {
            path: file.clone(),
            ..proposal
        });
        self.request_merge_file(file, cx);
        Ok(())
    }

    /// The merge view of `path` was just built: hands it the proposal waiting for it, or says why not.
    pub(super) fn agent_take_conflict_proposal(
        &mut self,
        path: &std::path::Path,
        panel: &gpui_kit::Entity<crate::panels::merge::MergePanel>,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_core::domain::ResolveOptions;
        if self
            .agent_prop
            .conflict
            .as_ref()
            .is_none_or(|p| p.path != path)
        {
            return;
        }
        let Some(p) = self.agent_prop.conflict.take() else {
            return;
        };
        let stale = ResolveOptions::oids_of(&panel.read(cx).model().merge().entry) != p.expected;
        let filled = !stale
            && match (&p.picks, &p.content) {
                (Some(picks), _) => {
                    panel.update(cx, |m, cx| m.agent_propose_picks(picks, p.mark.clone(), cx))
                }
                (None, Some(text)) => panel.update(cx, |m, cx| {
                    m.agent_propose_content(text, p.mark.clone(), cx)
                }),
                (None, None) => false,
            };
        if !filled {
            self.agent_prop.failed = Some(en(|| {
                if stale {
                    msg::merge::MSG_AGENT_STALE.get().to_string()
                } else {
                    msg::merge::MSG_AGENT_NO_FIT.get().to_string()
                }
            }));
            // A proposal that cannot be applied leaves nothing of it on screen.
            if !panel.read(cx).is_dirty() {
                self.views.merge = None;
                self.views.subs.clear();
                if self.center == Center::Merge {
                    self.center = Center::Log;
                }
            }
        }
    }

    /// Whether the surface `kind` opened is still there, and whether it could not open at all.
    pub fn agent_proposal_standing(
        &mut self,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Standing {
        if let Some(why) = self.agent_prop.failed.take() {
            return Standing::Failed(why);
        }
        let open = match kind {
            Kind::Reword(oid) => {
                window.has_active_dialog(cx)
                    && reword::current(cx).is_some_and(|v| v.read(cx).commit() == oid)
            }
            Kind::Branch(_) | Kind::Tag(_) => {
                window.has_active_dialog(cx)
                    && self
                        .agent_prop
                        .form
                        .as_ref()
                        .is_some_and(|f| f.upgrade().is_some())
            }
            Kind::Split(oid) => {
                self.agent_prop.split_pending
                    || self
                        .hist
                        .split
                        .as_ref()
                        .is_some_and(|s| s.read(cx).commit() == oid)
            }
            #[cfg(feature = "history-rewrite")]
            Kind::Rewrite => self.hist.rewrite.is_some(),
            #[cfg(not(feature = "history-rewrite"))]
            Kind::Rewrite => false,
            Kind::Conflict => {
                self.agent_prop.conflict.is_some()
                    || self
                        .views
                        .merge
                        .as_ref()
                        .is_some_and(|m| m.read(cx).proposed_by().is_some())
            }
            Kind::CommitMessage => self.right.read(cx).proposed_by(cx).is_some(),
            // Not a surface of a tab: the window holds it.
            Kind::Sequence => true,
        };
        if open {
            Standing::Open
        } else {
            Standing::Closed
        }
    }
}
