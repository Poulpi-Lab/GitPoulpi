//! What an agent's view intents need of one tab: where the centre is, the Log's selection, a commit shown
//! by id (paging the Log until it has it), a ref shown by name, the file views. The policy and the
//! window-level applying are `crate::agent_view` and `app/tabs/agent.rs`.

use gitpoulpi_core::domain::{Oid, Ref, RefKind};
use gpui_kit::{Context, Window};

use super::{Center, Workspace};
use crate::ref_target::RefTarget;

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
            Center::Log => "log",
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
        self.snapshot(cx).head().map(|(_, at)| at)
    }
}
