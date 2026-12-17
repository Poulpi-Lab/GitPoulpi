//! What the window does about worktrees, submodules and remotes: running a [`RepoOp`] on a target (a Refs
//! row, or the selection), the Create worktree form, the removal questions, the remote forms and the
//! push, pull and fetch rows of a branch's menu. The LFS commands are in `repo_lfs.rs`, the file menu in
//! `file_menu.rs`.
//!
//! The rules live in `daemon::repo_ops` (pure, tested); this file only asks and submits. One submitted
//! action is one undo entry (an edited remote that changes its name and its URL is several, each
//! written on its own).

use std::rc::Rc;

use gitpoulpi_core::domain::{Remote, Worktree};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::{Action, StepOutcome, Ticket};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{ClipboardItem, Context, Pixels, Point, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::file_ops;
use crate::commands::repo_ops::RepoOp;
use crate::daemon::repo_ops::{self as rules, WorktreeSeed};
use crate::dialogs;
use crate::form_dialog::{self, Field, FormSpec};
use crate::ref_menu::{Item, RefMenu};
use crate::ref_target::RefTarget;
use crate::repo_menu;

/// What the window remembers about LFS between two commands (see `repo_lfs.rs`).
#[derive(Default)]
pub(in crate::app) struct RepoState {
    pub lfs: Option<super::repo_lfs::LfsView>,
    /// The working-changes lists show only the LFS files.
    pub lfs_only: bool,
    /// `git.lfs_enabled` resolved for this repository when the LFS state was last read (the palette's LFS
    /// rows need it on, as the terminal UI's do).
    pub lfs_enabled: bool,
    /// The ref marked as a drop source (`m`), until it is dropped or marked again.
    pub ref_mark: Option<RefTarget>,
    /// A remote command waiting for its remote: the chooser's rows (`RefOp::RemotePick` picks one).
    pub remote_pick: Option<(RepoOp, Vec<String>)>,
}

impl Workspace {
    /// Runs a worktree, submodule, remote, LFS or file command. `target` is what a menu row or a click
    /// names; without one the Refs sidebar's selection is used.
    pub fn run_repo_op(
        &mut self,
        op: RepoOp,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = target.or_else(|| self.refs.read(cx).selected_target());
        // A command that names one remote, with no remote selected: the terminal UI asks which one first
        // (its chooser), even when there is only one.
        if let Some(caption) = remote_question(op) {
            if !matches!(
                target,
                Some(RefTarget::RemoteNode(_) | RefTarget::Remote(_))
            ) {
                return self.pick_remote(op, caption, window, cx);
            }
        }
        match op {
            RepoOp::WorktreeMenu => {
                let at = window.mouse_position();
                self.show_items(
                    repo_menu::worktree_plus(self.log.read(cx).selected_commit().is_some()),
                    RefTarget::Worktree(String::new()),
                    at,
                    window,
                    cx,
                );
            }
            RepoOp::SparseDialog => self.start_sparse(window, cx),
            RepoOp::WorktreeFromHead => self.worktree_from_head(false, window, cx),
            RepoOp::WorktreeChoose => self.worktree_from_head(true, window, cx),
            RepoOp::WorktreeFromRef => self.worktree_from_ref(target, window, cx),
            RepoOp::WorktreeAtCommit => match self.log.read(cx).selected_commit() {
                Some(at) => self.worktree_form(rules::seed_for_commit(at), false, window, cx),
                None => self.say(msg::worktree_manage::SELECT_A_COMMIT.get(), cx),
            },
            RepoOp::WorktreeOpen => match self.worktree_of(&target, cx) {
                Some(w) => self.open_repo(&w.path, cx),
                None => self.no_worktree(cx),
            },
            RepoOp::WorktreeOpenInMenu => match self.worktree_of(&target, cx) {
                Some(w) => {
                    let entries = file_ops::open_in_entries(&file_ops::External::current(cx));
                    let at = self.menu_origin(cx);
                    let key = RefTarget::Worktree(w.path.to_string_lossy().into_owned());
                    self.show_items(repo_menu::open_in_rows(&entries), key, at, window, cx);
                }
                None => self.no_worktree(cx),
            },
            RepoOp::WorktreeOpenIn(i) => match self.worktree_of(&target, cx) {
                Some(w) => {
                    let entry = file_ops::open_in_entries(&file_ops::External::current(cx))
                        .into_iter()
                        .nth(i as usize);
                    let config = crate::prefs::PrefsStore::get(cx).common().clone();
                    match entry {
                        Some(e) => match file_ops::run_open_in(&config, &e, &w.path) {
                            Ok(label) => self.say(msg::open_in_run::opening(&label), cx),
                            Err(why) => crate::problem::report(
                                cx,
                                crate::problem::Source::Tool,
                                &why,
                                Some(&w.path),
                            ),
                        },
                        None => crate::commands::status::set_error(
                            cx,
                            msg::open_in_run::no_entry(i as usize + 1),
                        ),
                    }
                }
                None => self.no_worktree(cx),
            },
            RepoOp::WorktreeMergeInto => self.start_worktree_merge(target, window, cx),
            RepoOp::WorktreeRemove => match self.worktree_of(&target, cx) {
                Some(w) => self.start_worktree_remove(w, window, cx),
                // A path the repository no longer lists: say so (the terminal UI's `not_listed`).
                None => match &target {
                    Some(RefTarget::Worktree(path)) if !path.is_empty() => {
                        self.say(msg::worktree_manage::not_listed(path), cx)
                    }
                    _ => self.no_worktree(cx),
                },
            },
            RepoOp::SubmoduleUpdate | RepoOp::SubmoduleInit | RepoOp::SubmoduleOpen => {
                self.submodule_op(op, target, cx)
            }
            RepoOp::SubmoduleUpdateAll => {
                self.backend.submit(rules::submodule_update_action(None));
                self.say(msg::input::UPDATING_SUBMODULES.get(), cx);
            }
            RepoOp::RemoteAdd => self.start_remote_add(None, window, cx),
            RepoOp::RemoteEdit => self.start_remote_edit(target, window, cx),
            RepoOp::RemoteRemove => self.start_remote_remove(target, window, cx),
            RepoOp::RemoteFetch => match self.remote_of(&target, cx) {
                Some(name) => {
                    self.backend.submit(Action::Fetch(name.clone()));
                    self.say(msg::remotes::fetching_one(name), cx);
                }
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::RemoteCopyName => match self.remote_of(&target, cx) {
                Some(name) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(name.clone()));
                    self.say(
                        msg::input::copied(msg::remotes::WHAT_REMOTE_NAME.get(), name),
                        cx,
                    );
                }
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::RemoteCopyLink => match self.remote_of(&target, cx) {
                Some(name) => self.copy_remote_link(name, cx),
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::RemoteSetDefault => match self.remote_of(&target, cx) {
                Some(name) => {
                    crate::daemon::default_remote::save(&self.backend.repo_root(), Some(&name));
                    self.say(msg::remotes::default_now(&name), cx);
                }
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::RemoteGraph { hide } => match self.remote_of(&target, cx) {
                Some(name) => {
                    self.refs
                        .update(cx, |r, cx| r.set_remote_hidden(&name, hide, cx));
                    self.say(
                        if hide {
                            msg::remotes::remote_hidden(&name)
                        } else {
                            msg::remotes::remote_shown(&name)
                        },
                        cx,
                    );
                }
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::RemoteActions => match self.remote_of(&target, cx) {
                Some(name) => {
                    let at = self.menu_origin(cx);
                    self.show_items(
                        repo_menu::remote_items(
                            &name,
                            self.refs.read(cx).is_default_remote(&name),
                            self.refs.read(cx).remote_is_hidden(&name),
                            self.refs.read(cx).is_leftover_remote(&name),
                        ),
                        RefTarget::RemoteNode(name),
                        at,
                        window,
                        cx,
                    );
                }
                None => self.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx),
            },
            RepoOp::BranchRemotes => self.run_ref_op(
                crate::commands::refs_ops::RefOp::SetUpstream,
                target,
                window,
                cx,
            ),
            RepoOp::BranchPush | RepoOp::BranchPull | RepoOp::BranchFetch => {
                self.branch_transfer(op, target, cx)
            }
            RepoOp::File(op) => self.run_file_op(op, target, window, cx),
            RepoOp::Pane(op) => self.run_pane_op(op, target, window, cx),
            other => self.run_lfs_op(other, target, window, cx),
        }
    }

    /// The terminal UI's "which remote?" chooser: a menu captioned `caption` listing every remote, the
    /// default one marked, opened at the Push button; the row picked runs `op` on that remote.
    fn pick_remote(
        &mut self,
        op: RepoOp,
        caption: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let names = self.refs_snapshot(cx).remote_names();
        if names.is_empty() {
            return self.say(msg::remotes::NO_REMOTE.get(), cx);
        }
        let items = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let label = if self.refs.read(cx).is_default_remote(name) {
                    format!("{name}  {}", msg::remotes::DEFAULT_MARK.get())
                } else {
                    name.clone()
                };
                Item::act(label, crate::commands::refs_ops::RefOp::RemotePick(i as u8))
            })
            .collect::<Vec<_>>();
        self.repo.remote_pick = Some((op, names));
        // At the Push button, as the terminal UI anchors its chooser (`remotes_ui::push_anchor`).
        let (at, corner) = self.push_anchor(window);
        self.show_menu(
            move |cx| {
                RefMenu::new(items, at, cx)
                    .with_title(caption)
                    .with_anchor(corner)
            },
            RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// A row of the remote chooser was picked.
    pub(in crate::app) fn remote_picked(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((op, names)) = self.repo.remote_pick.take() {
            if let Some(name) = names.get(i) {
                self.run_repo_op(op, Some(RefTarget::RemoteNode(name.clone())), window, cx);
            }
        }
    }

    /// Opens a menu of `items` at `at`; `target` is what its rows run on.
    pub(in crate::app) fn show_items(
        &mut self,
        items: Vec<Item>,
        target: RefTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.menu_title_of(&target, cx);
        // A remote's Fetch and Set as default rows explain themselves on hover, as the terminal's do.
        let tips = match &target {
            RefTarget::RemoteNode(name) => repo_menu::remote_tips(name),
            _ => Vec::new(),
        };
        self.show_menu(
            move |cx| {
                RefMenu::new(items, at, cx)
                    .with_title(title)
                    .with_tips(tips)
            },
            target,
            None,
            window,
            cx,
        );
    }

    /// The rows of the menu a Worktree, Submodule, remote or file target opens, `None` for the refs.
    pub(in crate::app) fn repo_target_items(
        &self,
        target: &RefTarget,
        cx: &gpui_kit::App,
    ) -> Option<Vec<Item>> {
        match target {
            RefTarget::Worktree(_) => self.worktree_of(&Some(target.clone()), cx).map(|w| {
                repo_menu::worktree_items(
                    &w,
                    &file_ops::open_in_entries(&file_ops::External::current(cx)),
                )
            }),
            RefTarget::Submodule(p) => {
                let refs = self.refs.read(cx);
                rules::find_submodule(refs.submodules(), p).map(repo_menu::submodule_items)
            }
            RefTarget::RemoteNode(name) => Some(repo_menu::remote_items(
                name,
                self.refs.read(cx).is_default_remote(name),
                self.refs.read(cx).remote_is_hidden(name),
                self.refs.read(cx).is_leftover_remote(name),
            )),
            _ => None,
        }
    }

    fn no_worktree(&mut self, cx: &mut Context<Self>) {
        self.say(msg::worktree_manage::SELECT_A_WORKTREE.get(), cx);
    }

    fn worktree_of(&self, target: &Option<RefTarget>, cx: &gpui_kit::App) -> Option<Worktree> {
        let Some(RefTarget::Worktree(path)) = target else {
            return None;
        };
        self.refs
            .read(cx)
            .worktrees()
            .iter()
            .find(|w| crate::ref_target::same_folder_text(&w.path.to_string_lossy(), path))
            .cloned()
    }

    /// Runs `then` once the action under `ticket` succeeded.
    pub(in crate::app) fn when_done(
        &mut self,
        ticket: Ticket,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let notifier = self.backend.notifier().clone();
        let mut seen = notifier.epoch();
        let mut then = Some(then);
        cx.spawn(async move |this, cx| loop {
            for outcome in gitpoulpi_link::take_for(ticket) {
                match outcome {
                    StepOutcome::Ok(_) => {
                        if let Some(f) = then.take() {
                            let _ = this.update(cx, |this, cx| f(this, cx));
                        }
                        return;
                    }
                    StepOutcome::Failed { .. } | StepOutcome::Canceled => return,
                    StepOutcome::NeedsUser(_) => {}
                }
            }
            notifier.changed(&mut seen).await;
        })
        .detach();
    }

    /// [`Self::when_done`] for a step that needs the window (it opens a form).
    pub(in crate::app) fn when_done_in(
        &mut self,
        ticket: Ticket,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let notifier = self.backend.notifier().clone();
        let mut seen = notifier.epoch();
        let mut then = Some(then);
        cx.spawn_in(window, async move |this, cx| loop {
            for outcome in gitpoulpi_link::take_for(ticket) {
                match outcome {
                    StepOutcome::Ok(_) => {
                        if let Some(f) = then.take() {
                            let _ = this.update_in(cx, |this, window, cx| f(this, window, cx));
                        }
                        return;
                    }
                    StepOutcome::Failed { .. } | StepOutcome::Canceled => return,
                    StepOutcome::NeedsUser(_) => {}
                }
            }
            notifier.changed(&mut seen).await;
        })
        .detach();
    }

    // -- worktrees -------------------------------------------------------------------------------------

    fn worktree_from_head(&mut self, choose: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.with_head(window, cx, move |this, head, window, cx| {
            let refs = this.refs_snapshot(cx).refs;
            match rules::seed_from_head(&refs, Some(head)) {
                Some(seed) => this.worktree_form(seed, choose, window, cx),
                None => this.say(msg::worktree_manage::NO_HEAD.get(), cx),
            }
        });
    }

    /// The Create worktree form for a request's branch: the local branch when there is one, else a new local
    /// branch started at the remote one (what the terminal UI's `radar_worktree` does).
    pub(super) fn radar_worktree(
        &mut self,
        branch: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_core::domain::{RefKind, WorktreeStart};
        let snap = self.snapshot(cx);
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let local = snap
            .refs
            .iter()
            .any(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch));
        let remote = snap.refs.iter().find_map(|r| match &r.kind {
            RefKind::RemoteBranch { remote, name } if name == branch => {
                Some((remote.clone(), r.target))
            }
            _ => None,
        });
        let seed = match (local, remote) {
            (true, _) => WorktreeSeed {
                start: WorktreeStart::Branch(branch.to_string()),
                label: branch.to_string(),
                new_branch: String::new(),
                branch_busy: worktrees
                    .iter()
                    .any(|w| w.branch.as_deref() == Some(branch))
                    || snap.refs.iter().any(|r| {
                        r.is_head
                            && matches!(&r.kind, RefKind::LocalBranch { name } if name == branch)
                    }),
            },
            (false, Some((remote, target))) => WorktreeSeed {
                start: WorktreeStart::Commit(target),
                label: format!("{remote}/{branch}"),
                new_branch: branch.to_string(),
                branch_busy: false,
            },
            (false, None) => {
                let hint = gitpoulpi_app::keymap::paren(
                    &gitpoulpi_app::keymap::current(),
                    gitpoulpi_app::keymap::Action::GitFetchAll,
                );
                return self.say(msg::input::branch_not_here(branch, hint), cx);
            }
        };
        self.worktree_form(seed, false, window, cx);
    }

    fn worktree_from_ref(
        &mut self,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let kind = match &target {
            Some(RefTarget::Local(n)) => rules::SeedKind::Local(n),
            Some(RefTarget::Remote(n)) => rules::SeedKind::Remote(n),
            Some(RefTarget::Tag(n)) => rules::SeedKind::Tag(n),
            _ => return self.say(msg::input::SELECT_REF_REFS.get(), cx),
        };
        match rules::seed_for_ref(kind, &snap.refs, &worktrees) {
            Some(seed) => self.worktree_form(seed, false, window, cx),
            None => self.say(msg::input::SELECT_REF_REFS.get(), cx),
        }
    }

    /// `Repository: Sparse Checkout...`: the terminal UI's dialog, with what the repository has now.
    fn start_sparse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.backend.call::<gitpoulpi_core::domain::SparseState>(
            gitpoulpi_core::domain::OperationKind::SparseStatus,
            serde_json::json!({}),
        );
        cx.spawn_in(window, async move |this, cx| {
            let state = state.await.unwrap_or_default();
            let _ = this.update_in(cx, |this, window, cx| this.sparse_form(state, window, cx));
        })
        .detach();
    }

    fn sparse_form(
        &mut self,
        state: gitpoulpi_core::domain::SparseState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::sparse as m;
        let spec = FormSpec {
            title: m::TITLE.get().to_string(),
            intro: vec![if state.enabled {
                m::STATUS_ON.get().to_string()
            } else {
                m::STATUS_OFF.get().to_string()
            }],
            fields: vec![Field::text(
                m::DIRECTORIES.get(),
                m::DIRECTORIES_HINT,
                &if state.enabled {
                    state.dirs.join(" ")
                } else {
                    String::new()
                },
            )],
            submit: m::APPLY.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |v| gitpoulpi_app::settings::repo::parse_sparse_dirs(v.text(0)).map(|_| ()),
            move |v, _, cx| {
                if let Ok(dirs) = gitpoulpi_app::settings::repo::parse_sparse_dirs(v.text(0)) {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(Action::SparseSet { dirs });
                        ws.say(m::APPLYING.get(), cx);
                    });
                }
            },
        );
        form.update(cx, |f, cx| {
            f.add_note(0, m::NOTE.get().to_string(), cx);
            f.set_hints(
                || {
                    vec![
                        ("Tab".to_string(), msg::dialog::HINT_NEXT.get().to_string()),
                        ("Enter".to_string(), m::HINT_APPLY.get().to_string()),
                        (
                            "Ctrl+U".to_string(),
                            msg::dialog::HINT_CLEAR_FIELD.get().to_string(),
                        ),
                    ]
                },
                cx,
            );
            // Back to a full checkout: only offered while the checkout is sparse.
            if state.enabled {
                f.add_button(
                    m::DISABLE.get().to_string(),
                    Rc::new(|window, cx| {
                        window.close_dialog(cx);
                        with_workspace(cx, move |ws, _, cx| {
                            ws.backend.submit(Action::SparseDisable);
                            ws.say(m::DISABLING.get(), cx);
                        });
                    }),
                    cx,
                );
            }
        });
    }

    pub(super) fn add_worktree(
        &mut self,
        path: std::path::PathBuf,
        opts: gitpoulpi_core::domain::WorktreeAddOptions,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        let said = msg::repo_dialogs::creating_worktree(path.display());
        let ticket = self
            .backend
            .submit_tracked(rules::worktree_add_action(path.clone(), opts));
        self.say(said, cx);
        if open {
            self.when_done(ticket, cx, move |ws, cx| ws.open_repo(&path, cx));
        }
    }

    // -- submodules ------------------------------------------------------------------------------------

    fn submodule_op(&mut self, op: RepoOp, target: Option<RefTarget>, cx: &mut Context<Self>) {
        let Some(RefTarget::Submodule(path)) = target else {
            return self.say(msg::submodules_ui::SELECT_FIRST.get(), cx);
        };
        let Some(sub) = rules::find_submodule(self.refs.read(cx).submodules(), &path).cloned()
        else {
            return self.say(msg::submodules_ui::no_longer(&path), cx);
        };
        match op {
            RepoOp::SubmoduleUpdate => {
                self.backend
                    .submit(rules::submodule_update_action(Some(&path)));
                self.say(msg::input::submodule_updating(&path), cx);
            }
            RepoOp::SubmoduleInit => {
                self.backend.submit(rules::submodule_init_action(&path));
                self.say(msg::input::submodule_registering(&path), cx);
            }
            _ => match rules::submodule_folder(&self.backend.repo_root(), &sub) {
                Ok(folder) => self.open_repo(&folder, cx),
                Err(why) => {
                    self.say(why, cx);
                    // Not cloned yet: the guided question (initialise and update it, or cancel).
                    if sub.state == gitpoulpi_core::domain::SubmoduleState::Uninitialized {
                        self.offer_guided(
                            gitpoulpi_core::domain::guided::Guidance::SubmoduleNotInitialised {
                                path: sub.path.clone(),
                            },
                            cx,
                        );
                    }
                }
            },
        }
    }

    // -- remotes ---------------------------------------------------------------------------------------

    /// The remote a target names: a remote node, a remote branch's remote, else the only remote.
    /// Copies the web page of `remote` (the link a browser opens), when the remote is a web-hosted one.
    fn copy_remote_link(&mut self, remote: String, cx: &mut Context<Self>) {
        let remotes = self.backend.remotes();
        cx.spawn(async move |this, cx| {
            let remotes = remotes.await;
            let _ = this.update(cx, |this, cx| {
                let found = remotes
                    .unwrap_or_default()
                    .into_iter()
                    .find(|r| r.name == remote);
                let Some(found) = found else {
                    return this.say(msg::remotes::SELECT_REMOTE_FIRST.get(), cx);
                };
                match gitpoulpi_hosting::remote_web_base(&found.fetch_url) {
                    Some((base, project)) => {
                        let url = format!("{base}/{project}");
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                        this.say(
                            msg::input::copied(msg::remotes::WHAT_REMOTE_LINK.get(), url),
                            cx,
                        );
                    }
                    None => this.say(msg::remotes::not_web_url(&found.fetch_url), cx),
                }
            });
        })
        .detach();
    }

    fn remote_of(&self, target: &Option<RefTarget>, cx: &gpui_kit::App) -> Option<String> {
        let names = self.refs_snapshot(cx).remote_names();
        match target {
            Some(RefTarget::RemoteNode(n)) => Some(n.clone()),
            Some(RefTarget::Remote(full)) => names
                .iter()
                .filter(|n| {
                    full.strip_prefix(n.as_str())
                        .is_some_and(|r| r.starts_with('/'))
                })
                .max_by_key(|n| n.len())
                .cloned(),
            _ if names.len() == 1 => names.into_iter().next(),
            _ => None,
        }
    }

    /// Reads the remotes, then runs `then` with them.
    fn with_remotes(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<Remote>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let remotes = self.backend.remotes();
        cx.spawn_in(window, async move |this, cx| {
            let list = remotes.await;
            let _ = this.update_in(cx, |this, window, cx| match list {
                Ok(list) => then(this, list, window, cx),
                Err(why) => crate::commands::status::set_error(cx, why),
            });
        })
        .detach();
    }

    /// The Add remote form; `named` fills the name in (a leftover namespace: the address is what is left to
    /// type, so the keyboard starts there).
    pub(super) fn start_remote_add(
        &mut self,
        named: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::remotes as m;
        self.with_remotes(window, cx, move |_, remotes, window, cx| {
            let spec = FormSpec {
                title: m::FORM_ADD_TITLE.get().to_string(),
                intro: Vec::new(),
                fields: vec![
                    Field::text(
                        msg::remotes::FORM_NAME.get(),
                        "",
                        named.as_deref().unwrap_or(""),
                    ),
                    Field::text(
                        msg::remotes::FORM_FETCH_URL.get(),
                        "https://host/owner/repo.git",
                        "",
                    ),
                    Field::text(
                        msg::remotes::FORM_PUSH_URL.get(),
                        m::FORM_PUSH_PLACEHOLDER,
                        "",
                    ),
                ],
                submit: m::FORM_ADD_BUTTON.get().to_string(),
                cancel: msg::dialog::CANCEL.get().to_string(),
            };
            // The terminal UI's rule: a push URL is judged only when it is a separate one.
            let check = Rc::new(move |v: &form_dialog::Values| {
                rules::validate_remote_name(v.text(0), &remotes, None)?;
                rules::validate_remote_url(v.text(1)).map_err(m::fetch_url_error)?;
                if !v.text(2).is_empty() && v.text(2) != v.text(1) {
                    rules::validate_remote_url(v.text(2)).map_err(m::push_url_error)?;
                }
                Ok(())
            });
            let validate = check.clone();
            let form = form_dialog::open(
                window,
                cx,
                spec,
                move |v| validate(v),
                move |v, _, cx| {
                    let (name, url) = (v.text(0).to_string(), v.text(1).to_string());
                    let push = (!v.text(2).is_empty() && v.text(2) != v.text(1))
                        .then(|| v.text(2).to_string());
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(Action::RemoteAdd {
                            name: name.clone(),
                            url,
                        });
                        if let Some(url) = push {
                            ws.backend.submit(Action::RemoteSetPushUrl {
                                name: name.clone(),
                                url: Some(url),
                            });
                        }
                        ws.say(msg::remotes::adding_remote(&name), cx);
                    });
                },
            );
            // The terminal UI's popup: a "URL" tab, then each label left of its field
            // (`remotes_ui/form.rs`, `RemoteFormTab::label`, untranslated there too).
            form.update(cx, |f, cx| f.set_labels_beside(vec!["URL".into()], cx));
            if named.is_some() {
                window.defer(cx, move |window, cx| {
                    form.update(cx, |f, cx| f.focus_field(1, window, cx))
                });
            }
        });
    }

    fn start_remote_edit(
        &mut self,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::remotes as m;
        let Some(name) = self.remote_of(&target, cx) else {
            return self.say(m::SELECT_REMOTE_FIRST.get(), cx);
        };
        self.with_remotes(window, cx, move |this, remotes, window, cx| {
            let Some(old) = remotes.iter().find(|r| r.name == name).cloned() else {
                // Nothing to edit, but the branches say it was once a remote: the form that gives it an
                // address again, never an error (the terminal UI's rule).
                let names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
                let refs = this.refs_snapshot(cx).refs;
                if rules::leftover_names(&refs, &names, true).contains(&name) {
                    return this.start_remote_add(Some(name), window, cx);
                }
                return this.say(msg::git_actions::gone(&name, ""), cx);
            };
            let spec = FormSpec {
                title: m::form_edit_title(&name),
                intro: Vec::new(),
                fields: vec![
                    Field::text(msg::remotes::FORM_NAME.get(), "", &old.name),
                    Field::text(
                        msg::remotes::FORM_FETCH_URL.get(),
                        "https://host/owner/repo.git",
                        &old.fetch_url,
                    ),
                    Field::text(
                        msg::remotes::FORM_PUSH_URL.get(),
                        m::FORM_PUSH_PLACEHOLDER,
                        // Empty when the remote pushes where it fetches (the terminal UI's rule).
                        old.push_url
                            .as_deref()
                            .filter(|p| *p != old.fetch_url)
                            .unwrap_or(""),
                    ),
                ],
                submit: m::FORM_SAVE.get().to_string(),
                cancel: msg::dialog::CANCEL.get().to_string(),
            };
            let kept = old.name.clone();
            let (old_fetch, old_push) = (
                old.fetch_url.clone(),
                old.push_url
                    .clone()
                    .unwrap_or_else(|| old.fetch_url.clone()),
            );
            let check = move |v: &form_dialog::Values| {
                rules::validate_remote_name(v.text(0), &remotes, Some(&kept))?;
                // Only a URL the user typed is judged: one the remote already had is left alone.
                if v.text(1) != old_fetch {
                    rules::validate_remote_url(v.text(1)).map_err(m::fetch_url_error)?;
                }
                if !v.text(2).is_empty() && v.text(2) != v.text(1) && v.text(2) != old_push {
                    rules::validate_remote_url(v.text(2)).map_err(m::push_url_error)?;
                }
                Ok(())
            };
            let form = form_dialog::open(window, cx, spec, check, move |v, _, cx| {
                let actions = rules::remote_edit_actions(&old, v.text(0), v.text(1), v.text(2));
                with_workspace(cx, move |ws, _, cx| {
                    let said = if actions.is_empty() {
                        msg::remotes::nothing_changed(&old.name)
                    } else {
                        msg::remotes::saving_remote(&old.name)
                    };
                    for action in actions {
                        ws.backend.submit(action);
                    }
                    ws.say(said, cx);
                });
            });
            form.update(cx, |f, cx| f.set_labels_beside(vec!["URL".into()], cx));
            // The terminal UI's edit form starts on the fetch URL.
            window.defer(cx, move |window, cx| {
                form.update(cx, |f, cx| f.focus_field(1, window, cx))
            });
        });
    }

    fn start_remote_remove(
        &mut self,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::remotes as m;
        let Some(name) = self.remote_of(&target, cx) else {
            return self.say(m::SELECT_REMOTE_FIRST.get(), cx);
        };
        // A leftover namespace has its own wording: only its remote-tracking branches go.
        let leftover = self.refs.read(cx).is_leftover_remote(&name);
        let text = if leftover {
            m::remove_leftover_confirm(&name)
        } else {
            m::remove_confirm(&name)
        };
        // The terminal UI's `PendingDestructive::RemoveRemote` confirmation.
        dialogs::confirm(
            window,
            cx,
            text,
            gitpoulpi_app::confirm_word::ConfirmWord::Remove,
            true,
            move |cx| {
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend.submit(Action::RemoteRemove(name.clone()));
                    ws.say(msg::link::remote_removed(&name), cx);
                });
            },
        );
    }

    /// The push, pull and fetch rows of a branch's menu: the branch's remote is its upstream's, else
    /// `origin`, else the only one.
    fn branch_transfer(&mut self, op: RepoOp, target: Option<RefTarget>, cx: &mut Context<Self>) {
        let snap = self.snapshot(cx);
        let branch = match target {
            Some(RefTarget::Local(n)) => Some(n),
            _ => snap.head().map(|h| h.0.to_string()),
        };
        let Some(branch) = branch else {
            return self.say(msg::desktop::PUSH_DETACHED.get(), cx);
        };
        if op == RepoOp::BranchPull {
            let action = Action::Pull(gitpoulpi_core::domain::PullOptions::default());
            let said = action.activity_label();
            self.backend.submit(action);
            return self.say(said, cx);
        }
        let remotes = self.backend.remotes();
        cx.spawn(async move |this, cx| {
            let remotes = remotes.await;
            let _ = this.update(cx, |this, cx| {
                let remotes = match remotes {
                    Ok(r) => r,
                    Err(why) => return crate::commands::status::set_error(cx, why),
                };
                let Some(remote) = rules::remote_of_branch(&snap.refs, &remotes, &branch) else {
                    return this.say(msg::remotes::NO_REMOTE_ADD.get(), cx);
                };
                if op == RepoOp::BranchFetch {
                    this.backend.submit(Action::Fetch(remote.clone()));
                    return this.say(msg::remotes::fetching_one(remote), cx);
                }
                let has_upstream = snap.refs.iter().any(|r| {
                    matches!(&r.kind, gitpoulpi_core::domain::RefKind::LocalBranch { name } if *name == branch)
                        && r.upstream.is_some()
                });
                this.backend.submit(Action::Push {
                    remote: remote.clone(),
                    opts: gitpoulpi_core::domain::PushOptions {
                        branch: Some(branch.clone()),
                        set_upstream: !has_upstream,
                        ..Default::default()
                    },
                });
                this.say(msg::remotes::pushing_to(&branch, &remote), cx);
            });
        })
        .detach();
    }
}

/// The chooser's caption of a remote command that asks which remote (the terminal UI's `on_remote`), `None`
/// for the other commands.
fn remote_question(op: RepoOp) -> Option<String> {
    use gitpoulpi_i18n::msg::remotes as m;
    Some(match op {
        RepoOp::RemoteSetDefault => m::DEFAULT_FOR_REPO.get().to_string(),
        RepoOp::RemoteCopyName => m::COPY_NAME_WHICH.get().to_string(),
        RepoOp::RemoteCopyLink => m::COPY_LINK_WHICH.get().to_string(),
        RepoOp::RemoteFetch => m::FETCH_WHICH.get().to_string(),
        RepoOp::RemoteGraph { hide: true } => m::HIDE_ALL_WHICH.get().to_string(),
        RepoOp::RemoteGraph { hide: false } => m::SHOW_ALL_WHICH.get().to_string(),
        _ => return None,
    })
}
