//! What an agent's view intents need of one tab: where the centre is, the Log's selection, a commit shown
//! by id (paging the Log until it has it), a ref shown by name, the file views. The policy and the
//! window-level applying are `crate::agent_view` and `app/tabs/agent.rs`.

use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_core::domain::{FileStatus, Oid, Ref, RefKind};
use gitpoulpi_i18n::msg;
use gpui_kit::{Context, Focusable as _, Window};

use super::{Center, Workspace};
use crate::panels::diff::DiffSource;
use crate::ref_target::{FileSide, RefTarget};

/// The diff an agent asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffWant {
    Commit(Oid),
    Unstaged,
    Staged,
}

/// Why a diff an agent asked for did not open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentFail {
    NotFound(String),
    Refused(String),
}

/// How the read and the opening of an agent's diff stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffWish {
    Pending,
    Opened,
    Failed(AgentFail),
}

/// One look at the Log for a commit an agent asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitStep {
    /// The commit is the Log's selection now.
    Selected,
    /// Not loaded yet: a page was asked for, look again.
    Waiting,
    /// The Log has everything and the commit is not in it.
    Missing,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Local,
    Remote,
    Tag,
}

/// The ref called `wanted`: a full name (`refs/heads/x`, `refs/remotes/origin/x`, `refs/tags/v1`) or a short
/// one, tried as a local branch, then a remote branch, then a tag.
pub fn find_ref(refs: &[Ref], wanted: &str) -> Option<(RefTarget, Oid)> {
    let (only, short) = if let Some(rest) = wanted.strip_prefix("refs/heads/") {
        (Some(Kind::Local), rest)
    } else if let Some(rest) = wanted.strip_prefix("refs/remotes/") {
        (Some(Kind::Remote), rest)
    } else if let Some(rest) = wanted.strip_prefix("refs/tags/") {
        (Some(Kind::Tag), rest)
    } else {
        (None, wanted)
    };
    for kind in [Kind::Local, Kind::Remote, Kind::Tag] {
        if only.is_some_and(|o| o != kind) {
            continue;
        }
        let hit = refs.iter().find_map(|r| match (&r.kind, kind) {
            (RefKind::LocalBranch { name }, Kind::Local) if name == short => {
                Some((RefTarget::Local(name.clone()), r.target))
            }
            (RefKind::RemoteBranch { remote, name }, Kind::Remote)
                if format!("{remote}/{name}") == short =>
            {
                Some((RefTarget::Remote(short.to_string()), r.target))
            }
            (RefKind::Tag { name }, Kind::Tag) if name == short => {
                Some((RefTarget::Tag(name.clone()), r.target))
            }
            _ => None,
        });
        if hit.is_some() {
            return hit;
        }
    }
    None
}

impl Workspace {
    /// What the centre shows, as `ui state` names it.
    pub fn agent_central(&self) -> &'static str {
        match self.center {
            // The composer's review paints over the Log's column, as the terminal UI's (its centre stays the Log).
            Center::Log | Center::Compose => "log",
            Center::Diff => "diff",
            Center::Item => "item",
            Center::Review => "review",
            Center::Board => "board",
            Center::Merge => "merge",
            Center::Editor => "editor",
            Center::Rewrite => "rewrite",
            Center::FileHistory => "file_history",
            Center::Insight => "file",
            Center::Image => "image",
        }
    }

    /// Brings the Log to the centre (a diff, a file view or a conversation over it closes).
    pub fn agent_show_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_open() {
            self.close_view(window, cx);
        }
        if self.center == Center::Diff {
            self.close_diff(window, cx);
        }
        if self.center != Center::Log {
            self.focus_log(window, cx);
        }
    }

    /// One look at the Log for `oid`: selects it, or asks for the next page.
    pub fn agent_commit_step(&mut self, oid: Oid, cx: &mut Context<Self>) -> CommitStep {
        if self.log.read(cx).row_of(oid).is_some() {
            self.log.update(cx, |l, cx| l.select_oid(oid, cx));
            return CommitStep::Selected;
        }
        // A tab just opened has no Log yet: wait for it.
        let log = self.log.read(cx);
        if log.row_count() == 0 || !log.is_exhausted() {
            self.log.update(cx, |l, cx| l.request_page(cx));
            return CommitStep::Waiting;
        }
        CommitStep::Missing
    }

    /// What `ui show commit` asks beyond the selection: the whole tree of the commit in the right pane
    /// (`files`) and where the keyboard goes (`focus`). `false` while the right pane has not reached the
    /// commit yet (the selection's event is still on its way): look again.
    pub fn agent_commit_extras(
        &mut self,
        oid: Oid,
        files: bool,
        focus: Option<gitpoulpi_ipc::ui::PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use gitpoulpi_ipc::ui::PaneId;
        if (files || focus == Some(PaneId::Status)) && !self.right.read(cx).shows_commit_at(oid) {
            return false;
        }
        if files && !self.right.read(cx).view_all_on() {
            self.right.update(cx, |r, cx| r.toggle_view_all(cx));
        }
        match focus {
            Some(PaneId::Refs) => {
                if !self.show_left {
                    self.toggle_left(cx);
                }
                self.refs.read(cx).focus_handle(cx).focus(window, cx);
            }
            Some(PaneId::Status) => {
                if !self.show_right {
                    self.toggle_right(cx);
                }
                self.right.read(cx).focus_handle(cx).focus(window, cx);
            }
            Some(PaneId::Log) | None => {}
        }
        true
    }

    /// Selects the working-changes row of the Log when a commit is selected, and shows the working
    /// changes in the right pane at once (the Log's selection event follows).
    pub fn show_working_changes(&mut self, cx: &mut Context<Self>) {
        if self.right.read(cx).shows_working_changes() || !self.agent_select_wip(cx) {
            return;
        }
        self.selected_commit = false;
        let status = self
            .summary
            .as_ref()
            .map(|s| s.status.clone())
            .unwrap_or_default();
        self.right.update(cx, |r, cx| {
            r.show(crate::panels::log::Selection::Wip, &status, cx)
        });
    }

    /// Selects the working-changes row of the Log.
    pub fn agent_select_wip(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.log.read(cx).has_wip_row() {
            return false;
        }
        self.log.update(cx, |l, cx| l.select(0, cx));
        true
    }

    /// The ref `name` and the commit it points at, with its row selected in the Refs sidebar.
    pub fn agent_select_ref(&mut self, name: &str, cx: &mut Context<Self>) -> Option<Oid> {
        let (target, oid) = find_ref(&self.snapshot_refs(cx), name)?;
        self.refs.update(cx, |r, cx| r.select_target(&target, cx));
        Some(oid)
    }

    /// The File View (or Blame) of `path` at `at`.
    pub fn agent_open_file(
        &mut self,
        target: super::file_views::FileTarget,
        mode: crate::panels::file_views::insight::Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_view(target, mode, window, cx);
    }

    /// The selected commit of the Log, for Back.
    pub fn agent_selected_commit(&self, cx: &gpui_kit::App) -> Option<Oid> {
        self.log.read(cx).selected_commit()
    }

    /// The HEAD commit (what a file view of the working tree is read at).
    pub fn agent_head(&self, cx: &gpui_kit::App) -> Option<Oid> {
        self.refs_snapshot(cx).head().map(|(_, at)| at)
    }
}

impl Workspace {
    /// Opens the diff of `path` (a commit's, or the working changes' unstaged or staged half) in the centre,
    /// once the daemon has read it. `agent_diff_wish` says how it went.
    pub fn agent_open_diff(
        &mut self,
        want: DiffWant,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.views.agent_diff = Some(DiffWish::Pending);
        let fut = match &want {
            DiffWant::Commit(oid) => self.backend.commit_diff(*oid),
            DiffWant::Unstaged => self.backend.working_diff(false),
            DiffWant::Staged => self.backend.working_diff(true),
        };
        cx.spawn_in(window, async move |this, cx| {
            let files = fut.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let wish = this.agent_diff_arrived(want, path, files, window, cx);
                this.views.agent_diff = Some(wish);
                cx.notify();
            });
        })
        .detach();
    }

    fn agent_diff_arrived(
        &mut self,
        want: DiffWant,
        path: PathBuf,
        files: Result<Vec<gitpoulpi_core::domain::FileDiff>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DiffWish {
        let mut files = match files {
            Ok(files) => files,
            Err(why) => return DiffWish::Failed(AgentFail::NotFound(why)),
        };
        let ix = match files.iter().position(|f| f.path == path) {
            Some(ix) => ix,
            None => match want {
                DiffWant::Commit(_) => {
                    return DiffWish::Failed(AgentFail::NotFound(en(|| {
                        msg::agent_reason::not_changed_in_commit(path.display())
                    })));
                }
                // An untracked file is not in the daemon's diff: it opens as a new file, as a click does.
                _ => {
                    files.push(gitpoulpi_core::domain::FileDiff {
                        renamed_from: None,
                        similarity: None,
                        path: path.clone(),
                        status: FileStatus::Added,
                        hunks: Vec::new(),
                    });
                    files.len() - 1
                }
            },
        };
        if !self.make_room_for_diff(window, cx) {
            return DiffWish::Failed(AgentFail::Refused(en(|| {
                msg::agent_reason::merge_editor_busy(path.display())
            })));
        }
        let files = Arc::new(files);
        match want {
            DiffWant::Commit(oid) => self.show_commit_file_diff(files, ix, oid, window, cx),
            DiffWant::Unstaged | DiffWant::Staged => {
                let source = if want == DiffWant::Staged {
                    DiffSource::Staged
                } else {
                    DiffSource::Unstaged
                };
                if !self.open_image_diff(&files, ix, source, window, cx) {
                    self.item = None;
                    self.review = None;
                    self.diff
                        .update(cx, |d, cx| d.show_at(files, ix, source, None, None, cx));
                    self.center = Center::Diff;
                    self.diff.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
        }
        DiffWish::Opened
    }

    pub fn agent_diff_wish(&self) -> Option<&DiffWish> {
        self.views.agent_diff.as_ref()
    }

    pub fn agent_clear_diff_wish(&mut self) {
        self.views.agent_diff = None;
    }

    /// The File View or Blame panel, while one is the centre.
    pub fn agent_insight(
        &self,
    ) -> Option<gpui_kit::Entity<crate::panels::file_views::insight::InsightPanel>> {
        self.views
            .insight
            .clone()
            .filter(|_| self.center == Center::Insight)
    }

    /// `ui state`'s `merge`, when the merge view is the centre.
    pub fn agent_merge_state(&self, cx: &gpui_kit::App) -> Option<serde_json::Value> {
        (self.center == Center::Merge)
            .then(|| self.views.merge.as_ref().map(|m| m.read(cx).agent_state()))
            .flatten()
    }

    /// `ui state`'s `diff`, when a file's diff is the centre.
    pub fn agent_diff_state(&self, cx: &gpui_kit::App) -> Option<serde_json::Value> {
        (self.center == Center::Diff).then(|| self.diff.read(cx).agent_state())
    }

    /// `ui state`'s `file`, when a file view or the File History is the centre.
    pub fn agent_file_state(&self, cx: &gpui_kit::App) -> Option<serde_json::Value> {
        match self.center {
            Center::Insight => self
                .views
                .insight
                .as_ref()
                .map(|i| i.read(cx).agent_state()),
            Center::FileHistory => self.views.history.as_ref().map(|h| {
                let m = h.read(cx).model();
                serde_json::json!({
                    "mode": "history",
                    "path": m.path.to_string_lossy().replace('\\', "/"),
                    "at": { "rev": m.start.to_hex() },
                    "selected_line": (!m.entries.is_empty()).then_some(m.cursor + 1),
                    "visible_lines": (!m.entries.is_empty()).then_some([m.offset + 1, m.entries.len()]),
                    "h_offset": 0,
                    "highlight": serde_json::Value::Null,
                })
            }),
            _ => None,
        }
    }

    /// The Status pane with `path` selected in the half `staged` names (the working changes, as `ui show
    /// wip` shows them). `false` when the file is not in that list.
    pub fn agent_select_wip_file(
        &mut self,
        path: &str,
        staged: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let side = if staged {
            FileSide::Staged
        } else {
            FileSide::Unstaged
        };
        if self.right.read(cx).status_of(path, side).is_none() {
            return false;
        }
        self.right.update(cx, |r, cx| r.select_file(path, side, cx));
        true
    }

    /// The keyboard goes to the commit summary field; nothing is typed in it.
    pub fn agent_focus_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.right.update(cx, |r, cx| r.focus_summary(window, cx));
    }
}

/// What an agent reads is English whatever the interface language is.
fn en<R>(f: impl FnOnce() -> R) -> R {
    gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, f)
}

impl Workspace {
    /// `ui show pr` / `ui show issue`: the item's row selected in the sidebar and, for the conversation
    /// view, the conversation opened (an item the app cannot read here keeps the row).
    pub fn agent_show_hosting(
        &mut self,
        item: gitpoulpi_ipc::ui::HostingItem,
        view: gitpoulpi_ipc::ui::HostingView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        use crate::hosting::carry::Reveal;
        use gitpoulpi_link::hosting_rows::HostingList;
        let (list, number, noun) = match item {
            gitpoulpi_ipc::ui::HostingItem::Pr(n) => {
                (HostingList::Pulls, n, msg::agent_reason::NOUN_PULL_REQUEST)
            }
            gitpoulpi_ipc::ui::HostingItem::Issue(n) => {
                (HostingList::Issues, n, msg::agent_reason::NOUN_ISSUE)
            }
        };
        let hosting = self.refs.read(cx).hosting().clone();
        match hosting.update(cx, |h, cx| h.agent_reveal(list, number, cx)) {
            Reveal::NotLinked => Err(AgentFail::Refused(en(|| {
                msg::agent_reason::HOSTING_NOT_LINKED.get().to_string()
            }))),
            Reveal::NotListed => Err(AgentFail::NotFound(en(|| {
                msg::agent_reason::not_in_sidebar_list(noun, number)
            }))),
            Reveal::Row(_) => {
                if view == gitpoulpi_ipc::ui::HostingView::Conversation {
                    let act = crate::hosting::HostingAct::Conversation {
                        number,
                        pr: list == HostingList::Pulls,
                    };
                    let effect = hosting.update(cx, |h, _| h.ui_mut().run(act));
                    match effect {
                        crate::hosting::Effect::Message(why) => {
                            return Err(AgentFail::Refused(why))
                        }
                        other => self.carry_effect(other, window, cx),
                    }
                }
                Ok(())
            }
        }
    }
}

impl Workspace {
    /// `ui show conflict`: opens the merge view on a conflicted `path` (view only: nothing is picked). The
    /// file is read by the daemon, so `agent_conflict_state` says when it is up.
    pub fn agent_show_conflict(
        &mut self,
        path: &str,
        conflict: Option<u32>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AgentFail> {
        let conflicted = self
            .right
            .read(cx)
            .conflicted_paths()
            .into_iter()
            .find(|p| p.to_string_lossy().replace('\\', "/") == path);
        let Some(file) = conflicted else {
            return Err(AgentFail::NotFound(en(|| {
                msg::agent_reason::not_conflicted(path)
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
        self.views.agent_conflict =
            Some((file.clone(), conflict.map(|n| n.saturating_sub(1) as usize)));
        self.views.agent_conflict_done = None;
        self.request_merge_file(file, cx);
        Ok(())
    }

    /// How an `agent_show_conflict` stands: `None` while the file is being read, then whether the named
    /// conflict existed.
    pub fn agent_conflict_state(&self) -> Option<bool> {
        self.views.agent_conflict_done
    }

    /// The merge view (or its read) is gone: the daemon could not open the file.
    pub fn agent_conflict_pending(&self) -> bool {
        self.views.agent_conflict.is_some()
    }
}
