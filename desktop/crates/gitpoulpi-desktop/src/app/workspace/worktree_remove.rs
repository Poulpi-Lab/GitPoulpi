//! Removing a worktree (the terminal UI's `worktree_remove_dialog`): one dialog for the whole "get rid of this
//! worktree" question. A clean worktree gets a plain confirmation; a dirty one lists its changes and offers the
//! choices that keep the work (commit it on its branch, stash it, open the worktree to commit later) or throw it
//! away (a second, explicit question).
//!
//! "Also delete branch" follows the branch delete's own rule (`BranchDelete` with `check`: merged into HEAD or
//! the branch's upstream), asked of the daemon once before the dialog opens: ticked when the branch is merged,
//! off and disabled with the reason when it is not merged, checked out in another worktree, or the worktree is
//! detached. The removal and the branch delete are one daemon request (`delete_branch`, `unmerged: "refuse"`);
//! should the branch have moved since the check, the daemon refuses before anything is removed and the guided
//! question (`guided.rs`) offers the forced delete or the removal that keeps the branch, both sent through
//! [`Workspace::send_worktree_remove`]. The answer's `branch_kept` (a commit made by the removal left the branch
//! unmerged) is the link's message on the status line.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gitpoulpi_core::domain::{
    OperationKind, Worktree, WorktreeChange, WorktreeCommit, WorktreeRemoveOptions,
};
use gitpoulpi_i18n::msg::worktree_manage as m;
use gitpoulpi_link::Action;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Entity, WeakEntity, Window};

use super::Workspace;

use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec, FormView, Values};

/// How many changed files the dialog lists before "and N more".
const LISTED: usize = 12;

/// The branch delete's check (`BranchDelete` with `check: true`): how many commits deleting the branch would
/// lose, and what it is merged into.
#[derive(serde::Deserialize)]
struct BranchCheck {
    commits: u32,
    #[serde(default)]
    merged_into: Option<String>,
}

/// Whether "Also delete branch" can be ticked, and why not (the terminal UI's `BranchState`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum BranchState {
    /// The worktree is on a detached HEAD: there is no branch.
    Detached,
    /// Nothing would be lost: merged into this (HEAD's branch or the upstream).
    Merged(String),
    /// Commits would be lost.
    Unmerged,
    /// Another worktree has the branch checked out (git refuses the delete).
    Elsewhere(PathBuf),
    /// The check failed.
    Unknown(String),
}

/// What a dialog needs to know about the worktree being removed.
#[derive(Clone)]
struct Subject {
    wt: Worktree,
    changes: Vec<WorktreeChange>,
    branch: BranchState,
    /// "Also delete branch" is ticked (kept across "Remove anyway" and Back).
    ticked: bool,
}

impl Subject {
    fn merged(&self) -> bool {
        matches!(self.branch, BranchState::Merged(_))
    }

    /// The label of the "Also delete branch" box, with its state (the terminal UI's `branch_label`).
    fn branch_label(&self) -> String {
        let branch = self.wt.branch.as_deref().unwrap_or("");
        match &self.branch {
            BranchState::Detached => m::DELETE_BRANCH_DETACHED.get().to_string(),
            BranchState::Merged(into) => m::delete_branch(branch, into),
            BranchState::Unmerged => m::delete_branch_unmerged(branch),
            BranchState::Elsewhere(path) => m::delete_branch_elsewhere(branch, path.display()),
            BranchState::Unknown(why) => m::delete_branch_unknown(branch, why),
        }
    }

    /// The branch to delete with the worktree: only a merged one, with its box ticked.
    fn delete(&self, ticked: bool) -> Option<String> {
        (ticked && self.merged())
            .then(|| self.wt.branch.clone())
            .flatten()
    }
}

/// Adds the "Also delete branch" box to `fields`: its index.
fn push_branch_box(fields: &mut Vec<Field>, s: &Subject) -> usize {
    fields.push(Field::check(s.branch_label(), s.merged() && s.ticked));
    fields.len() - 1
}

/// The box is off and disabled unless the branch is merged.
fn disable_branch_box(form: &Entity<FormView>, ix: usize, s: &Subject, cx: &mut gpui_kit::App) {
    if !s.merged() {
        form.update(cx, |f, cx| f.set_check_disabled(ix, cx));
    }
}

/// Whether the open form's box `ix` is ticked.
fn ticked_now(ix: usize, cx: &gpui_kit::App) -> bool {
    form_dialog::current(cx).is_some_and(|f| f.read(cx).values(cx).check(ix))
}

/// The footer of the terminal UI's remove dialog: Tab next, Enter runs the default button.
fn remove_hints() -> Vec<(String, String)> {
    vec![
        ("Tab".to_string(), m::HINT_NEXT.get().to_string()),
        ("Enter".to_string(), m::HINT_DEFAULT.get().to_string()),
    ]
}

fn dir_name(w: &Worktree) -> String {
    w.path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| w.path.display().to_string())
}

impl Workspace {
    /// Removing a worktree: what its folder holds decides the question. The folder is deleted for good; only
    /// its branch survives (unless it is merged and the box is ticked).
    pub(super) fn start_worktree_remove(
        &mut self,
        w: Worktree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if w.is_main {
            return self.say(m::MAIN_CANNOT_BE_REMOVED.get(), cx);
        }
        self.say(m::LOADING.get(), cx);
        let changes = self.backend.worktree_changes(&w.path);
        // "Also delete branch": the branch delete's own rule, asked of the daemon (the check deletes
        // nothing). A branch another worktree has checked out cannot go, and is not asked about.
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let elsewhere = w.branch.as_deref().and_then(|b| {
            worktrees
                .iter()
                .find(|x| x.path != w.path && x.branch.as_deref() == Some(b))
                .map(|x| x.path.clone())
        });
        let (known, check) = match (w.branch.as_deref(), elsewhere) {
            (None, _) => (Some(BranchState::Detached), None),
            (Some(_), Some(path)) => (Some(BranchState::Elsewhere(path)), None),
            (Some(branch), None) => (
                None,
                Some(self.backend.call::<BranchCheck>(
                    OperationKind::BranchDelete,
                    serde_json::json!({ "name": branch, "check": true }),
                )),
            ),
        };
        cx.spawn_in(window, async move |this, cx| {
            let changes = changes.await;
            let branch = match (known, check) {
                (Some(state), _) => state,
                (None, Some(reply)) => match reply.await {
                    Ok(c) if c.commits == 0 => {
                        BranchState::Merged(c.merged_into.unwrap_or_else(|| "HEAD".to_string()))
                    }
                    Ok(_) => BranchState::Unmerged,
                    Err(why) => BranchState::Unknown(why.to_string()),
                },
                (None, None) => BranchState::Detached,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                crate::commands::status::clear(cx);
                match changes {
                    Ok(changes) => {
                        // Ticked by default only when nothing would be lost.
                        let ticked = matches!(branch, BranchState::Merged(_));
                        let s = Subject {
                            wt: w,
                            changes,
                            branch,
                            ticked,
                        };
                        this.ask_worktree_remove(s, window, cx)
                    }
                    Err(why) => crate::commands::status::set_error(cx, why),
                }
            });
        })
        .detach();
    }

    fn ask_worktree_remove(&mut self, s: Subject, window: &mut Window, cx: &mut Context<Self>) {
        if s.changes.is_empty() {
            self.remove_clean_form(s, window, cx)
        } else {
            self.remove_dirty_form(s, window, cx)
        }
    }

    /// Nothing uncommitted: one confirmation, with the branch's box.
    fn remove_clean_form(&mut self, s: Subject, window: &mut Window, cx: &mut Context<Self>) {
        // The answers go to this tab, whichever is on screen by then.
        let me = cx.weak_entity();
        let shown = s.wt.path.display().to_string();
        let intro = vec![match &s.wt.branch {
            Some(_) => m::clean_text(&shown),
            None => m::clean_text_detached(&shown),
        }];
        let mut fields = Vec::new();
        let box_ix = push_branch_box(&mut fields, &s);
        let spec = FormSpec {
            title: m::remove_title(dir_name(&s.wt)),
            intro,
            fields,
            submit: m::REMOVE.get().to_string(),
            cancel: m::CANCEL.get().to_string(),
        };
        let path = s.wt.path.clone();
        let submit_to = me.clone();
        let subject = s.clone();
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |v, _, cx| {
                let delete = subject.delete(v.check(box_ix));
                on_ws(submit_to, cx, move |ws, _, cx| {
                    ws.submit_worktree_remove(path, WorktreeRemoveOptions::default(), delete, cx)
                });
            },
        );
        disable_branch_box(&form, box_ix, &s, cx);
        form.update(cx, |f, cx| f.set_hints(remove_hints, cx));
        // A branch can be merged somewhere first, then the worktree goes.
        if s.wt.branch.is_some() {
            let subject = s.clone();
            let me = me.clone();
            form.update(cx, |f, cx| {
                f.add_button(
                    m::MERGE_THEN_REMOVE.get().to_string(),
                    Rc::new(move |window, cx| {
                        let delete = subject.delete(ticked_now(box_ix, cx));
                        let wt = subject.wt.clone();
                        window.close_dialog(cx);
                        on_ws(me.clone(), cx, move |ws, window, cx| {
                            ws.worktree_merge_form(wt, true, delete, window, cx)
                        });
                    }),
                    cx,
                );
            });
        }
    }

    /// Uncommitted changes: the list, then the choices that keep the work or throw it away.
    fn remove_dirty_form(&mut self, s: Subject, window: &mut Window, cx: &mut Context<Self>) {
        // The answers go to this tab, whichever is on screen by then.
        let me = cx.weak_entity();
        let shown = s.wt.path.display().to_string();
        let detached = s.wt.branch.is_none();
        let mut intro = vec![m::dirty_count(s.changes.len() as u64, &shown)];
        intro.extend(
            s.changes
                .iter()
                .take(LISTED)
                .map(|c| format!("  {} {}", if c.untracked { "+" } else { "~" }, c.path)),
        );
        if s.changes.len() > LISTED {
            intro.push(format!("  ... {}", s.changes.len() - LISTED));
        }
        let mut fields = vec![Field::text(m::COMMIT_FIELD.get(), m::COMMIT_HINT, "")];
        let branch_ix = detached.then(|| {
            fields.push(Field::text(m::BRANCH_FIELD.get(), m::BRANCH_HINT, ""));
            fields.len() - 1
        });
        let stash_ix = fields.len();
        fields.push(Field::text(
            m::STASH_FIELD.get(),
            "",
            &m::stash_default(dir_name(&s.wt)),
        ));
        let delete_ix = push_branch_box(&mut fields, &s);
        let spec = FormSpec {
            title: m::remove_title(dir_name(&s.wt)),
            intro,
            fields,
            submit: m::COMMIT_REMOVE.get().to_string(),
            cancel: m::CANCEL.get().to_string(),
        };
        // Commit and remove needs a message, and a branch name when HEAD is detached.
        let commit_of = move |v: &Values| -> Result<WorktreeCommit, String> {
            if v.text(0).is_empty() {
                return Err(m::NEED_MESSAGE.get().to_string());
            }
            let branch = match branch_ix {
                Some(ix) => {
                    let name = v.text(ix);
                    if name.is_empty() {
                        return Err(m::NEED_BRANCH.get().to_string());
                    }
                    if let Some(why) = gitpoulpi_app::ref_rules::branch_name_error(name) {
                        return Err(why);
                    }
                    Some(name.to_string())
                }
                None => None,
            };
            Ok(WorktreeCommit {
                message: v.text(0).to_string(),
                branch,
            })
        };
        let path = s.wt.path.clone();
        let form = form_dialog::open_sized(
            window,
            cx,
            spec,
            form_dialog::WIDE_FORM,
            move |v| commit_of(v).map(|_| ()),
            {
                let path = path.clone();
                let me = me.clone();
                move |v, _, cx| {
                    if let Ok(commit) = commit_of(&v) {
                        let opts = WorktreeRemoveOptions {
                            commit: Some(commit),
                            ..Default::default()
                        };
                        // The commit makes the branch newer than anything it was merged into: it never
                        // goes with the worktree.
                        on_ws(me.clone(), cx, move |ws, _, cx| {
                            ws.submit_worktree_remove(path, opts, None, cx)
                        });
                    }
                }
            },
        );
        disable_branch_box(&form, delete_ix, &s, cx);
        form.update(cx, |f, cx| {
            f.set_hints(remove_hints, cx);
            // The terminal UI's label column, as wide as the widest of its three labels.
            let widest = [m::COMMIT_FIELD, m::STASH_FIELD, m::BRANCH_FIELD]
                .iter()
                .map(|l| l.get().chars().count() + 2)
                .max()
                .unwrap_or(0);
            let texts = std::iter::once(0).chain(branch_ix).chain([stash_ix]);
            f.set_beside_only(texts.collect(), widest, cx);
            f.add_note(stash_ix, m::STASH_NOTE.get().to_string(), cx);
            // Stash and remove.
            f.add_button(
                m::STASH_REMOVE.get().to_string(),
                Rc::new({
                    let (path, subject, me) = (path.clone(), s.clone(), me.clone());
                    move |window, cx| {
                        let Some(v) = form_dialog::current(cx).map(|f| f.read(cx).values(cx))
                        else {
                            return;
                        };
                        let opts = WorktreeRemoveOptions {
                            stash: Some(v.text(stash_ix).to_string()).filter(|m| !m.is_empty()),
                            ..Default::default()
                        };
                        let delete = subject.delete(v.check(delete_ix));
                        window.close_dialog(cx);
                        let path = path.clone();
                        on_ws(me.clone(), cx, move |ws, _, cx| {
                            ws.submit_worktree_remove(path, opts, delete, cx)
                        });
                    }
                }),
                cx,
            );
            // Open to commit: the worktree opens in a tab, nothing is removed.
            f.add_button(
                m::OPEN_TO_COMMIT.get().to_string(),
                Rc::new({
                    let (path, me) = (path.clone(), me.clone());
                    move |window, cx| {
                        window.close_dialog(cx);
                        let path = path.clone();
                        on_ws(me.clone(), cx, move |ws, _, cx| ws.open_repo(&path, cx));
                    }
                }),
                cx,
            );
            // Remove anyway: a second, explicit question.
            f.add_button(
                m::REMOVE_ANYWAY.get().to_string(),
                Rc::new({
                    let (s, me) = (s.clone(), me.clone());
                    move |window, cx| {
                        let mut s = s.clone();
                        s.ticked = ticked_now(delete_ix, cx);
                        window.close_dialog(cx);
                        on_ws(me.clone(), cx, move |ws, window, cx| {
                            ws.confirm_force_remove(s, window, cx)
                        });
                    }
                }),
                cx,
            );
        });
    }

    /// "Remove anyway": the changes are discarded for good, so it asks again; Back returns to the choices.
    fn confirm_force_remove(&mut self, s: Subject, window: &mut Window, cx: &mut Context<Self>) {
        // The answers go to this tab, whichever is on screen by then.
        let me = cx.weak_entity();
        let shown = s.wt.path.display().to_string();
        let spec = Spec {
            title: m::remove_title(dir_name(&s.wt)),
            lines: vec![m::force_text(s.changes.len() as u64, &shown)],
            choices: vec![
                Choice::destructive(m::FORCE_YES.get()),
                Choice::new(m::BACK.get()),
            ],
            hint: String::new(),
            // A destructive answer is never the default: a stray Enter answers nothing.
            highlight_first: false,
            yes_no_keys: false,
        };
        let path = s.wt.path.clone();
        let delete = s.delete(s.ticked);
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    let (path, delete) = (path.clone(), delete.clone());
                    on_ws(me.clone(), cx, move |ws, _, cx| {
                        let opts = WorktreeRemoveOptions {
                            force: true,
                            ..Default::default()
                        };
                        ws.submit_worktree_remove(path, opts, delete, cx)
                    });
                } else {
                    // Back: the choices again.
                    let s = s.clone();
                    on_ws(me.clone(), cx, move |ws, window, cx| {
                        ws.remove_dirty_form(s, window, cx)
                    });
                }
            },
            || {},
        );
    }

    fn submit_worktree_remove(
        &mut self,
        path: std::path::PathBuf,
        opts: WorktreeRemoveOptions,
        delete_branch: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.send_worktree_remove(
            Action::WorktreeRemove {
                path,
                opts: Box::new(opts),
                delete_branch,
                force_branch: false,
            },
            cx,
        );
    }

    /// Sends a worktree removal (the dialog's, or a Retry's). The tabs showing that worktree stop reading
    /// it while the removal runs (their links are parked: on Windows a folder a refresh reads cannot be
    /// deleted); once it is over, a worktree that is gone takes all its tabs with it, this one included
    /// (the terminal UI's `close_stale_worktree_tabs`), one still there brings them back to life.
    pub(in crate::app) fn send_worktree_remove(&mut self, action: Action, cx: &mut Context<Self>) {
        let Action::WorktreeRemove { path, .. } = &action else {
            return self.backend.submit(action);
        };
        let path = path.clone();
        let main = self
            .refs
            .read(cx)
            .worktrees()
            .iter()
            .find(|w| w.is_main)
            .map(|w| w.path.clone());
        let me = cx.entity();
        let parked: Vec<Entity<Workspace>> = crate::app::tabs::shell_of(cx)
            .map(|shell| shell.read(cx).workspaces_on(&path))
            .unwrap_or_default()
            .into_iter()
            .filter(|ws| *ws != me)
            .collect();
        for ws in &parked {
            ws.read(cx).backend.park();
        }
        let said = m::removing(path.display());
        let ticket = self.backend.submitting(|link| link.submit_tracked(action));
        self.say(said, cx);
        let notifier = self.backend.notifier().clone();
        let mut seen = notifier.epoch();
        cx.spawn(async move |this, cx| loop {
            let over = gitpoulpi_link::take_for(ticket)
                .into_iter()
                .any(|o| !matches!(o, gitpoulpi_link::StepOutcome::NeedsUser(_)));
            if over {
                let _ = this.update(cx, |_, cx| after_worktree_remove(&path, main, parked, cx));
                return;
            }
            notifier.changed(&mut seen).await;
        })
        .detach();
    }

    /// The question of a worktree removal the link offers to retry (`gitpoulpi_link::worktree_retry`: its
    /// folder was in use, or left behind after git let the worktree go): the error, and Retry, which sends
    /// the offered removal, as the terminal UI's confirmation does.
    pub(in crate::app) fn ask_worktree_retry(
        &mut self,
        offer: gitpoulpi_link::worktree_retry::RetryOffer,
        cx: &mut Context<Self>,
    ) {
        let title = match &offer.action {
            Action::WorktreeRemove { path, .. } => m::remove_title(
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string()),
            ),
            _ => gitpoulpi_i18n::msg::git_error::ACTION_RETRY
                .get()
                .to_string(),
        };
        let spec = Spec {
            title,
            lines: vec![offer.prompt],
            choices: vec![
                Choice::new(gitpoulpi_i18n::msg::git_error::ACTION_RETRY.get()),
                Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        };
        let me = cx.weak_entity();
        let action = offer.action;
        // This runs inside the workspace's own update: the dialog opens once it is over.
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, move |_, window, cx| {
                dialogs::open(
                    window,
                    cx,
                    spec,
                    move |ix, cx| {
                        if ix == 0 {
                            let action = action.clone();
                            on_ws(me.clone(), cx, move |ws, _, cx| {
                                ws.send_worktree_remove(action, cx)
                            });
                        }
                    },
                    || {},
                );
            });
        });
    }
}

/// The end of a worktree removal this window sent. A worktree still there (its folder still a checkout)
/// brings the parked tabs back to life. A gone one (removed, or only an emptied folder left) closes every
/// tab on it, the one the removal was sent from included, and when one was on screen the repository's tab
/// (`main`, its main worktree) is shown, opened again if it was closed.
fn after_worktree_remove(
    path: &Path,
    main: Option<PathBuf>,
    parked: Vec<Entity<Workspace>>,
    cx: &mut gpui_kit::App,
) {
    if path.join(".git").exists() {
        for ws in parked {
            ws.update(cx, |ws, cx| ws.resume_after_park(cx));
        }
        return;
    }
    let Some(shell) = crate::app::tabs::shell_of(cx) else {
        return;
    };
    let window = shell.read(cx).window;
    let path = path.to_path_buf();
    cx.defer(move |cx| {
        let _ = window.update(cx, move |_, window, cx| {
            shell.update(cx, |s, cx| match &main {
                Some(main) => s.close_worktree_tabs(&path, main, window, cx),
                None => s.close_gone_worktrees(window, cx),
            });
        });
    });
}

/// Runs `f` on the workspace `ws` (the tab a dialog belongs to), after the current update, in its window.
fn on_ws(
    ws: WeakEntity<Workspace>,
    cx: &mut gpui_kit::App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let Some(ws) = ws.upgrade() else {
        return;
    };
    let win = ws.read(cx).window;
    cx.defer(move |cx| {
        let _ = win.update(cx, move |_, window, cx| {
            ws.update(cx, |ws, cx| f(ws, window, cx));
        });
    });
}
