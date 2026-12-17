//! What the window does about branches, tags and stashes: running a [`RefOp`] on a target, checkout,
//! merge, delete and the like (a plan from `daemon::refs_ops`, asked about first when it says to), the
//! stash and tag commands, and Copy. The forms are in `ref_forms.rs`, the menu in `ref_menu_host.rs`.
//!
//! The rules live in `daemon::refs_ops` (pure, tested); this file only asks and submits. One submitted
//! action is one undo entry.

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{ClipboardItem, Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::refs_ops::RefOp;
use crate::commands::refs_pane_ops::RefsPaneOp;
use crate::commands::repo_ops::RepoOp;
use crate::daemon::refs_ops::{self as rules, Plan, Snapshot, TagDelete};
use crate::dialogs::{self, Choice, Spec};
use crate::ref_target::RefTarget;

/// A double-clicked remote branch whose local branch exists, once the comparison is asked.
struct RemoteLanding {
    local: String,
    upstream: String,
    remote_tip: Oid,
    is_head: bool,
}

impl Workspace {
    /// The refs, stashes and remotes of [`Workspace::snapshot`] without the Log's history and the merge
    /// policy: what a caller that reads only those needs. The full snapshot copies every commit the Log
    /// holds and reads the repository's settings files, which the link's every wake paid for
    /// (`tick_group_strip`) while a held key walked the Log.
    pub(in crate::app) fn refs_snapshot(&self, cx: &gpui_kit::App) -> Snapshot {
        self.refs.read(cx).snapshot()
    }

    pub(in crate::app) fn snapshot(&self, cx: &gpui_kit::App) -> Snapshot {
        self.refs
            .read(cx)
            .snapshot()
            .with_history(self.log.read(cx).graph(), self.merge_ff())
    }

    /// Whether a merge may fast-forward in this repository (its Merge options, else `git.merge_fast_forward`).
    pub(in crate::app) fn merge_ff(&self) -> gitpoulpi_core::domain::MergeFastForward {
        gitpoulpi_link::commit_settings::CommitSettings::load(
            &self.backend.repo_root(),
            &Default::default(),
        )
        .merge_ff
    }

    /// Runs a ref command. `target` is what a menu or a click names; without one the Refs sidebar's
    /// selection is used.
    pub fn run_ref_op(
        &mut self,
        op: RefOp,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        let from_menu = target.is_some();
        // The leader keys act on the Refs pane's selection as the terminal UI's, which always has one.
        let selected = match op {
            RefOp::Rebase | RefOp::DeleteSelected => {
                target.or_else(|| self.refs.read(cx).key_target())
            }
            _ => target.or_else(|| self.refs.read(cx).selected_target()),
        };
        let say = |this: &mut Self, text: &str, cx: &mut Context<Self>| this.say(text, cx);
        match op {
            RefOp::NewBranch => self.start_new_branch(None, window, cx),
            RefOp::NewBranchAtCommit => match self.log.read(cx).selected_commit() {
                Some(at) => self.start_new_branch(Some(at), window, cx),
                None => say(self, msg::input::SELECT_LOG_COMMIT_NOT_WIP.get(), cx),
            },
            RefOp::NewTag => self.start_new_tag(None, false, window, cx),
            RefOp::NewTagAtCommit | RefOp::NewAnnotatedTagAtCommit => {
                match self.log.read(cx).selected_commit() {
                    Some(at) => self.start_new_tag(
                        Some(at),
                        op == RefOp::NewAnnotatedTagAtCommit,
                        window,
                        cx,
                    ),
                    None => say(self, msg::input::SELECT_LOG_COMMIT_NOT_WIP.get(), cx),
                }
            }
            RefOp::Checkout => match selected {
                Some(t) => self.carry_out(rules::checkout_plan(&t, &snap), window, cx),
                None => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::Merge => match selected {
                Some(RefTarget::Local(n)) => {
                    self.carry_out(rules::merge_plan(&snap, &n), window, cx)
                }
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::Rebase => match selected {
                Some(RefTarget::Local(n)) => {
                    self.carry_out(rules::rebase_plan(&snap, &n), window, cx)
                }
                _ => say(self, msg::input::SELECT_LOCAL_BRANCH_REBASE.get(), cx),
            },
            // The menu's Rename puts the box over the row (`RenameSpot::Refs`), the palette's over
            // whichever spot is on screen (`RenameSpot::Auto`).
            RefOp::Rename => match selected {
                Some(RefTarget::Local(n)) if from_menu => self.start_rename_in_refs(n, window, cx),
                Some(RefTarget::Local(n)) => self.start_rename_anywhere(n, window, cx),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::SetUpstream => {
                let branch = match selected {
                    Some(RefTarget::Local(n)) => Some(n),
                    _ => snap.head().map(|h| h.0.to_string()),
                };
                match branch {
                    Some(n) => self.start_branch_remotes(n, window, cx),
                    None => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
                }
            }
            RefOp::FastForwardToCurrent | RefOp::FastForwardCurrentToThis => match selected {
                Some(t @ (RefTarget::Local(_) | RefTarget::Remote(_))) => {
                    let to_current = op == RefOp::FastForwardToCurrent;
                    if to_current && !matches!(t, RefTarget::Local(_)) {
                        say(self, msg::input::SELECT_BRANCH_REFS.get(), cx);
                    } else {
                        self.carry_out(rules::ff_plan(&snap, &t, to_current), window, cx);
                    }
                }
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::DeleteSelected => match selected {
                Some(RefTarget::Local(n)) => {
                    self.carry_out(rules::delete_branch_plan(&snap, &n), window, cx)
                }
                Some(t @ RefTarget::Remote(_)) => {
                    self.carry_out(rules::delete_remote_plan(&snap, &t, false), window, cx)
                }
                Some(RefTarget::Tag(n)) => self.start_tag_delete(n, false, snap, window, cx),
                // The terminal UI's `Ctrl+G d` in STASHES: `drop_stash_final`.
                Some(RefTarget::Stash(id)) => {
                    self.drop_stash(id, msg::input::drop_stash_final(id), window, cx)
                }
                Some(_) | None => say(self, msg::input::NO_REF_TO_DELETE.get(), cx),
            },
            RefOp::DeleteRemoteBranch | RefOp::DeleteBranchAndRemote => match selected {
                Some(t @ (RefTarget::Local(_) | RefTarget::Remote(_))) => self.carry_out(
                    rules::delete_remote_plan(&snap, &t, op == RefOp::DeleteBranchAndRemote),
                    window,
                    cx,
                ),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::DeleteTagFromRemote => match selected {
                Some(RefTarget::Tag(n)) => self.start_tag_delete(n, true, snap, window, cx),
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::PushTag => match selected {
                Some(RefTarget::Tag(n)) => {
                    self.carry_out(rules::push_tag_plan(&snap, &n), window, cx)
                }
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::ReviewGoneTags => self.review_gone_tags(window, cx),
            RefOp::HideGoneTagsNotice => self.hide_gone_tags_notice(cx),
            RefOp::FetchTag | RefOp::TakeRemoteTag | RefOp::ForcePushTag => match selected {
                Some(RefTarget::Tag(n)) => {
                    let plan = match op {
                        RefOp::FetchTag => rules::tag_fetch_plan(&snap, &n),
                        RefOp::TakeRemoteTag => rules::tag_take_remote_plan(&snap, &n),
                        _ => rules::tag_force_push_plan(&snap, &n),
                    };
                    self.carry_out(plan, window, cx)
                }
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::Sections(op) | RefOp::SectionRow(op) => self.run_refs_pane_op(op, window, cx),
            RefOp::TakeRemoteTagAt(i) | RefOp::ForcePushTagAt(i) => match selected {
                Some(RefTarget::Tag(n)) => {
                    let at = Some(usize::from(i));
                    let plan = if matches!(op, RefOp::TakeRemoteTagAt(_)) {
                        rules::tag_take_remote_plan_at(&snap, &n, at)
                    } else {
                        rules::tag_force_push_plan_at(&snap, &n, at)
                    };
                    self.carry_out(plan, window, cx)
                }
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::PushToTarget(i) => match selected {
                Some(RefTarget::Local(n)) => self.push_branch_to_target(&n, usize::from(i), cx),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::PullFromTarget(i) => match selected {
                Some(RefTarget::Local(n)) => self.pull_from_target(&n, usize::from(i), window, cx),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::MoveTagToCommit => match (selected, self.log.read(cx).selected_commit()) {
                (Some(RefTarget::Tag(n)), Some(commit)) => {
                    let graph = self.log.read(cx).graph();
                    let plan = rules::tag_move_plan(&snap, &n, commit, Some(&graph));
                    self.carry_out(plan, window, cx)
                }
                (Some(RefTarget::Tag(_)), None) => {
                    say(self, msg::input::SELECT_COMMIT_NOT_WIP.get(), cx)
                }
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::PushAllTags => self.carry_out(rules::push_all_tags_plan(&snap), window, cx),
            RefOp::AnnotateTag => match selected {
                Some(RefTarget::Tag(n)) => self.start_annotate(n, window, cx),
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::Copy(field) => match selected {
                Some(t) => self.copy_field(field, &t, &snap, cx),
                None => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::StashPush => {
                self.backend.stash_push(None);
                self.say(msg::input::STASHING.get(), cx);
            }
            RefOp::StashMessage => self.start_stash(window, cx),
            RefOp::StashPop | RefOp::StashApply | RefOp::StashDrop | RefOp::StashShow => {
                // The selected stash, else the latest one.
                let id = match selected {
                    Some(RefTarget::Stash(id)) => Some(id),
                    _ => snap.stashes.first().map(|s| s.id.0),
                };
                match id {
                    None => say(self, msg::input::NO_STASH_TO_POP.get(), cx),
                    // The palette's Stash Drop (no menu target) asks the terminal UI's plain question;
                    // the stash menu's row says the undo key (`run_stash`).
                    Some(id) if op == RefOp::StashDrop && !from_menu => {
                        self.drop_stash(id, msg::input::drop_stash(id), window, cx)
                    }
                    Some(id) => self.run_stash(op, id, &snap, window, cx),
                }
            }
            RefOp::StartPullRequest => match selected {
                Some(RefTarget::Local(n)) => {
                    let hosting = self.refs.read(cx).hosting().clone();
                    hosting.update(cx, |h, cx| h.create_pull_request_for(Some(n), window, cx));
                }
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::Reflog => match selected {
                // Out of this update: the panel reads the window's repository while it opens.
                Some(RefTarget::Local(n)) => window.defer(cx, move |window, cx| {
                    crate::panels::activity::open_safety(
                        crate::panels::activity::safety_model::Tab::Reflog,
                        Some(n),
                        window,
                        cx,
                    );
                }),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::PushToSelected => match selected {
                Some(RefTarget::Local(n)) => self.push_to_selected_of(n, cx),
                _ => say(self, msg::input::SELECT_BRANCH_REFS.get(), cx),
            },
            RefOp::CopyBranchLink => self.copy_branch_link(selected, cx),
            RefOp::Reveal => match selected {
                Some(t) => {
                    if !self.refs.update(cx, |r, cx| r.reveal(&t, cx)) {
                        say(self, &msg::git_actions::gone(t.name(), ""), cx);
                    }
                }
                None => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::ToggleHide | RefOp::ToggleSolo => match selected {
                Some(t) if t.kind().is_some() => {
                    let name = t.name();
                    self.refs.update(cx, |r, cx| {
                        if op == RefOp::ToggleHide {
                            r.toggle_hidden(&name, cx)
                        } else {
                            r.toggle_solo(&name, cx)
                        }
                    });
                }
                _ => say(self, msg::input::SELECT_REF_REFS.get(), cx),
            },
            RefOp::FolderHide => self.refs.update(cx, |r, cx| r.toggle_hidden_selected(cx)),
            RefOp::FolderSolo => self.refs.update(cx, |r, cx| r.toggle_solo_selected(cx)),
            RefOp::FoldBelow { expand } => {
                self.run_refs_pane_op(RefsPaneOp::FoldBelow { expand }, window, cx)
            }
            // The section the menu was opened on, never every section.
            RefOp::FoldAll { expand, section } => {
                let kind = section.and_then(crate::panels::refs::SectionKind::of_section);
                if expand {
                    self.refs.update(cx, |r, cx| r.expand_all_in(kind, cx));
                } else {
                    self.refs.update(cx, |r, cx| r.collapse_all_in(kind, cx));
                }
            }
            RefOp::SectionsMenu => self.run_refs_pane_op(RefsPaneOp::SectionsMenu, window, cx),
            RefOp::Repo(op) => self.run_repo_op(op, selected, window, cx),
            RefOp::DiffMenu(op) => self.run_diff_menu(op, window, cx),
            RefOp::BarButton(id) => self.bar_click(id, window, cx),
            RefOp::Stuck(op) => self.run_stuck_op(op, window, cx),
            RefOp::FlowRow(flow_cmd) => {
                window.defer(cx, move |window, cx| {
                    crate::commands::flow_ops::run(
                        crate::commands::flow_ops::FlowOp(flow_cmd),
                        window,
                        cx,
                    )
                });
            }
            RefOp::TransferRow(i) => {
                if let Some(act) = self.pending_transfer.get(i as usize).cloned() {
                    self.run_transfer(act, window, cx);
                }
            }
            RefOp::RemotePick(i) => self.remote_picked(i as usize, window, cx),
            RefOp::DropPick(i) => {
                let at = self.menu_origin(cx);
                self.pick_drop_target(i, at, window, cx);
            }
            RefOp::DropOnCurrent => match (selected, snap.head()) {
                (Some(source), Some((head, _))) => {
                    let at = self.menu_origin(cx);
                    self.open_drop_menu(
                        source,
                        RefTarget::Local(head.to_string()),
                        Default::default(),
                        at,
                        window,
                        cx,
                    );
                }
                (None, _) => say(self, msg::input::SELECT_REF_REFS.get(), cx),
                (_, None) => say(self, msg::menu_ref::FF_DETACHED.get(), cx),
            },
        }
    }

    /// A double click on a Refs row: a branch or tag is checked out, a stash shows its changes.
    pub(in crate::app) fn open_ref_row(
        &mut self,
        target: RefTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        match target {
            RefTarget::Worktree(_) => {
                self.run_repo_op(RepoOp::WorktreeOpen, Some(target), window, cx)
            }
            RefTarget::Submodule(_) => {
                self.run_repo_op(RepoOp::SubmoduleOpen, Some(target), window, cx)
            }
            RefTarget::Stash(id) => self.show_stash(snap.stash(id).and_then(|s| s.commit), cx),
            t => self.carry_out(rules::checkout_plan(&t, &snap), window, cx),
        }
    }

    /// Submits what a plan says, asking first when it says to.
    pub fn carry_out(&mut self, plan: Plan, window: &mut Window, cx: &mut Context<Self>) {
        match plan {
            Plan::Say(text) => self.say(text, cx),
            Plan::InteractiveRebase(drop) => {
                let (graph, _) = self.log.read(cx).history_facts();
                if let Some(view) =
                    crate::history::rebase::start_dropped(cx, self.backend.clone(), &graph, &drop)
                {
                    self.show_rebase(view, window, cx);
                }
            }
            Plan::Submit { action, said } => {
                self.backend.submit(action);
                if !said.is_empty() {
                    self.say(said, cx);
                }
            }
            Plan::CompareRemote {
                local,
                upstream,
                local_tip,
                remote_tip,
                is_head,
                said,
            } => {
                self.say(said, cx);
                let call = self.backend.call::<(u32, u32)>(
                    gitpoulpi_core::domain::OperationKind::AheadBehind,
                    serde_json::json!({ "tip": local_tip, "base": remote_tip }),
                );
                cx.spawn_in(window, async move |this, cx| {
                    // Not answered: what a double click always did.
                    let (ahead, behind) = call.await.unwrap_or_default();
                    let _ = this.update_in(cx, |ws, window, cx| {
                        ws.land_on_remote(
                            RemoteLanding {
                                local,
                                upstream,
                                remote_tip,
                                is_head,
                            },
                            (ahead, behind),
                            window,
                            cx,
                        )
                    });
                })
                .detach();
            }
            Plan::PullRequest(pr) => {
                let hosting = self.refs.read(cx).hosting().clone();
                hosting.update(cx, |h, cx| h.create_pull_request_for_drop(pr, window, cx));
            }
            // The form opens once the push ended well; a failed or canceled push keeps its own message.
            Plan::PushThenPullRequest { action, said, pr } => {
                let ticket = self.backend.submit_tracked(action);
                self.say(said, cx);
                self.when_done_in(ticket, window, cx, move |ws, window, cx| {
                    let hosting = ws.refs.read(cx).hosting().clone();
                    hosting.update(cx, |h, cx| h.create_pull_request_for_drop(pr, window, cx));
                });
            }
            Plan::Confirm {
                title,
                lines,
                word,
                danger,
                action,
                said,
            } => {
                let prompt = std::iter::once(title)
                    .chain(lines)
                    .collect::<Vec<_>>()
                    .join("\n");
                dialogs::confirm(window, cx, prompt, word, danger, move |cx| {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(action);
                        ws.say(said, cx);
                    });
                });
            }
        }
    }

    /// The comparison of a double-clicked remote branch with its local one is in: fast-forward with the
    /// checkout in one entry, ask merge or rebase of a diverged pair, or the plain checkout
    /// (`gitpoulpi_link::remote_checkout::next`, the terminal UI's rule and wording).
    fn land_on_remote(
        &mut self,
        landing: RemoteLanding,
        (ahead, behind): (u32, u32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_link::remote_checkout::{next, Next};
        let RemoteLanding {
            local,
            upstream,
            remote_tip,
            is_head,
        } = landing;
        use msg::git_actions as m;
        match next(ahead, behind, is_head) {
            Next::FastForward { checkout, commits } => {
                self.backend.submit(Action::FastForward {
                    branch: local.clone(),
                    target: remote_tip,
                    target_label: upstream.clone(),
                    checkout,
                    commits,
                });
                let line = if checkout {
                    m::checking_out_fast_forward(&local, &upstream)
                } else {
                    msg::menu_ref::fast_forwarding(&local, &upstream)
                };
                self.say(line, cx);
            }
            Next::Diverged {
                checkout_first: false,
            } => self.ask_diverged(local, upstream, window, cx),
            Next::Diverged {
                checkout_first: true,
            } => {
                let ticket = self
                    .backend
                    .submit_tracked(Action::CheckoutBranch(local.clone()));
                self.when_done_in(ticket, window, cx, move |ws, window, cx| {
                    ws.ask_diverged(local, upstream, window, cx)
                });
            }
            Next::Plain { checkout: true } => {
                self.backend.submit(Action::CheckoutBranch(local.clone()));
                self.say(m::checking_out_tracks(&local, &upstream), cx);
            }
            Next::Plain { checkout: false } => self.say(m::already_on(&local, &upstream), cx),
        }
    }

    /// `local` is checked out and has diverged from `upstream`: the menu asks Merge, Rebase or Cancel
    /// (the terminal UI's choice after the checkout); nothing is reset.
    fn ask_diverged(
        &mut self,
        local: String,
        upstream: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::git_actions as m;
        let rows = crate::ref_menu::diverged_items(&local, &upstream);
        let title = m::diverged_checkout_title(&local, &upstream);
        let at = self.menu_origin(cx);
        self.show_menu(
            move |cx| crate::ref_menu::RefMenu::for_drop(title, rows, at, cx),
            RefTarget::Local(local.clone()),
            Some(RefTarget::Remote(upstream.clone())),
            window,
            cx,
        );
        self.say(m::diverged_checkout_message(&local, &upstream), cx);
    }

    // -- tags and stashes ----------------------------------------------------------------------------

    pub(super) fn start_tag_delete(
        &mut self,
        name: String,
        want_remote: bool,
        snap: Snapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match rules::tag_delete_start(&snap, &name, want_remote) {
            TagDelete::Say(text) => self.say(text, cx),
            TagDelete::Plan(plan) => self.carry_out(*plan, window, cx),
            TagDelete::Ask(rows, first) => {
                use msg::tag_where as t;
                let on = snap.tag_place(&name).remotes;
                let spec = Spec {
                    title: t::DLG_TITLE.get().to_string(),
                    lines: vec![t::dlg_question(&name)],
                    choices: rows
                        .iter()
                        .map(|r| {
                            Choice::destructive(rules::tag_scope_label(r))
                                .detail(rules::tag_scope_detail(r, &on))
                        })
                        .collect(),
                    hint: t::DLG_HINT.get().to_string(),
                    highlight_first: true,
                    yes_no_keys: false,
                };
                dialogs::open_list(
                    window,
                    cx,
                    spec,
                    first,
                    move |ix, cx| {
                        let Some(scope) = rows.get(ix).cloned() else {
                            return;
                        };
                        with_workspace(cx, move |ws, window, cx| {
                            let snap = ws.snapshot(cx);
                            let plan = rules::tag_scope_plan(&snap, &name, &scope, &on);
                            ws.carry_out(plan, window, cx);
                        });
                    },
                    || {},
                );
            }
        }
    }

    /// Drops stash `id` after the question `title`: the terminal UI asks it in three words, by route
    /// (the stash menu's `confirm_drop_stash`, the palette's `drop_stash`, `Ctrl+G d`'s `drop_stash_final`).
    pub(super) fn drop_stash(
        &mut self,
        id: u32,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = Plan::Confirm {
            title,
            lines: Vec::new(),
            word: gitpoulpi_app::confirm_word::ConfirmWord::StashDrop,
            danger: true,
            action: Action::StashDrop(gitpoulpi_core::domain::StashId(id)),
            said: msg::input::drop_stash(id),
        };
        self.carry_out(plan, window, cx);
    }

    pub(super) fn run_stash(
        &mut self,
        op: RefOp,
        id: u32,
        snap: &Snapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sid = gitpoulpi_core::domain::StashId(id);
        match op {
            RefOp::StashPop => {
                self.backend.submit(Action::StashPop(sid));
                self.say(msg::menu_ref::popping_stash(id), cx);
            }
            RefOp::StashApply => {
                self.backend.submit(Action::StashApply(sid));
                self.say(msg::menu_ref::applying_stash(id), cx);
            }
            RefOp::StashDrop => {
                let key = gitpoulpi_app::keymap::current()
                    .shown(gitpoulpi_app::keymap::Action::GlobalUndo);
                self.drop_stash(id, msg::menu_ref::confirm_drop_stash(id, key), window, cx)
            }
            _ => self.show_stash(snap.stash(id).and_then(|s| s.commit), cx),
        }
    }

    /// Shows the changes of a stash in the diff pane.
    pub(super) fn show_stash(&mut self, commit: Option<Oid>, cx: &mut Context<Self>) {
        let Some(commit) = commit else {
            return self.say(msg::desktop::STASH_EMPTY.get(), cx);
        };
        let diff = self.backend.commit_diff(commit);
        cx.spawn(async move |this, cx| {
            let files = diff.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                if files.is_empty() {
                    return this.say(msg::desktop::STASH_EMPTY.get(), cx);
                }
                this.diff.update(cx, |d, cx| {
                    d.show_at(
                        std::sync::Arc::new(files),
                        0,
                        crate::panels::diff::DiffSource::Commit,
                        Some(commit),
                        None,
                        cx,
                    )
                });
                this.center = super::Center::Diff;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn copy_field(
        &mut self,
        field: gitpoulpi_app::palette::vocab::ref_menu::RefField,
        target: &RefTarget,
        snap: &Snapshot,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::palette::vocab::ref_menu::RefField as F;
        let text = match field {
            F::Name => Some(target.name()),
            F::FullRef => rules::qualified_ref_name(target),
            F::TargetSha => snap.oid_of(target).map(|o| o.to_hex()),
        };
        match text {
            Some(text) => {
                let preview: String = text.chars().take(24).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.say(msg::input::copied(field.label(), preview), cx);
            }
            None => self.say(msg::git_actions::gone(target.name(), ""), cx),
        }
    }
}
