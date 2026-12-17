//! The look-view intents of an AI agent (the terminal UI's `event_loop/window/agent_look.rs` and
//! `agent_show.rs` are the reference): a diff at a line, a file, blame or history at a position, a tint on
//! what is open, the Log's find bar, the working changes by file, a pull request or an issue, and a merge
//! conflict. `agent.rs` decides when and applies the plain view moves; this places the views that open
//! asynchronously.
//!
//! A [`Look`] is ticked from `agent_tick`, one step at a time, with a deadline per step and the user's first
//! key ending it (`Refused("user took over")`):
//!
//! - a diff of a commit: select the commit in the Log, ask for the diff by path, wait until the pane's rows
//!   are the real diff in the layout asked for, find the row that shows the line (widening to the whole file
//!   once when the line is outside every hunk), put the cursor and the scroll there, tint it;
//! - a diff of the working changes: select the file in the Status pane, then the same;
//! - a file or blame: wait for the answer, put the cursor on the line, tint the range;
//! - a conflict: wait for the merge view on the file.
//!
//! View-only: nothing stages, edits or checks out; the layout it picks is this pane's, never the saved
//! preference.

use std::path::PathBuf;
use std::time::Instant;

use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::ui::{
    sanitize_with_limit, DiffAt, DiffLayout, DiffSide, LineRange, UiIntent, UiOrigin,
};
use gpui_kit::{Context, Window};

use super::agent::{en, not_found, refused, refused_unsupported, Applied, REVEAL_FOR};
use super::Shell;
use crate::app::workspace::agent::{AgentFail, DiffWant, DiffWish};
use crate::app::workspace::Workspace;
use crate::panels::diff::Band;
use crate::panels::file_views::agent::Placed;

/// An agent's look on its way to the screen.
pub struct Look {
    pub(super) id: Option<u64>,
    pub(super) origin: UiOrigin,
    pub(super) what: String,
    pub(super) pushed: bool,
    pub(super) goal: UiIntent,
    pub(super) started: Instant,
    /// The current step's deadline.
    pub(super) until: Instant,
    /// The view is open and its layout set.
    opened: bool,
    /// The diff was switched to the whole-file layout to reach a line.
    widened: bool,
    /// The commit the diff is shown from is selected in the Log.
    selected: bool,
    /// A `Partial` note to answer with once the rest works out.
    note: Option<String>,
}

impl Look {
    fn new(goal: UiIntent) -> Box<Self> {
        let now = Instant::now();
        Box::new(Self {
            id: None,
            origin: gitpoulpi_link::ui_viewer::local_origin(),
            what: String::new(),
            pushed: false,
            goal,
            started: now,
            until: now + REVEAL_FOR,
            opened: false,
            widened: false,
            selected: false,
            note: None,
        })
    }

    pub(super) fn deadline(&self) -> Instant {
        self.until
    }
}

fn side_index(side: DiffSide) -> usize {
    match side {
        DiffSide::Old => 0,
        DiffSide::New => 1,
    }
}

fn fail(f: AgentFail) -> Applied {
    match f {
        AgentFail::NotFound(what) => not_found(what),
        AgentFail::Refused(why) => refused(why),
    }
}

impl Shell {
    // ---- a diff ------------------------------------------------------------------------------------------

    /// `ui show diff`: the window is on the intent's repository.
    pub(super) fn agent_start_diff(
        &mut self,
        intent: &UiIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let UiIntent::ShowDiff { target, path, .. } = intent else {
            return refused_unsupported();
        };
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        ws.update(cx, |w, cx| {
            w.agent_clear_diff_wish();
            w.agent_show_log(window, cx);
        });
        let mut look = Look::new(intent.clone());
        match target {
            DiffAt::Commit(_) => {}
            DiffAt::Unstaged | DiffAt::Staged => {
                let staged = *target == DiffAt::Staged;
                if !ws.update(cx, |w, cx| w.agent_select_wip(cx)) {
                    return not_found(en(|| msg::agent_reason::NO_WIP.get().to_string()));
                }
                if !ws.update(cx, |w, cx| w.agent_select_wip_file(path, staged, cx)) {
                    return not_found(en(|| {
                        msg::agent_reason::path_not_among(
                            path,
                            if staged {
                                msg::agent_reason::KIND_STAGED
                            } else {
                                msg::agent_reason::KIND_UNSTAGED
                            },
                        )
                    }));
                }
                look.selected = true;
                let want = if staged {
                    DiffWant::Staged
                } else {
                    DiffWant::Unstaged
                };
                ws.update(cx, |w, cx| {
                    w.agent_open_diff(want, PathBuf::from(path), window, cx)
                });
            }
        }
        self.agent_step_look(look, &ws, window, cx)
    }

    /// One look at where the chain stands. `Waiting` is not used: a look waits as `Looking`.
    fn agent_step_look(
        &mut self,
        mut look: Box<Look>,
        ws: &gpui_kit::Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let goal = look.goal.clone();
        let step = match &goal {
            UiIntent::ShowDiff { .. } => self.step_diff(&mut look, &goal, ws, window, cx),
            UiIntent::ShowFile { .. } => self.step_file(&mut look, &goal, ws, cx),
            UiIntent::Highlight { range, scroll } => {
                self.step_highlight_wait(&mut look, *range, *scroll, ws, cx)
            }
            UiIntent::ShowConflict { conflict, .. } => {
                self.step_conflict(&mut look, *conflict, ws, cx)
            }
            _ => Some(refused_unsupported()),
        };
        match step {
            None => Applied::Looking(look),
            Some(Applied::Done) => match look.note.take() {
                Some(note) => Applied::Partial(note),
                None => Applied::Done,
            },
            Some(other) => other,
        }
    }

    /// `None`: still waiting for the next thing to land.
    fn step_diff(
        &mut self,
        look: &mut Look,
        goal: &UiIntent,
        ws: &gpui_kit::Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Applied> {
        let UiIntent::ShowDiff {
            target,
            path,
            line,
            side,
            layout,
            whole_file,
            highlight,
            ..
        } = goal
        else {
            return None;
        };
        let sidx = side_index(*side);
        if !look.opened {
            if !look.selected {
                // The commit is the Log's selection before its diff opens.
                if let DiffAt::Commit(oid) = target {
                    use crate::app::workspace::CommitStep;
                    match ws.update(cx, |w, cx| w.agent_commit_step(*oid, cx)) {
                        CommitStep::Selected => look.selected = true,
                        CommitStep::Waiting => return None,
                        CommitStep::Missing => {
                            return Some(not_found(en(|| {
                                msg::agent_reason::LOG_COMMIT_TIMEOUT.get().to_string()
                            })));
                        }
                    }
                    look.until = Instant::now() + REVEAL_FOR;
                    ws.update(cx, |w, cx| {
                        w.agent_open_diff(DiffWant::Commit(*oid), PathBuf::from(path), window, cx)
                    });
                    return None;
                }
            }
            match ws.read(cx).agent_diff_wish().cloned() {
                None | Some(DiffWish::Pending) => return None,
                Some(DiffWish::Failed(f)) => return Some(fail(f)),
                Some(DiffWish::Opened) => {}
            }
            if ws.read(cx).agent_central() != "diff" {
                // A picture's diff is the before and after pictures: there are no lines to place.
                return Some(Applied::Partial(en(|| {
                    msg::agent_reason::NO_TEXT_VIEW_LINES.get().to_string()
                })));
            }
            let diff = ws.read(cx).diff.clone();
            let band = highlight
                .map(|r| (r.start_line, r.end_line))
                .or(line.map(|l| (l, l)))
                .map(|(from, to)| Band {
                    side: sidx,
                    from,
                    to: to.max(from),
                });
            diff.update(cx, |d, cx| {
                // This pane's layout, never the saved preference.
                match layout {
                    Some(DiffLayout::Split) => d.agent_set_split(true, cx),
                    Some(DiffLayout::Inline) => d.agent_set_split(false, cx),
                    None => {}
                }
                if let Some(whole) = whole_file {
                    d.agent_set_hunks_only(!whole, cx);
                }
                d.agent_set_band(band, cx);
            });
            look.opened = true;
            look.until = Instant::now() + REVEAL_FOR;
            return None;
        }
        if ws.read(cx).agent_central() != "diff" {
            return Some(refused(en(|| {
                msg::agent_reason::DIFF_CLOSED.get().to_string()
            })));
        }
        let diff = ws.read(cx).diff.clone();
        if !diff.read(cx).agent_ready() {
            return None;
        }
        let wanted = line.or(highlight.map(|h| h.start_line))?;
        let hunks_only = diff.read(cx).hunks_only();
        match diff.read(cx).agent_row_of(sidx, wanted) {
            Some(row) => {
                diff.update(cx, |d, cx| d.agent_place_row(row, cx));
                Some(Applied::Done)
            }
            None if hunks_only && whole_file.is_none() => {
                // Outside every hunk: the whole file has it.
                diff.update(cx, |d, cx| d.agent_set_hunks_only(false, cx));
                look.widened = true;
                look.until = Instant::now() + REVEAL_FOR;
                None
            }
            None if hunks_only => Some(Applied::Partial(en(|| {
                msg::agent_reason::line_not_in_hunk(wanted)
            }))),
            None => Some(Applied::Partial(en(|| {
                msg::agent_reason::line_not_in_side(
                    wanted,
                    if sidx == 0 {
                        msg::agent_reason::SIDE_OLD
                    } else {
                        msg::agent_reason::SIDE_NEW
                    },
                )
            }))),
        }
    }

    // ---- a highlight -------------------------------------------------------------------------------------

    /// `ui highlight`: tints a range of what is open.
    pub(super) fn agent_highlight(
        &mut self,
        range: LineRange,
        scroll: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let Some(ws) = self.active_workspace() else {
            return refused(en(|| {
                msg::agent_reason::NO_TEXT_VIEW_OPEN.get().to_string()
            }));
        };
        let (from, to) = (range.start_line, range.end_line.max(range.start_line));
        match ws.read(cx).agent_central() {
            "diff" => {
                let diff = ws.read(cx).diff.clone();
                let side = diff.read(cx).agent_band().map_or(1, |b| b.side);
                diff.update(cx, |d, cx| {
                    d.agent_set_band(Some(Band { side, from, to }), cx)
                });
                if !scroll {
                    return Applied::Done;
                }
                let look = Look::new(UiIntent::Highlight { range, scroll });
                self.agent_step_look(look, &ws, window, cx)
            }
            "file" => {
                let Some(insight) = ws.read(cx).agent_insight() else {
                    return refused(en(|| {
                        msg::agent_reason::NO_TEXT_VIEW_OPEN.get().to_string()
                    }));
                };
                if insight.update(cx, |i, cx| i.agent_highlight(from, to, scroll, cx)) {
                    Applied::Done
                } else {
                    refused(en(|| {
                        msg::agent_reason::NO_TEXT_VIEW_LINES.get().to_string()
                    }))
                }
            }
            _ => refused(en(|| {
                msg::agent_reason::NO_TEXT_VIEW_OPEN.get().to_string()
            })),
        }
    }

    /// A highlight on a diff that scrolls: the row of its first line, widening once when it is outside every
    /// hunk.
    fn step_highlight_wait(
        &mut self,
        look: &mut Look,
        range: LineRange,
        _scroll: bool,
        ws: &gpui_kit::Entity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Option<Applied> {
        let diff = ws.read(cx).diff.clone();
        if ws.read(cx).agent_central() != "diff" {
            return Some(Applied::Partial(en(|| {
                msg::agent_reason::DIFF_CLOSED.get().to_string()
            })));
        }
        if !diff.read(cx).agent_ready() {
            return None;
        }
        let side = diff.read(cx).agent_band().map_or(1, |b| b.side);
        let from = range.start_line;
        match diff.read(cx).agent_row_of(side, from) {
            Some(row) => {
                diff.update(cx, |d, cx| d.agent_place_row(row, cx));
                Some(Applied::Done)
            }
            None if diff.read(cx).hunks_only() && !look.widened => {
                diff.update(cx, |d, cx| d.agent_set_hunks_only(false, cx));
                look.widened = true;
                look.until = Instant::now() + REVEAL_FOR;
                None
            }
            None => Some(Applied::Partial(en(|| {
                msg::agent_reason::line_not_in_side(
                    from,
                    if side == 0 {
                        msg::agent_reason::SIDE_OLD
                    } else {
                        msg::agent_reason::SIDE_NEW
                    },
                )
            }))),
        }
    }

    // ---- a file ------------------------------------------------------------------------------------------

    /// A file view opened with a position: wait for the lines, then place the cursor and the tint.
    pub(super) fn agent_start_file_look(
        &mut self,
        intent: &UiIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        let look = Look::new(intent.clone());
        self.agent_step_look(look, &ws, window, cx)
    }

    fn step_file(
        &mut self,
        look: &mut Look,
        goal: &UiIntent,
        ws: &gpui_kit::Entity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Option<Applied> {
        let UiIntent::ShowFile {
            line,
            column,
            highlight,
            ..
        } = goal
        else {
            return None;
        };
        let Some(insight) = ws.read(cx).agent_insight() else {
            return Some(match ws.read(cx).agent_central() {
                // A picture has no lines to place.
                "image" => Applied::Partial(en(|| {
                    msg::agent_reason::NO_TEXT_VIEW_LINES.get().to_string()
                })),
                _ => refused(en(|| msg::agent_reason::FILE_VIEW_CLOSED.get().to_string())),
            });
        };
        if let Some(text) = insight.read(cx).agent_notice() {
            return Some(not_found(text.to_string()));
        }
        let band = highlight.map(|r| (r.start_line, r.end_line));
        match insight.update(cx, |i, cx| i.agent_place(*line, band, cx)) {
            Placed::Waiting => None,
            Placed::NoLines => Some(Applied::Partial(en(|| {
                msg::agent_reason::NO_TEXT_VIEW_LINES.get().to_string()
            }))),
            Placed::At { clamped, len } => {
                if clamped {
                    let asked = line.or(highlight.map(|h| h.start_line)).unwrap_or(0);
                    look.note = Some(en(|| msg::agent_reason::line_past_end(len as u64, asked)));
                } else if column.is_some() {
                    // The lines do not scroll sideways here: a column cannot be placed.
                    look.note = Some(en(|| {
                        format!("column: {}", msg::agent_reason::NOT_SUPPORTED.get())
                    }));
                }
                Some(Applied::Done)
            }
        }
    }

    // ---- a conflict --------------------------------------------------------------------------------------

    pub(super) fn agent_start_conflict(
        &mut self,
        intent: &UiIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let UiIntent::ShowConflict { path, conflict, .. } = intent else {
            return refused_unsupported();
        };
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        let shown = ws.update(cx, |w, cx| {
            w.agent_show_conflict(path, *conflict, window, cx)
        });
        if let Err(f) = shown {
            return fail(f);
        }
        let look = Look::new(intent.clone());
        self.agent_step_look(look, &ws, window, cx)
    }

    fn step_conflict(
        &mut self,
        look: &mut Look,
        conflict: Option<u32>,
        ws: &gpui_kit::Entity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Option<Applied> {
        let done = ws.read(cx).agent_conflict_state()?;
        if !done {
            look.note = Some(format!(
                "conflict {}: not in this file", // i18n-english
                conflict.unwrap_or(0)
            ));
        }
        Some(Applied::Done)
    }

    // ---- the find bar, the working changes, a pull request or issue ----------------------------------

    /// `ui show search`: the Log's find bar opened with the query in it (never submitted), the first hit
    /// selected.
    pub(super) fn agent_search(
        &mut self,
        repo: &gitpoulpi_core::domain::RepoId,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        if !self.agent_tab(repo, window, cx) {
            return not_found(msg::tabs::not_in_repo(&repo.0));
        }
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        let text = sanitize_with_limit(query, 100);
        ws.update(cx, |w, cx| {
            w.agent_show_log(window, cx);
            w.log.update(cx, |l, cx| l.agent_search(&text, window, cx));
        });
        Applied::Done
    }

    /// `ui show pr` / `ui show issue`.
    pub(super) fn agent_hosting(
        &mut self,
        intent: &UiIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let UiIntent::ShowHosting {
            repo, item, view, ..
        } = intent
        else {
            return refused_unsupported();
        };
        if !self.agent_tab(repo, window, cx) {
            return not_found(msg::tabs::not_in_repo(&repo.0));
        }
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        match ws.update(cx, |w, cx| w.agent_show_hosting(*item, *view, window, cx)) {
            Ok(()) => Applied::Done,
            Err(f) => fail(f),
        }
    }

    /// `ui show wip`: the working-changes row, a file selected in its half, the composer focused.
    pub(super) fn agent_wip(
        &mut self,
        intent: &UiIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let UiIntent::ShowWip {
            repo,
            path,
            staged,
            composer,
        } = intent
        else {
            return refused_unsupported();
        };
        if !self.agent_tab(repo, window, cx) {
            return not_found(msg::tabs::not_in_repo(&repo.0));
        }
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        if !ws.update(cx, |w, cx| w.agent_select_wip(cx)) {
            return not_found(en(|| msg::agent_reason::NO_WIP.get().to_string()));
        }
        if let Some(path) = path {
            if !ws.update(cx, |w, cx| w.agent_select_wip_file(path, *staged, cx)) {
                return not_found(en(|| {
                    msg::agent_reason::path_not_among(
                        path,
                        if *staged {
                            msg::agent_reason::KIND_STAGED
                        } else {
                            msg::agent_reason::KIND_UNSTAGED
                        },
                    )
                }));
            }
        }
        if *composer {
            // The keyboard goes to the summary field; nothing is typed in it.
            ws.update(cx, |w, cx| w.agent_focus_composer(window, cx));
        }
        Applied::Done
    }

    // ---- the tick ----------------------------------------------------------------------------------------

    /// Ticks a look still on its way.
    pub(super) fn agent_look_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(look) = self.agent_look.take() else {
            return;
        };
        let (id, origin, what, pushed) =
            (look.id, look.origin.clone(), look.what.clone(), look.pushed);
        let result = if self.agent.input_since(look.started)
            && !gitpoulpi_link::ui_viewer::is_local(&look.origin)
        {
            // The user always wins.
            refused(en(|| msg::agent_reason::USER_TOOK_OVER.get().to_string()))
        } else if Instant::now() >= look.until {
            let why = en(|| msg::agent_reason::VIEW_TIMEOUT.get().to_string());
            if look.opened {
                Applied::Partial(why)
            } else {
                refused(why)
            }
        } else if let Some(ws) = self.active_workspace() {
            self.agent_step_look(look, &ws, window, cx)
        } else {
            return;
        };
        self.conclude_agent_intent(id, &origin, &what, pushed, result, window, cx);
    }

    /// Answers a look an intent superseded.
    pub(super) fn agent_supersede_look(&mut self) -> Option<u64> {
        self.agent_look.take().and_then(|l| l.id)
    }

    /// `ui state`'s views of the centre: the open diff, the open file, the merge view.
    pub(super) fn agent_view_state(
        &self,
        cx: &mut Context<Self>,
    ) -> (
        Option<serde_json::Value>,
        Option<serde_json::Value>,
        Option<serde_json::Value>,
    ) {
        let Some(ws) = self.active_workspace() else {
            return (None, None, None);
        };
        let ws = ws.read(cx);
        (
            ws.agent_diff_state(cx),
            ws.agent_file_state(cx),
            ws.agent_merge_state(cx),
        )
    }
}
