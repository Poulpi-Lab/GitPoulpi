//! Patches and links: Create patch (a commit, a range to HEAD, the working changes, one file), Apply
//! patch, Copy link to a branch or a commit on its remote, Delete file (asks first) and Merge worktree
//! branch into another.
//!
//! One submitted action each, so one undo entry (a patch file written is not a repository change; an
//! applied patch is journaled by the daemon). The link text is the terminal UI's rule shared with it
//! (`gitpoulpi_link::remote_links`).

use std::path::{Path, PathBuf};

use gitpoulpi_app::patch_names::first_free_patch_name;
use gitpoulpi_core::domain::{Oid, PatchSource, RefKind};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::remote_links::{pick_remote, remote_link_url_for, LinkTarget};
use gitpoulpi_link::Action;
use gpui_kit::{ClipboardItem, Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::daemon::commit_ops::short;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};
use crate::ref_target::RefTarget;

impl Workspace {
    /// The Create patch form: the folder and the file name (a free name is chosen when it is taken).
    pub(in crate::app) fn start_patch(
        &mut self,
        source: PatchSource,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.backend.repo_root();
        let spec = FormSpec {
            title: msg::folder_picker::TITLE_PATCH.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::text(msg::worktree::FOLDER.get(), "", &folder.to_string_lossy()),
                Field::text(msg::desktop::PATCH_NAME.get(), "", &name),
            ],
            submit: msg::folder_picker::CONFIRM_PATCH.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let check = |v: &form_dialog::Values| {
            if !Path::new(v.text(0).trim()).is_dir() {
                return Err(msg::desktop::PATCH_NO_FOLDER.get().to_string());
            }
            let name = v.text(1).trim();
            if name.is_empty() || name.contains(['/', '\\']) {
                return Err(msg::desktop::PATCH_BAD_NAME.get().to_string());
            }
            Ok(())
        };
        form_dialog::open(window, cx, spec, check, move |v, _, cx| {
            let dest = first_free_patch_name(Path::new(v.text(0).trim()), v.text(1).trim());
            with_workspace(cx, move |ws, _, cx| {
                let shown = dest.display().to_string();
                ws.backend.submit(Action::PatchCreate { source, dest });
                ws.say(msg::repo_dialogs::writing_patch(shown), cx);
            });
        });
    }

    /// The name of a patch of `commit`: its short id and the slug of its subject.
    fn patch_name_of(&self, commit: Oid, cx: &gpui_kit::App) -> String {
        let subject = self
            .log
            .read(cx)
            .selected_message()
            .and_then(|m| m.lines().next().map(str::to_string))
            .unwrap_or_default();
        let slug = gitpoulpi_app::patch_names::slugify(&subject);
        if slug.is_empty() {
            short(commit)
        } else {
            format!("{}-{slug}", short(commit))
        }
    }

    pub(in crate::app) fn patch_at_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.log.read(cx).selected_commit() {
            Some(commit) => {
                let name = self.patch_name_of(commit, cx);
                self.start_patch(PatchSource::Commits(vec![commit]), name, window, cx)
            }
            None => self.say(msg::input::SELECT_LOG_COMMIT_NOT_WIP.get(), cx),
        }
    }

    pub(in crate::app) fn patch_to_head(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base) = self.log.read(cx).selected_commit() else {
            return self.say(msg::input::SELECT_LOG_COMMIT_NOT_WIP.get(), cx);
        };
        match gitpoulpi_app::ref_rules::head_oid(&self.snapshot(cx).refs) {
            Some(tip) => {
                let name = format!("{}..{}", short(base), short(tip));
                self.start_patch(PatchSource::Range { base, tip }, name, window, cx)
            }
            None => self.say(msg::menu_log::NO_HEAD.get(), cx),
        }
    }

    pub(in crate::app) fn patch_from_wip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = match self.snapshot(cx).head() {
            Some((branch, _)) => format!("wip-{branch}"),
            None => "wip".to_string(),
        };
        self.start_patch(PatchSource::WorkingTree { paths: vec![] }, name, window, cx)
    }

    /// The file menu's Create patch: the working changes of one file.
    pub(in crate::app) fn patch_of_file(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = Path::new(&path)
            .file_name()
            .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().into_owned());
        self.start_patch(
            PatchSource::WorkingTree { paths: vec![path] },
            name,
            window,
            cx,
        )
    }

    /// Apply patch: asks for the file.
    pub(in crate::app) fn start_apply_patch(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = FormSpec {
            title: msg::folder_picker::TITLE_APPLY.get().to_string(),
            intro: Vec::new(),
            fields: vec![Field::text(msg::desktop::PATCH_FILE.get(), "", "")],
            submit: msg::folder_picker::CONFIRM_APPLY.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let check = |v: &form_dialog::Values| {
            if Path::new(v.text(0).trim()).is_file() {
                Ok(())
            } else {
                Err(msg::desktop::PATCH_NO_FILE.get().to_string())
            }
        };
        form_dialog::open(window, cx, spec, check, move |v, _, cx| {
            let path = PathBuf::from(v.text(0).trim());
            with_workspace(cx, move |ws, _, cx| {
                let shown = path.display().to_string();
                ws.backend.submit(Action::PatchApply { path });
                ws.say(msg::repo_dialogs::applying(shown), cx);
            });
        });
    }

    // -- links -----------------------------------------------------------------------------------------

    /// Copies the link to the selected Refs branch on the remote it lives on.
    pub(in crate::app) fn copy_branch_link(
        &mut self,
        target: Option<RefTarget>,
        cx: &mut Context<Self>,
    ) {
        let Some(selected) = target.or_else(|| self.refs.read(cx).selected_target()) else {
            return self.say(msg::input::SELECT_REF_REFS.get(), cx);
        };
        let Some(kind) = selected
            .kind()
            .filter(|k| *k != gitpoulpi_app::refs_tree::RefRowKind::Tag)
        else {
            return self.say(msg::input::SELECT_BRANCH_REFS.get(), cx);
        };
        let name = selected.name();
        let refs = self.snapshot(cx).refs;
        match gitpoulpi_app::ref_rules::delete_targets(&refs, kind, &name).remote {
            Some((remote, branch)) => self.copy_link(LinkTarget::Branch(branch), Some(remote), cx),
            None => self.say(msg::menu_ref::no_remote_link(&name), cx),
        }
    }

    /// Copies the link to the selected commit on the remote.
    pub(in crate::app) fn copy_commit_link(&mut self, cx: &mut Context<Self>) {
        match self.log.read(cx).selected_commit() {
            Some(commit) => self.copy_link(LinkTarget::Commit(commit), None, cx),
            None => self.say(msg::input::SELECT_LOG_COMMIT_NOT_WIP.get(), cx),
        }
    }

    fn copy_link(&mut self, target: LinkTarget, remote: Option<String>, cx: &mut Context<Self>) {
        let remotes = self.backend.remotes();
        cx.spawn(async move |this, cx| {
            let remotes = remotes.await;
            let _ = this.update(cx, |this, cx| {
                let remotes = remotes.unwrap_or_default();
                let Some(chosen) = pick_remote(&remotes, remote.as_deref()) else {
                    return this.say(msg::remotes::NO_REMOTE.get(), cx);
                };
                let integrations = gitpoulpi_link::pr_seed::load_integrations();
                let matched = gitpoulpi_link::pr_seed::matching_integration(chosen, &integrations);
                match remote_link_url_for(&target, chosen, matched) {
                    Ok(url) => {
                        let what = match target {
                            LinkTarget::Branch(_) => msg::remotes::LINK_BRANCH.get(),
                            LinkTarget::Commit(_) => msg::remotes::LINK_COMMIT.get(),
                        };
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                        this.say(msg::input::copied(what, url), cx);
                    }
                    Err(why) => this.say(why, cx),
                }
            });
        })
        .detach();
    }

    // -- delete a file ---------------------------------------------------------------------------------

    /// The file menu's Delete file: asks first.
    pub(in crate::app) fn ask_delete_file(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title: msg::status_list::delete_prompt(&path),
            lines: Vec::new(),
            choices: vec![
                Choice::destructive(msg::status_pane::FA_DELETE_FILE.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(Action::DeleteFile(PathBuf::from(&path)));
                        ws.say(msg::status_pane::FA_DELETE_FILE.get(), cx);
                    });
                }
            },
            || {},
        );
    }

    /// "Delete files...": several files, asked once.
    pub(in crate::app) fn ask_delete_files(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title: msg::pane_menu::delete_many_prompt(paths.len() as u64),
            lines: Vec::new(),
            choices: vec![
                Choice::destructive(msg::pane_menu::DELETE_FILES.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(Action::DeleteFiles(paths));
                        ws.say(msg::pane_menu::DELETE_FILES.get(), cx);
                    });
                }
            },
            || {},
        );
    }

    // -- merge a worktree's branch into another --------------------------------------------------------

    /// "Merge worktree branch into...": the other worktrees are listed, then Merge, or Merge and remove.
    pub(in crate::app) fn start_worktree_merge(
        &mut self,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::worktree_manage as m;
        let Some(selected) = target.or_else(|| self.refs.read(cx).selected_target()) else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        let crate::ref_target::RefTarget::Worktree(path) = selected else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let Some(wt) = worktrees
            .iter()
            .find(|w| crate::ref_target::same_folder_text(&w.path.to_string_lossy(), &path))
            .cloned()
        else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        self.worktree_merge_form(wt, false, None, window, cx)
    }

    /// The terminal UI's merge stage of its worktree dialog, as one form: the local branches the worktree's
    /// branch may go into (the main worktree's, else `main` / `master`, first), a note saying where the merge
    /// runs, Merge and, when the worktree is being removed (`remove`), Merge and remove. `delete` is the
    /// branch the remove also deletes (ticked "also delete the merged branch").
    pub(in crate::app) fn worktree_merge_form(
        &mut self,
        wt: gitpoulpi_core::domain::Worktree,
        remove: bool,
        delete: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::worktree_manage as m;
        let Some(branch) = wt.branch.clone() else {
            return self.say(m::DETACHED_NO_MERGE.get(), cx);
        };
        let refs = self.snapshot(cx).refs;
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let Some(from) = refs
            .iter()
            .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if *name == branch))
            .cloned()
        else {
            return self.say(m::merge_gone(&branch), cx);
        };
        let targets: Vec<String> = refs
            .iter()
            .filter_map(|r| match &r.kind {
                RefKind::LocalBranch { name } if *name != branch => Some(name.clone()),
                _ => None,
            })
            .collect();
        if targets.is_empty() {
            return self.say(m::MERGE_NONE.get(), cx);
        }
        let main = worktrees
            .iter()
            .find(|w| w.is_main)
            .and_then(|w| w.branch.clone());
        let first = [main, Some("main".to_string()), Some("master".to_string())]
            .into_iter()
            .flatten()
            .filter(|b| *b != branch)
            .find(|b| targets.contains(b))
            .unwrap_or_else(|| targets[0].clone());
        let options = targets
            .iter()
            .map(|t| form_dialog::ComboOption::new(t.clone(), t.clone()))
            .collect();
        let spec = FormSpec {
            title: m::merge_title(&branch),
            intro: vec![m::merge_pick(&branch)],
            fields: vec![Field::combo("", "", options, &first, false)],
            submit: m::MERGE_RUN.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let worktrees = std::rc::Rc::new(worktrees);
        // Where the chosen branch is checked out: the merge runs there.
        let checked_out = {
            let worktrees = worktrees.clone();
            move |target: &str| {
                worktrees
                    .iter()
                    .find(|w| w.branch.as_deref() == Some(target))
                    .cloned()
            }
        };
        let note_for = {
            let checked_out = checked_out.clone();
            move |target: &str| match checked_out(target) {
                Some(w) => m::merge_checked_out(target, w.path.display()),
                None => m::merge_not_checked_out(target),
            }
        };
        let run = {
            let (wt, from, checked_out) = (wt.clone(), from.clone(), checked_out.clone());
            let branch = branch.clone();
            move |target: String, then_remove: bool, cx: &mut gpui_kit::App| {
                let Some(into) = checked_out(&target) else {
                    return;
                };
                let (wt, from, branch) = (wt.clone(), from.clone(), branch.clone());
                let delete = delete.clone();
                with_workspace(cx, move |ws, _, cx| {
                    let then_remove = then_remove.then(|| (wt.path.clone(), delete));
                    ws.backend.submit(Action::WorktreeMerge {
                        worktree: into.path.clone(),
                        from: Box::new(from),
                        then_remove,
                    });
                    ws.say(m::merging(&branch), cx);
                });
            }
        };
        let check = {
            let checked_out = checked_out.clone();
            move |v: &form_dialog::Values| {
                let target = v.text(0);
                if target.is_empty() {
                    return Err(m::MERGE_NONE.get().to_string());
                }
                match checked_out(target) {
                    Some(_) => Ok(()),
                    None => Err(m::merge_not_checked_out(target)),
                }
            }
        };
        let form = form_dialog::open(window, cx, spec, check.clone(), {
            let run = run.clone();
            move |v, _, cx| run(v.text(0).to_string(), false, cx)
        });
        form.update(cx, |f, cx| {
            let first = f.values(cx).text(0).to_string();
            f.set_note(0, Some(note_for(&first)), cx);
            f.set_on_edit(std::rc::Rc::new({
                let weak = cx.entity().downgrade();
                move |_, _, cx| {
                    let Some(form) = weak.upgrade() else { return };
                    form.update(cx, |f, cx| {
                        let now = f.values(cx).text(0).to_string();
                        f.set_note(0, Some(note_for(&now)), cx);
                    });
                }
            }));
            if remove {
                f.add_button(
                    m::MERGE_REMOVE_RUN.get().to_string(),
                    std::rc::Rc::new(move |window, cx| {
                        let Some(form) = form_dialog::current(cx) else {
                            return;
                        };
                        let v = form.read(cx).values(cx);
                        if let Err(why) = check(&v) {
                            form.update(cx, |f, cx| f.set_error(Some(why), cx));
                            return;
                        }
                        gpui_kit::component::WindowExt::close_dialog(window, cx);
                        run(v.text(0).to_string(), true, cx);
                    }),
                    cx,
                );
            }
        });
    }
}
