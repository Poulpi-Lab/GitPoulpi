//! Patches and links: Create patch (a commit, a range to HEAD, the working changes, one file), Apply
//! patch, Copy link to a branch or a commit on its remote, Delete file (asks first) and Merge worktree
//! branch into another.
//!
//! One submitted action each, so one undo entry (a patch file written is not a repository change; an
//! applied patch is journaled by the daemon). The link text is the terminal UI's rule restated here
//! (`remote_link_url`); the request to share it is in the report.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{Oid, PatchSource, Ref, RefKind, Remote};
use gitpoulpi_hosting::{remote_web_base, well_known_kind};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{ClipboardItem, Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::daemon::commit_ops::short;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};

/// What a link points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A branch, by the name the remote spells it (`feature/x`).
    Branch(String),
    Commit(Oid),
}

/// The remote a link is about: the one named, else `origin`, else the first.
pub fn pick_remote<'a>(remotes: &'a [Remote], preferred: Option<&str>) -> Option<&'a Remote> {
    preferred
        .and_then(|p| remotes.iter().find(|r| r.name == p))
        .or_else(|| remotes.iter().find(|r| r.name == "origin"))
        .or_else(|| remotes.first())
}

/// The browser URL of `target` on `remote`, or why there is none: GitHub-family hosts use
/// `/tree/<branch>` and `/commit/<sha>`, GitLab ones `/-/tree/...`, Bitbucket `/branch/...`. A host that is
/// neither configured as an integration nor well known is refused rather than guessed at.
pub fn remote_link_url(
    target: &LinkTarget,
    remote: &Remote,
    integrations: &[gitpoulpi_hosting::Integration],
) -> Result<String, String> {
    let unknown = || msg::remotes::HOST_NOT_RECOGNIZED.get().to_string();
    let (web_base, project) = remote_web_base(&remote.fetch_url).ok_or_else(unknown)?;
    let matched = gitpoulpi_link::pr_seed::matching_integration(remote, integrations);
    let web_base = gitpoulpi_hosting::web_base_for(matched, web_base);
    let family = matched
        .map(|i| i.kind.family())
        .or_else(|| well_known_kind(&web_base).map(|k| k.family()));
    let spec = family
        .map(gitpoulpi_hosting::spec_for)
        .ok_or_else(unknown)?;
    match target {
        LinkTarget::Branch(name) => (spec.branch_url)(&web_base, &project, name),
        LinkTarget::Commit(oid) => (spec.commit_url)(&web_base, &project, &oid.to_hex()),
    }
    .ok_or_else(unknown)
}

/// The first `<dir>/<base>.patch`, `<dir>/<base>-2.patch`, ... that does not exist: a patch left there
/// earlier is never overwritten.
pub fn first_free_patch_name(dir: &Path, base: &str) -> PathBuf {
    let candidate = dir.join(format!("{base}.patch"));
    if !candidate.exists() {
        return candidate;
    }
    (2..)
        .map(|n| dir.join(format!("{base}-{n}.patch")))
        .find(|candidate| !candidate.exists())
        .expect("an unbounded counter always finds a free name")
}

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
                Field::text(crate::strings::PATCH_FOLDER, "", &folder.to_string_lossy()),
                Field::text(crate::strings::PATCH_NAME, "", &name),
            ],
            submit: msg::folder_picker::CONFIRM_PATCH.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let check = |v: &form_dialog::Values| {
            if !Path::new(v.text(0).trim()).is_dir() {
                return Err(crate::strings::PATCH_NO_FOLDER.to_string());
            }
            let name = v.text(1).trim();
            if name.is_empty() || name.contains(['/', '\\']) {
                return Err(crate::strings::PATCH_BAD_NAME.to_string());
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
        let slug = gitpoulpi_core::workflow::slugify(&subject, 40);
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
            fields: vec![Field::text(crate::strings::PATCH_FILE, "", "")],
            submit: msg::folder_picker::CONFIRM_APPLY.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let check = |v: &form_dialog::Values| {
            if Path::new(v.text(0).trim()).is_file() {
                Ok(())
            } else {
                Err(crate::strings::PATCH_NO_FILE.to_string())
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
    pub(in crate::app) fn copy_branch_link(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.refs.read(cx).selected_target() else {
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
                match remote_link_url(&target, chosen, &integrations) {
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

    // -- merge a worktree's branch into another --------------------------------------------------------

    /// "Merge worktree branch into...": the other worktrees are listed, then Merge, or Merge and remove.
    pub(in crate::app) fn start_worktree_merge(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::worktree_manage as m;
        let Some(selected) = self.refs.read(cx).selected_target() else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        let crate::ref_target::RefTarget::Worktree(path) = selected else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        let worktrees = self.refs.read(cx).worktrees().to_vec();
        let Some(wt) = worktrees
            .iter()
            .find(|w| w.path.to_string_lossy() == path.as_str())
            .cloned()
        else {
            return self.say(m::SELECT_A_WORKTREE.get(), cx);
        };
        let Some(branch) = wt.branch.clone() else {
            return self.say(m::DETACHED_NO_MERGE.get(), cx);
        };
        let from: Option<Ref> = self
            .snapshot(cx)
            .refs
            .into_iter()
            .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if *name == branch));
        let Some(from) = from else {
            return self.say(m::merge_gone(&branch), cx);
        };
        let targets: Vec<_> = worktrees
            .into_iter()
            .filter(|w| w.path != wt.path && w.branch.is_some())
            .collect();
        if targets.is_empty() {
            return self.say(m::MERGE_NONE.get(), cx);
        }
        let choices = targets
            .iter()
            .map(|w| {
                Choice::new(format!(
                    "{} ({})",
                    w.branch.clone().unwrap_or_default(),
                    w.path.display()
                ))
            })
            .collect();
        let spec = Spec {
            title: m::merge_pick(&branch),
            lines: Vec::new(),
            choices,
            hint: msg::diff_actions::CONFIRM_HINT.get().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                let into = targets[ix].clone();
                with_workspace(cx, move |ws, window, cx| {
                    ws.confirm_worktree_merge(wt, from, into, window, cx)
                });
            },
            || {},
        );
    }

    fn confirm_worktree_merge(
        &mut self,
        wt: gitpoulpi_core::domain::Worktree,
        from: Ref,
        into: gitpoulpi_core::domain::Worktree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::worktree_manage as m;
        let branch = wt.branch.clone().unwrap_or_default();
        let target = into.branch.clone().unwrap_or_default();
        let mut choices = vec![Choice::new(m::MERGE_RUN.get())];
        if !wt.is_main {
            choices.push(Choice::destructive(m::MERGE_REMOVE_RUN.get()));
        }
        choices.push(Choice::new(msg::dialog::CANCEL.get()));
        let removable = !wt.is_main;
        let spec = Spec {
            title: m::merge_title(&branch),
            lines: vec![m::merge_checked_out(&target, into.path.display())],
            choices,
            hint: msg::diff_actions::CONFIRM_HINT.get().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                let remove = removable && ix == 1;
                let cancel = ix == if removable { 2 } else { 1 };
                if cancel {
                    return;
                }
                with_workspace(cx, move |ws, _, cx| {
                    let then_remove = remove.then(|| (wt.path.clone(), Some(branch.clone())));
                    ws.backend.submit(Action::WorktreeMerge {
                        worktree: into.path.clone(),
                        from: Box::new(from),
                        then_remove,
                    });
                    ws.say(m::merging(&branch), cx);
                });
            },
            || {},
        );
    }
}
