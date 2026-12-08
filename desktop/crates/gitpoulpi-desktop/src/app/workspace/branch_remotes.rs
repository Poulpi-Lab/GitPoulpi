//! "Remotes of <branch>": what "Set upstream..." opens (the terminal UI's dialog). The upstream in a
//! searchable list that also takes a typed `remote/branch` (the same-named branches first, the current
//! upstream marked), over a table with one row per remote: its Push box, its "Pull too" box, the branch's
//! name there and where the local branch stands against it. Apply sends one `BranchSetRemotes`, so one
//! Undo takes all of it back; "Rename on remote..." asks the branch's name on the selected remote;
//! "Unset upstream" drops the upstream (only offered when there is one).
//!
//! The rules are the terminal UI's `branch_remotes_dialog`; the daemon's `RemoteGroupStatus` fills the rows
//! once it answers, the dialog is up meanwhile.

use crate::check::Checkbox;
use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_core::domain::{
    Ref, RefKind, Remote, RemoteGroupStatus, RemoteRelation, RemoteTargetState, TargetRef,
};
use gitpoulpi_i18n::msg::branch_remotes as m;
use gitpoulpi_i18n::msg::prompt_dialog as p;
use gitpoulpi_link::Action;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::form_dialog::{self, ComboOption, Field, FormSpec};
use crate::theme::Skin;
use crate::zoom::zpx;

/// The branch remotes dialog's width.
pub const REMOTES_DIALOG_WIDTH: f32 = 640.0;

/// One remote of the branch.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub remote: String,
    /// The branch's name on that remote.
    pub dest: String,
    pub push: bool,
    pub pull: bool,
    /// The repository no longer has this remote; only Remove applies to the row.
    pub gone: bool,
    pub relation: Option<RemoteRelation>,
    /// The address pushes go to, to tell two remotes that are one place.
    url: Option<String>,
}

enum Load {
    Loading,
    Ready,
    Failed(String),
}

/// The table's state, shared by the view and the form's rules.
pub struct Model {
    pub branch: String,
    load: Load,
    urls: Vec<(String, Option<String>)>,
    known: Vec<String>,
    pub rows: Vec<Row>,
    initial: (Vec<String>, Vec<String>),
    pub initial_upstream: Option<String>,
    primary: Option<TargetRef>,
    pub cursor: usize,
}

fn normalized(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    url.strip_suffix(".git").unwrap_or(url).to_lowercase()
}

impl Model {
    pub fn new(branch: &str, remotes: &[Remote], upstream: Option<&str>) -> Self {
        let mut model = Self {
            branch: branch.to_string(),
            load: Load::Loading,
            urls: remotes
                .iter()
                .map(|r| {
                    let url = r.push_url.as_deref().unwrap_or(&r.fetch_url);
                    (
                        r.name.clone(),
                        Some(normalized(url)).filter(|u| !u.is_empty()),
                    )
                })
                .collect(),
            known: remotes.iter().map(|r| r.name.clone()).collect(),
            rows: Vec::new(),
            initial: (Vec::new(), Vec::new()),
            initial_upstream: upstream.map(str::to_string),
            primary: None,
            cursor: 0,
        };
        model.set_primary(upstream);
        model
    }

    /// The remote (and its branch) a `remote/branch` upstream names; the longest remote name wins.
    fn parse_upstream(&self, upstream: &str) -> Option<TargetRef> {
        self.known
            .iter()
            .filter(|r| {
                upstream
                    .strip_prefix(r.as_str())
                    .is_some_and(|rest| rest.starts_with('/') && rest.len() > 1)
            })
            .max_by_key(|r| r.len())
            .map(|r| TargetRef {
                remote: r.clone(),
                branch: upstream[r.len() + 1..].to_string(),
            })
    }

    /// The upstream changed: that remote becomes the primary row.
    pub fn set_primary(&mut self, upstream: Option<&str>) {
        self.primary = upstream.and_then(|u| self.parse_upstream(u));
    }

    fn is_primary(&self, row: &Row) -> bool {
        self.primary
            .as_ref()
            .is_some_and(|p| p.remote == row.remote)
    }

    /// The row's branch name as shown: the upstream's for the primary row, its own otherwise.
    pub fn dest_shown<'a>(&'a self, row: &'a Row) -> &'a str {
        match &self.primary {
            Some(p) if p.remote == row.remote => &p.branch,
            _ => &row.dest,
        }
    }

    /// The daemon answered (or failed).
    pub fn loaded(&mut self, answer: Result<RemoteGroupStatus, String>) {
        match answer {
            Ok(status) => {
                self.build(&status);
                self.load = Load::Ready;
            }
            Err(why) => self.load = Load::Failed(why),
        }
    }

    fn build(&mut self, status: &RemoteGroupStatus) {
        let state_of = |remote: &str| -> Option<&RemoteTargetState> {
            status.targets.iter().find(|t| t.remote == remote)
        };
        let mut rows: Vec<Row> = Vec::new();
        for name in &self.known {
            let target = state_of(name);
            let in_push = status.remotes.push_to.iter().find(|t| t.remote == *name);
            let in_pull = status.remotes.pull_from.iter().find(|t| t.remote == *name);
            rows.push(Row {
                remote: name.clone(),
                dest: target
                    .map(|t| t.branch.clone())
                    .or_else(|| in_push.or(in_pull).map(|t| t.branch.clone()))
                    .unwrap_or_else(|| self.branch.clone()),
                push: in_push.is_some(),
                pull: in_pull.is_some(),
                gone: false,
                relation: target.map(|t| t.relation),
                url: self
                    .urls
                    .iter()
                    .find(|(r, _)| r == name)
                    .and_then(|(_, u)| u.clone()),
            });
        }
        for gone in &status.remotes.missing {
            let in_push = status.remotes.push_to.iter().find(|t| t.remote == *gone);
            let in_pull = status.remotes.pull_from.iter().find(|t| t.remote == *gone);
            rows.push(Row {
                remote: gone.clone(),
                dest: in_push
                    .or(in_pull)
                    .map_or_else(|| self.branch.clone(), |t| t.branch.clone()),
                push: in_push.is_some(),
                pull: in_pull.is_some(),
                gone: true,
                relation: None,
                url: None,
            });
        }
        if self.primary.is_none() {
            self.primary = status
                .remotes
                .primary
                .clone()
                .filter(|p| self.known.contains(&p.remote));
        }
        let mut push: Vec<String> = status
            .remotes
            .push_to
            .iter()
            .map(|t| t.to_value(&self.branch))
            .collect();
        let mut pull: Vec<String> = status
            .remotes
            .pull_from
            .iter()
            .map(|t| t.to_value(&self.branch))
            .collect();
        push.sort();
        pull.sort();
        self.initial = (push, pull);
        self.rows = rows;
        self.cursor = 0;
    }

    fn value_of(&self, row: &Row) -> String {
        TargetRef {
            remote: row.remote.clone(),
            branch: row.dest.clone(),
        }
        .to_value(&self.branch)
    }

    fn lists(&self) -> (Vec<String>, Vec<String>) {
        let mut push = Vec::new();
        let mut pull = Vec::new();
        for row in self.rows.iter().filter(|r| !r.gone && !self.is_primary(r)) {
            if row.push {
                push.push(self.value_of(row));
            }
            if row.pull {
                pull.push(self.value_of(row));
            }
        }
        (push, pull)
    }

    /// What Apply sends: `Ok(None)` when nothing changed, `Err` with the reason Apply is refused.
    pub fn request(&self, chosen_upstream: Option<String>) -> Result<Option<Action>, String> {
        match &self.load {
            Load::Loading => return Err(m::LOADING.get().to_string()),
            Load::Failed(why) => return Err(why.clone()),
            Load::Ready => {}
        }
        let (mut push, mut pull) = self.lists();
        push.sort();
        pull.sort();
        let upstream_changed =
            chosen_upstream.is_some() && chosen_upstream != self.initial_upstream;
        if !upstream_changed && (push.clone(), pull.clone()) == self.initial {
            return Ok(None);
        }
        let (push, pull) = self.lists();
        Ok(Some(Action::BranchSetRemotes {
            branch: self.branch.clone(),
            upstream: upstream_changed.then(|| chosen_upstream.unwrap_or_default()),
            push_to: push,
            pull_from: pull,
        }))
    }

    /// Two checked remotes that push to the same address, by name.
    pub fn same_url_warning(&self) -> Option<String> {
        let sends: Vec<&Row> = self
            .rows
            .iter()
            .filter(|r| !r.gone && (r.push || self.is_primary(r)))
            .collect();
        for (i, a) in sends.iter().enumerate() {
            let Some(url) = &a.url else { continue };
            if let Some(b) = sends[i + 1..].iter().find(|b| b.url.as_ref() == Some(url)) {
                return Some(m::same_url(&a.remote, &b.remote));
            }
        }
        None
    }

    pub fn select(&mut self, row: usize) {
        self.cursor = row.min(self.rows.len().saturating_sub(1));
    }

    pub fn toggle_push(&mut self, row: usize) {
        let primary = self.rows.get(row).is_some_and(|r| self.is_primary(r));
        if let Some(r) = self.rows.get_mut(row).filter(|r| !r.gone) {
            if !primary {
                r.push = !r.push;
            }
        }
        self.select(row);
    }

    pub fn toggle_pull(&mut self, row: usize) {
        let primary = self.rows.get(row).is_some_and(|r| self.is_primary(r));
        if let Some(r) = self.rows.get_mut(row).filter(|r| !r.gone) {
            if !primary {
                r.pull = !r.pull;
            }
        }
        self.select(row);
    }

    /// Forgets a gone row (it is not written back).
    pub fn remove(&mut self, row: usize) {
        if self.rows.get(row).is_some_and(|r| r.gone) {
            self.rows.remove(row);
            self.select(row);
        }
    }

    /// Why the selected row cannot be renamed (a real remote that is not the upstream's can).
    pub fn rename_error(&self) -> Option<String> {
        match self.rows.get(self.cursor) {
            None => Some(m::RENAME_NO_ROW.get().to_string()),
            Some(r) if r.gone => Some(m::RENAME_NO_ROW.get().to_string()),
            Some(r) if self.is_primary(r) => Some(m::RENAME_UPSTREAM_ROW.get().to_string()),
            Some(_) => None,
        }
    }

    /// The nested prompt answered: `dest` is the branch's new name on `row`'s remote. A name differing
    /// from the branch's own turns Push on (that is what makes it useful).
    pub fn set_dest(&mut self, row: usize, dest: &str) {
        if let Some(r) = self.rows.get_mut(row) {
            r.dest = dest.to_string();
            if dest != self.branch {
                r.push = true;
            }
        }
    }

    /// Why a typed upstream cannot be used: it must be `known-remote/branch`.
    pub fn upstream_problem(&self, upstream: &str) -> Option<String> {
        let known = self.known.iter().any(|r| {
            upstream
                .strip_prefix(r.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|branch| !branch.is_empty())
        });
        (!known).then(|| p::unknown_remote(upstream.split('/').next().unwrap_or(upstream)))
    }
}

/// What the colour of a state cell says, as the terminal UI's `state_cell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateTone {
    Muted,
    Success,
    Warning,
    Danger,
}

/// The state cell of a row: its text and its tone (in sync green, ahead or behind amber, diverged or
/// unrelated red, the terminal UI's colours).
pub fn state_cell(row: &Row) -> (String, StateTone) {
    let relation = match row.relation {
        Some(r) if !row.gone => r,
        _ => return (m::STATE_NONE.get().to_string(), StateTone::Muted),
    };
    match relation {
        RemoteRelation::UpToDate => (m::STATE_IN_SYNC.get().to_string(), StateTone::Success),
        RemoteRelation::LocalAhead(n) => (format!("\u{2191}{n}"), StateTone::Warning),
        RemoteRelation::RemoteAhead(n) => (format!("\u{2193}{n}"), StateTone::Warning),
        RemoteRelation::Diverged { ahead, behind } => (
            format!("\u{2191}{ahead} \u{2193}{behind}"),
            StateTone::Danger,
        ),
        RemoteRelation::Absent => (m::STATE_NEW.get().to_string(), StateTone::Muted),
        RemoteRelation::Unrelated => (m::STATE_UNRELATED.get().to_string(), StateTone::Danger),
    }
}

/// The table, drawn from the shared model. It has the keyboard on Tab: Up and Down move, Space ticks
/// Push, `p` ticks Pull too, `r` renames on the remote, Delete forgets a gone row.
pub struct RemotesTable {
    model: Rc<RefCell<Model>>,
    focus: FocusHandle,
    /// The "Rename on remote..." button, and `r`: handled by the host.
    on_rename: crate::form_dialog::ExtraRun,
}

impl Focusable for RemotesTable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl RemotesTable {
    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let used = {
            let mut model = self.model.borrow_mut();
            let at = model.cursor;
            let last = model.rows.len().saturating_sub(1);
            match ks.key.as_str() {
                "up" => model.select(at.saturating_sub(1)),
                "down" => model.select((at + 1).min(last)),
                "space" => model.toggle_push(at),
                "p" => model.toggle_pull(at),
                "delete" => model.remove(at),
                "r" => {
                    drop(model);
                    (self.on_rename)(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                _ => return,
            }
            true
        };
        if used {
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for RemotesTable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let model = self.model.borrow();
        let focused = self.focus.contains_focused(window, cx);
        let head = |text: SharedString, w: Option<f32>| {
            div()
                .when_some(w, |d, w| d.w(zpx(w)).flex_none())
                .when(w.is_none(), |d| d.flex_1())
                .text_xs()
                .text_color(skin.muted)
                .child(text)
        };
        let mut table = v_flex()
            .id("remotes-table")
            .debug_selector(|| "remotes-table".into())
            .track_focus(&self.focus)
            .tab_stop(true)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .rounded(zpx(3.0))
            .border_1()
            .border_color(if focused { skin.accent } else { skin.border })
            .p_1()
            .gap_1();
        match &model.load {
            Load::Loading => {
                table = table.child(
                    div()
                        .id("remotes-loading")
                        .text_sm()
                        .text_color(skin.muted)
                        .child(m::LOADING.get().to_string()),
                );
            }
            Load::Failed(why) => {
                table = table.child(
                    div()
                        .id("remotes-failed")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(why.clone()),
                );
            }
            Load::Ready => {
                table = table.child(
                    h_flex()
                        .gap_2()
                        .child(head(m::COL_REMOTE.get().into(), Some(110.0)))
                        .child(head(m::COL_BRANCH.get().into(), Some(120.0)))
                        .child(head(m::COL_PUSH.get().into(), Some(70.0)))
                        .child(head(m::COL_PULL.get().into(), Some(90.0)))
                        .child(head(m::COL_STATE.get().into(), None)),
                );
                for (ix, row) in model.rows.iter().enumerate() {
                    let primary = model.is_primary(row);
                    let (state, tone) = state_cell(row);
                    let state_color = match tone {
                        StateTone::Muted => skin.muted,
                        StateTone::Success => skin.success,
                        StateTone::Warning => skin.warning,
                        StateTone::Danger => skin.danger,
                    };
                    let me_row = me.clone();
                    let (me_push, me_pull, me_remove) = (me.clone(), me.clone(), me.clone());
                    let selected = ix == model.cursor;
                    table = table.child(
                        h_flex()
                            .id(("remotes-row", ix))
                            .debug_selector(move || format!("remotes-row-{ix}"))
                            .gap_2()
                            .items_center()
                            .px_1()
                            .when(selected, |d| d.bg(skin.hover))
                            .on_click(move |_, _, cx| {
                                let _ = me_row.update(cx, |this, cx| {
                                    this.model.borrow_mut().select(ix);
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .w(zpx(110.0))
                                    .flex_none()
                                    .truncate()
                                    .text_sm()
                                    .child(row.remote.clone()),
                            )
                            .child(
                                div()
                                    .w(zpx(120.0))
                                    .flex_none()
                                    .truncate()
                                    .text_sm()
                                    .child(model.dest_shown(row).to_string()),
                            )
                            .when(!row.gone, |d| {
                                d.child(
                                    div()
                                        .w(zpx(70.0))
                                        .flex_none()
                                        .debug_selector(move || format!("remotes-push-{ix}"))
                                        .child(
                                            Checkbox::new(("remotes-push", ix))
                                                .checked(row.push || primary)
                                                .on_click(move |_, _, cx| {
                                                    let _ = me_push.update(cx, |this, cx| {
                                                        this.model.borrow_mut().toggle_push(ix);
                                                        cx.notify();
                                                    });
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(zpx(90.0))
                                        .flex_none()
                                        .debug_selector(move || format!("remotes-pull-{ix}"))
                                        .child(if primary {
                                            div()
                                                .text_xs()
                                                .text_color(skin.muted)
                                                .child(m::PULL_UPSTREAM.get().to_string())
                                                .into_any_element()
                                        } else {
                                            Checkbox::new(("remotes-pull", ix))
                                                .checked(row.pull)
                                                .on_click(move |_, _, cx| {
                                                    let _ = me_pull.update(cx, |this, cx| {
                                                        this.model.borrow_mut().toggle_pull(ix);
                                                        cx.notify();
                                                    });
                                                })
                                                .into_any_element()
                                        }),
                                )
                            })
                            .when(row.gone, |d| {
                                d.child(
                                    div()
                                        .w(zpx(160.0))
                                        .flex_none()
                                        .text_xs()
                                        .text_color(skin.warning)
                                        .child(m::GONE.get().to_string()),
                                )
                            })
                            .child(
                                div()
                                    .debug_selector(move || format!("remotes-state-{ix}"))
                                    .flex_1()
                                    .text_xs()
                                    .text_color(state_color)
                                    .when(!row.gone, |d| d.child(state.clone()))
                                    .when(row.gone, |d| {
                                        d.child(
                                            div()
                                                .id(("remotes-remove", ix))
                                                .debug_selector(move || {
                                                    format!("remotes-remove-{ix}")
                                                })
                                                .cursor_pointer()
                                                .hover(|d| d.bg(skin.hover))
                                                .text_color(skin.text)
                                                .child(m::REMOVE_BUTTON.get().to_string())
                                                .on_click(move |_, _, cx| {
                                                    let _ = me_remove.update(cx, |this, cx| {
                                                        this.model.borrow_mut().remove(ix);
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    }),
                            ),
                    );
                }
                if let Some(warning) = model.same_url_warning() {
                    table = table.child(
                        div()
                            .id("remotes-same-url")
                            .text_xs()
                            .text_color(skin.warning)
                            .child(warning),
                    );
                }
                table = table.child(
                    div()
                        .id("remotes-keys")
                        .text_xs()
                        .text_color(skin.muted)
                        .child(m::KEYS_HINT.get().to_string()),
                );
            }
        }
        table
    }
}

/// The upstream list's rows: every `remote/branch` but `HEAD`, the same-named branches first, the current
/// upstream marked (and listed even when it was never fetched).
pub fn upstream_options(branch: &str, current: Option<&str>, refs: &[Ref]) -> Vec<ComboOption> {
    let mut names: Vec<(String, String)> = refs
        .iter()
        .filter_map(|r| match &r.kind {
            RefKind::RemoteBranch { remote, name } if name != "HEAD" => {
                Some((name.clone(), format!("{remote}/{name}")))
            }
            _ => None,
        })
        .collect();
    names.sort_by(|a, b| ((a.0 != branch), &a.1).cmp(&((b.0 != branch), &b.1)));
    names.dedup();
    let mut options: Vec<ComboOption> = names
        .into_iter()
        .map(|(_, full)| {
            let marked = current == Some(full.as_str());
            ComboOption::new(full.clone(), full).marked(marked)
        })
        .collect();
    if let Some(cur) = current.filter(|c| !options.iter().any(|o| o.value == *c)) {
        options.insert(0, ComboOption::new(cur, cur).marked(true));
    }
    options
}

impl Workspace {
    /// Opens "Remotes of <branch>" for `branch`: the upstream list and the table of the remotes.
    pub(super) fn start_branch_remotes(
        &mut self,
        branch: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        let current = snap
            .find(&crate::ref_target::RefTarget::Local(branch.clone()))
            .and_then(|r| r.upstream.clone());
        let remotes = self.backend.remotes();
        let status = self.backend.call_typed::<RemoteGroupStatus>(
            gitpoulpi_core::domain::OperationKind::RemoteGroupStatus,
            serde_json::json!({ "branch": branch }),
        );
        let refs = snap.refs;
        cx.spawn_in(window, async move |this, cx| {
            let remotes = remotes.await.unwrap_or_default();
            let _ = this.update_in(cx, |this, window, cx| {
                this.branch_remotes_form(branch, current, refs, remotes, status, window, cx)
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn branch_remotes_form(
        &mut self,
        branch: String,
        current: Option<String>,
        refs: Vec<Ref>,
        remotes: Vec<Remote>,
        status: crate::daemon::activity::Typed<RemoteGroupStatus>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = Rc::new(RefCell::new(Model::new(
            &branch,
            &remotes,
            current.as_deref(),
        )));
        let options = upstream_options(&branch, current.as_deref(), &refs);
        let spec = FormSpec {
            title: m::title(&branch),
            intro: Vec::new(),
            fields: vec![Field::combo(
                m::UPSTREAM_LABEL.get(),
                p::UPSTREAM_PLACEHOLDER,
                options.clone(),
                current.as_deref().unwrap_or(""),
                true,
            )],
            submit: m::APPLY_BUTTON.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let check = {
            let model = model.clone();
            move |v: &form_dialog::Values| {
                let chosen = v.text(0);
                let mut model = model.borrow_mut();
                // A typed value is checked first; a listed one always is a remote branch.
                if !chosen.is_empty() && !options.iter().any(|o| o.value == chosen) {
                    if let Some(why) = model.upstream_problem(chosen) {
                        return Err(why);
                    }
                }
                model.set_primary(Some(chosen).filter(|c| !c.is_empty()));
                model.request(Some(chosen.to_string()).filter(|c| !c.is_empty()))?;
                Ok(())
            }
        };
        // Wide enough for the whole table (the State column was cut at the form's usual width) and the
        // four buttons on one row, as the terminal UI's dialog.
        let form = form_dialog::open_sized(window, cx, spec, REMOTES_DIALOG_WIDTH, check, {
            let model = model.clone();
            let branch = branch.clone();
            move |v, _, cx| {
                let chosen = Some(v.text(0).to_string()).filter(|c| !c.is_empty());
                let request = model.borrow().request(chosen);
                if let Ok(Some(action)) = request {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(action);
                        ws.say(m::applying(&branch), cx);
                    });
                }
            }
        });
        let on_rename: crate::form_dialog::ExtraRun = {
            let (model, form) = (model.clone(), form.downgrade());
            Rc::new(move |window, cx| {
                let why = model.borrow().rename_error();
                if let Some(why) = why {
                    if let Some(form) = form.upgrade() {
                        form.update(cx, |f, cx| f.set_error(Some(why), cx));
                    }
                    return;
                }
                let (row, remote, dest) = {
                    let model = model.borrow();
                    let r = &model.rows[model.cursor];
                    (model.cursor, r.remote.clone(), r.dest.clone())
                };
                ask_dest(model.clone(), row, remote, dest, window, cx);
            })
        };
        let table = cx.new(|cx| RemotesTable {
            model: model.clone(),
            focus: cx.focus_handle(),
            on_rename: on_rename.clone(),
        });
        let refresh = table.clone();
        let answer = model.clone();
        cx.spawn(async move |_, cx| {
            let got = status.await.map_err(|e| e.to_string());
            answer.borrow_mut().loaded(got);
            refresh.update(cx, |_, cx| cx.notify());
        })
        .detach();
        form.update(cx, |f, cx| {
            f.set_body(table.into(), cx);
            f.add_button(
                m::RENAME_BUTTON.get().to_string(),
                Rc::new({
                    let on_rename = on_rename.clone();
                    move |window, cx| on_rename(window, cx)
                }),
                cx,
            );
            if current.is_some() {
                let branch = branch.clone();
                f.add_button(
                    m::UNSET_BUTTON.get().to_string(),
                    Rc::new(move |window, cx| {
                        use gpui_kit::component::WindowExt as _;
                        window.close_dialog(cx);
                        let branch = branch.clone();
                        with_workspace(cx, move |ws, _, cx| {
                            ws.backend.set_upstream(branch.clone(), None);
                            ws.say(
                                gitpoulpi_i18n::msg::remotes::unsetting_upstream(&branch),
                                cx,
                            );
                        });
                    }),
                    cx,
                );
            }
        });
    }
}

/// The small form over the dialog: the branch's name on `remote`.
fn ask_dest(
    model: Rc<RefCell<Model>>,
    row: usize,
    remote: String,
    dest: String,
    window: &mut Window,
    cx: &mut App,
) {
    let spec = FormSpec {
        title: m::rename_title(&remote),
        intro: Vec::new(),
        fields: vec![Field::text(
            m::RENAME_PLACEHOLDER.get(),
            m::RENAME_PLACEHOLDER,
            &dest,
        )],
        submit: m::RENAME_SET.get().to_string(),
        cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
    };
    form_dialog::open(
        window,
        cx,
        spec,
        |v| {
            let name = v.text(0);
            if name.is_empty() || name.contains(char::is_whitespace) {
                Err(m::RENAME_EMPTY.get().to_string())
            } else {
                Ok(())
            }
        },
        move |v, _, _| model.borrow_mut().set_dest(row, v.text(0)),
    );
}

#[allow(dead_code)]
fn _entity_is_used(_: Entity<RemotesTable>) {}
