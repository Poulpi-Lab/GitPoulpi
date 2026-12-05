//! The grouped push's two question steps, drawn in the form dialog: the selection step of "Push to selected
//! remotes..." (a tick per remote with the branch's name there, "Remember for this branch") and the plan step
//! (Remote / State / Action, "Also push the tags not sent yet", the "Then: ..." line, Fetch again, Skip
//! problems, Cancel, Run). The terminal UI's `push_group_ui` (`Step::Select`, `Step::Plan`); its rules are the
//! shared `gitpoulpi_app::group_plan`. The workspace (`app::workspace::git_sync`) asks the daemon and runs.

use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_app::group_plan::{self as gp, Decision, StateTone};
use gitpoulpi_core::domain::{
    GroupAction, GroupMode, Oid, PlannedTarget, RemoteGroupPlan, RemoteGroupRunRequest, TargetRef,
};
use gitpoulpi_i18n::msg::push_group as m;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, App, Context, Entity, FocusHandle, Focusable, Global, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, WeakEntity, Window,
};

use crate::check::Checkbox;
use crate::form_dialog::ExtraRun;
use crate::theme::Skin;
use crate::zoom::zpx;

gpui_kit::actions!(gp_push, [PushEnter, PushRun, PushEscape]);

/// Enter, Ctrl+Enter and Esc in the steps: bound in their own contexts, so they win over the dialog's
/// Confirm and Cancel (Enter is Next in the selection step, opens the action list in the plan; Esc closes an
/// open list first).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("enter", PushEnter, Some("GpPushSelect")),
        gpui_kit::KeyBinding::new("enter", PushEnter, Some("GpPushPlan")),
        gpui_kit::KeyBinding::new("ctrl-enter", PushRun, Some("GpPushPlan")),
        gpui_kit::KeyBinding::new("escape", PushEscape, Some("GpPushPlan")),
    ]);
}

/// The widest a remote name is drawn before it is cut (the terminal UI's `NAME_MAX`, in pixels).
const NAME_W: f32 = 130.0;

// ---------------------------------------------------------------------------------------------------------
// Step 1: which remotes
// ---------------------------------------------------------------------------------------------------------

/// A row of the selection step: the remote, the branch's name there, whether it is ticked and whether it is
/// the upstream (the terminal UI's `push_group_ui::model::SelRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelRow {
    pub remote: String,
    pub dest: String,
    pub checked: bool,
    pub primary: bool,
}

/// The selection step's list: Up and Down move, Space ticks, `m` ticks Remember, `1`-`9` jump, Enter is Next.
pub struct SelectTable {
    pub rows: Vec<SelRow>,
    pub remember: bool,
    pub cursor: usize,
    focus: FocusHandle,
    /// Enter: the form's Next (set once the form is open).
    pub on_enter: Option<ExtraRun>,
    /// A remote is ticked (Next may go on), kept for the form's check, which has no access to the table.
    pub ok: Rc<Cell<bool>>,
}

impl SelectTable {
    pub fn new(rows: Vec<SelRow>, cx: &mut Context<Self>) -> Self {
        Self {
            rows,
            remember: false,
            cursor: 0,
            focus: cx.focus_handle(),
            on_enter: None,
            ok: Rc::new(Cell::new(false)),
        }
    }

    /// The ticked remotes with their branch names, in the list's order.
    pub fn ticked(&self) -> Vec<TargetRef> {
        self.rows
            .iter()
            .filter(|r| r.checked)
            .map(|r| TargetRef {
                remote: r.remote.clone(),
                branch: r.dest.clone(),
            })
            .collect()
    }

    pub fn toggle(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.rows.get_mut(row) {
            r.checked = !r.checked;
            self.cursor = row;
        }
        cx.notify();
    }

    pub fn toggle_remember(&mut self, cx: &mut Context<Self>) {
        self.remember = !self.remember;
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = self.on_enter.clone() {
            run(window, cx);
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let n = self.rows.len();
        match ks.key.as_str() {
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "down" => self.cursor = (self.cursor + 1).min(n.saturating_sub(1)),
            "space" => {
                let at = self.cursor;
                self.toggle(at, cx);
            }
            "m" => self.toggle_remember(cx),
            k if k.len() == 1 && ('1'..='9').contains(&k.chars().next().unwrap_or(' ')) => {
                let i = k.as_bytes()[0] as usize - b'1' as usize;
                if i < n {
                    self.cursor = i;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Focusable for SelectTable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The band of a selected row: the terminal UI's accent bar at the left edge.
fn bar(on: bool, skin: &Skin) -> gpui_kit::Div {
    div()
        .flex_none()
        .w(zpx(3.0))
        .h_full()
        .when(on, |d| d.bg(skin.accent))
}

impl Render for SelectTable {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let mut list = v_flex().gap(zpx(2.0));
        for (ix, row) in self.rows.iter().enumerate() {
            let selected = ix == self.cursor;
            let (me_row, me_check) = (me.clone(), me.clone());
            list = list.child(
                h_flex()
                    .id(("push-select-row", ix))
                    .debug_selector(move || format!("push-select-row-{ix}"))
                    .h(zpx(24.0))
                    .gap_2()
                    .items_center()
                    .when(selected, |d| d.bg(skin.hover))
                    .on_click(move |_, _, cx| {
                        let _ = me_row.update(cx, |this, cx| {
                            this.cursor = ix;
                            cx.notify();
                        });
                    })
                    .child(bar(selected, &skin))
                    .child(
                        div()
                            .flex_none()
                            .w(zpx(NAME_W + 28.0))
                            .debug_selector(move || format!("push-select-check-{ix}"))
                            .child(
                                Checkbox::new(("push-select", ix))
                                    .label(row.remote.clone())
                                    .checked(row.checked)
                                    .on_click(move |_, _, cx| {
                                        let _ = me_check.update(cx, |this, cx| this.toggle(ix, cx));
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id(("push-select-dest", ix))
                            .debug_selector(move || format!("push-select-dest-{ix}"))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(skin.muted)
                            .child(row.dest.clone()),
                    ),
            );
        }
        let none = !self.rows.iter().any(|r| r.checked);
        self.ok.set(!none);
        let me_remember = me.clone();
        v_flex()
            .id("push-select")
            .debug_selector(|| "push-select".into())
            .key_context("GpPushSelect")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &PushEnter, window, cx| this.enter(window, cx)))
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .gap_3()
            .child(list)
            .child(
                div()
                    .debug_selector(|| "push-select-remember".into())
                    .child(
                        Checkbox::new("push-select-remember")
                            .label(m::REMEMBER.get().to_string())
                            .checked(self.remember)
                            .on_click(move |_, _, cx| {
                                let _ = me_remember.update(cx, |this, cx| this.toggle_remember(cx));
                            }),
                    ),
            )
            .when(none, |d| {
                d.child(
                    div()
                        .id("push-select-none")
                        .text_sm()
                        .text_color(skin.warning)
                        .child(m::SELECT_NONE.get().to_string()),
                )
            })
    }
}

// ---------------------------------------------------------------------------------------------------------
// Step 2: the plan
// ---------------------------------------------------------------------------------------------------------

/// A row of the plan: the target as the daemon planned it and the action chosen for it.
#[derive(Debug, Clone)]
pub struct PlanRow {
    pub t: PlannedTarget,
    pub chosen: GroupAction,
}

/// Where the plan is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    Loading,
    Failed(String),
    Ready,
}

/// The plan step's table and the lines under it. Up and Down move, Left and Right step the row's action,
/// Enter or Space opens its list, `s` skips the row, `t` ticks the tags, `f` asks again, Ctrl+Enter runs.
pub struct PlanTable {
    pub branch: String,
    pub mode: GroupMode,
    /// The explicit list the plan was asked for (Fetch again asks the same).
    pub targets: Option<Vec<TargetRef>>,
    pub prefer_rebase: bool,
    /// `git.pull_mode` is fast-forward only.
    pub ff_only: bool,
    pub load: Load,
    pub local: Option<Oid>,
    pub rows: Vec<PlanRow>,
    pub tags: bool,
    pub cursor: usize,
    /// The row whose action list is open, and the highlighted action in it.
    pub list: Option<(usize, usize)>,
    focus: FocusHandle,
    /// Ctrl+Enter: the form's Run; `f`: Fetch again (set once the form is open).
    pub on_run: Option<ExtraRun>,
    pub on_again: Option<ExtraRun>,
    /// The plan is in (Run may go on), kept for the form's check.
    pub ok: Rc<Cell<bool>>,
}

/// The open plan step, for the tests and the commands that act on it.
struct OpenPlan(WeakEntity<PlanTable>);
impl Global for OpenPlan {}

/// The plan step on screen, if any.
pub fn current(cx: &App) -> Option<Entity<PlanTable>> {
    cx.try_global::<OpenPlan>().and_then(|o| o.0.upgrade())
}

/// Makes `table` the open plan step.
pub fn set_current(table: &Entity<PlanTable>, cx: &mut App) {
    cx.set_global(OpenPlan(table.downgrade()));
}

impl PlanTable {
    pub fn new(
        branch: String,
        mode: GroupMode,
        targets: Option<Vec<TargetRef>>,
        prefer_rebase: bool,
        ff_only: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            branch,
            mode,
            targets,
            prefer_rebase,
            ff_only,
            load: Load::Loading,
            local: None,
            rows: Vec::new(),
            tags: false,
            cursor: 0,
            list: None,
            focus: cx.focus_handle(),
            on_run: None,
            on_again: None,
            ok: Rc::new(Cell::new(false)),
        }
    }

    /// The daemon's answer came.
    pub fn fill(&mut self, plan: Result<RemoteGroupPlan, String>) {
        match plan {
            Ok(plan) => {
                self.local = Some(plan.local);
                self.rows = plan
                    .targets
                    .into_iter()
                    .map(|t| PlanRow {
                        chosen: t.suggested,
                        t,
                    })
                    .collect();
                self.cursor = 0;
                self.list = None;
                self.set_load(if self.rows.is_empty() {
                    Load::Failed(m::LOADING.get().to_string())
                } else {
                    Load::Ready
                });
            }
            Err(why) => self.set_load(Load::Failed(why)),
        }
    }

    /// Asked again: the rows go until the answer comes.
    pub fn reload(&mut self) {
        self.set_load(Load::Loading);
        self.rows.clear();
        self.list = None;
    }

    pub fn ready(&self) -> bool {
        self.load == Load::Ready
    }

    fn set_load(&mut self, load: Load) {
        self.ok.set(load == Load::Ready);
        self.load = load;
    }

    fn decisions(&self) -> Vec<Decision<'_>> {
        self.rows
            .iter()
            .map(|r| Decision {
                target: &r.t,
                chosen: r.chosen,
            })
            .collect()
    }

    /// Every row's default needs no decision (the Push button runs such a plan without asking).
    pub fn unattended(&self) -> bool {
        self.ready() && gp::unattended(self.mode, self.ff_only, &self.decisions())
    }

    pub fn choose(&mut self, row: usize, action: GroupAction) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.t.allowed.contains(&action) {
                r.chosen = action;
            }
        }
    }

    /// Steps the row's action through the allowed ones (`delta` -1 / +1).
    pub fn step(&mut self, row: usize, delta: isize) {
        if let Some(r) = self.rows.get_mut(row) {
            if !r.t.allowed.is_empty() {
                r.chosen = gp::step_choice(&r.t, r.chosen, delta);
            }
        }
    }

    pub fn skip_problems(&mut self) {
        for r in self.rows.iter_mut().filter(|r| gp::is_problem(&r.t)) {
            if r.t.allowed.contains(&GroupAction::Skip) {
                r.chosen = GroupAction::Skip;
            }
        }
    }

    /// The "Then: ..." line.
    pub fn then_line(&self) -> String {
        gp::then_line(self.mode, &self.decisions())
    }

    /// The remotes a force push replaces commits on, and how many.
    pub fn force_rows(&self) -> Vec<(String, u32)> {
        gp::force_rows(&self.decisions())
            .into_iter()
            .map(|(r, n)| (r.to_string(), n))
            .collect()
    }

    /// The request a Run sends: the decisions in plan order.
    pub fn request(&self) -> RemoteGroupRunRequest {
        gp::run_request(
            &self.branch,
            self.mode,
            self.tags,
            self.prefer_rebase,
            &self.decisions(),
        )
    }

    /// The rows as drawn: remote, state, action (tests).
    pub fn row_texts(&self) -> Vec<(String, String, String)> {
        self.rows
            .iter()
            .map(|r| {
                (
                    r.t.remote.clone(),
                    gp::state_text(&r.t).0,
                    gp::action_label(r.chosen, &r.t.remote),
                )
            })
            .collect()
    }

    fn open_list(&mut self, row: usize) {
        if let Some(r) = self.rows.get(row) {
            let at = r.t.allowed.iter().position(|a| *a == r.chosen).unwrap_or(0);
            self.list = Some((row, at));
            self.cursor = row;
        }
    }

    fn pick(&mut self, row: usize, k: usize) {
        if let Some(action) = self.rows.get(row).and_then(|r| r.t.allowed.get(k)).copied() {
            self.choose(row, action);
        }
        self.list = None;
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if ks.modifiers.control {
            return;
        }
        // An open list owns the keys: Up / Down highlight, Enter (an action) or Space picks.
        if let Some((row, hi)) = self.list {
            let n = self.rows.get(row).map_or(0, |r| r.t.allowed.len());
            match ks.key.as_str() {
                "up" => self.list = Some((row, hi.saturating_sub(1))),
                "down" => self.list = Some((row, (hi + 1).min(n.saturating_sub(1)))),
                "space" => self.pick(row, hi),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let n = self.rows.len();
        let at = self.cursor;
        match ks.key.as_str() {
            "up" => self.cursor = at.saturating_sub(1),
            "down" => self.cursor = (at + 1).min(n.saturating_sub(1)),
            "left" => self.step(at, -1),
            "right" => self.step(at, 1),
            "space" => self.open_list(at),
            "s" => self.choose(at, GroupAction::Skip),
            "t" if self.mode == GroupMode::Push => self.tags = !self.tags,
            "f" => {
                if let Some(again) = self.on_again.clone() {
                    cx.stop_propagation();
                    again(window, cx);
                }
                return;
            }
            k if k.len() == 1 && ('1'..='9').contains(&k.chars().next().unwrap_or(' ')) => {
                let i = k.as_bytes()[0] as usize - b'1' as usize;
                if i < n {
                    self.cursor = i;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Enter: picks the highlighted action of an open list, else opens the row's list.
    fn enter(&mut self, cx: &mut Context<Self>) {
        match self.list {
            Some((row, hi)) => self.pick(row, hi),
            None => self.open_list(self.cursor),
        }
        cx.notify();
    }

    /// Esc: closes an open list; else the dialog's own Esc closes the dialog.
    fn escape(&mut self, cx: &mut Context<Self>) {
        if self.list.take().is_some() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    /// The action field of `row`: "Push ▾", its list right under it while open.
    fn action_field(&self, row: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let r = &self.rows[row];
        let (hover, sel) = (skin.hover, skin.selection);
        let band = h_flex()
            .id(("push-plan-action", row))
            .debug_selector(move || format!("push-plan-action-{row}"))
            .w(zpx(260.0))
            .h(zpx(22.0))
            .px_2()
            .gap_1()
            .items_center()
            .rounded(zpx(3.0))
            .bg(skin.input_bg)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(gp::action_label(r.chosen, &r.t.remote)),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child("\u{25BE}"),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.list.is_some_and(|(at, _)| at == row) {
                    this.list = None;
                } else {
                    this.open_list(row);
                }
                cx.notify();
            }));
        let list = self.list.filter(|(at, _)| *at == row).map(|(_, hi)| {
            let rows = r.t.allowed.iter().enumerate().map(|(k, a)| {
                div()
                    .id(("push-plan-option", row * 16 + k))
                    .debug_selector(move || format!("push-plan-option-{row}-{k}"))
                    .px_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(k == hi, move |d| d.bg(sel))
                    .child(gp::action_label(*a, &r.t.remote))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pick(row, k);
                        cx.notify();
                    }))
            });
            gpui_kit::deferred(
                gpui_kit::anchored()
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(
                        v_flex()
                            .occlude()
                            .min_w(zpx(260.0))
                            .py_1()
                            .bg(skin.bg)
                            .border_1()
                            .border_color(skin.border_focused)
                            .rounded(zpx(3.0))
                            .shadow_md()
                            .children(rows),
                    ),
            )
            .with_priority(gpui_kit::base::POPUP_PRIORITY)
        });
        v_flex().child(band).children(list).into_any_element()
    }
}

impl Focusable for PlanTable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn tone(t: StateTone, skin: &Skin) -> gpui_kit::Hsla {
    match t {
        StateTone::Good => skin.success,
        StateTone::Warn => skin.warning,
        StateTone::Bad => skin.danger,
        StateTone::Muted => skin.muted,
    }
}

impl Render for PlanTable {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let mut root = v_flex()
            .id("push-plan")
            .debug_selector(|| "push-plan".into())
            .key_context("GpPushPlan")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &PushEnter, _, cx| this.enter(cx)))
            .on_action(cx.listener(|this, _: &PushEscape, _, cx| this.escape(cx)))
            .on_action(cx.listener(|this, _: &PushRun, window, cx| {
                if let Some(run) = this.on_run.clone() {
                    run(window, cx);
                }
            }))
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .gap_2();
        match &self.load {
            Load::Loading | Load::Failed(_) => {
                let (text, color) = match &self.load {
                    Load::Failed(why) => (why.clone(), skin.danger),
                    _ => (m::LOADING.get().to_string(), skin.muted),
                };
                return root.child(
                    div()
                        .id("push-plan-loading")
                        .text_sm()
                        .text_color(color)
                        .child(text),
                );
            }
            Load::Ready => {}
        }
        if let Some(local) = self.local {
            let sha: String = local.to_string().chars().take(7).collect();
            root = root.child(
                div()
                    .id("push-plan-local")
                    .text_sm()
                    .text_color(skin.muted)
                    .child(m::local_at(&self.branch, sha)),
            );
        }
        let state_w = 120.0;
        let mut table = v_flex().gap(zpx(2.0)).child(
            h_flex()
                .gap_2()
                .text_xs()
                .text_color(skin.muted)
                .child(div().flex_none().w(zpx(3.0)))
                .child(
                    div()
                        .flex_none()
                        .w(zpx(NAME_W))
                        .child(m::COL_REMOTE.get().to_string()),
                )
                .child(
                    div()
                        .flex_none()
                        .w(zpx(state_w))
                        .child(m::COL_STATE.get().to_string()),
                )
                .child(div().flex_1().child(m::COL_ACTION.get().to_string())),
        );
        for ix in 0..self.rows.len() {
            let selected = ix == self.cursor;
            let r = &self.rows[ix];
            let (state, t) = gp::state_text(&r.t);
            let conflict = gp::conflict_line(&r.t, r.chosen);
            let remote = r.t.remote.clone();
            let field = self.action_field(ix, &skin, cx);
            let me = cx.entity().downgrade();
            table = table.child(
                v_flex()
                    .id(("push-plan-row", ix))
                    .debug_selector(move || format!("push-plan-row-{ix}"))
                    .when(selected, |d| d.bg(skin.hover))
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.cursor = ix;
                            cx.notify();
                        });
                    })
                    .child(
                        h_flex()
                            .h(zpx(24.0))
                            .gap_2()
                            .items_center()
                            .child(bar(selected, &skin))
                            .child(
                                div()
                                    .flex_none()
                                    .w(zpx(NAME_W))
                                    .truncate()
                                    .text_sm()
                                    .child(remote),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .w(zpx(state_w))
                                    .truncate()
                                    .text_sm()
                                    .text_color(tone(t, &skin))
                                    .child(state),
                            )
                            .child(field),
                    )
                    .when_some(conflict, |d, line| {
                        d.child(
                            div()
                                .pl(zpx(12.0))
                                .text_xs()
                                .text_color(skin.warning)
                                .child(line),
                        )
                    }),
            );
        }
        root = root.child(table);
        if self.mode == GroupMode::Push {
            let me = cx.entity().downgrade();
            root = root.child(
                div()
                    .mt_2()
                    .debug_selector(|| "push-plan-tags".into())
                    .child(
                        Checkbox::new("push-plan-tags")
                            .label(m::TAGS.get().to_string())
                            .checked(self.tags)
                            .on_click(move |on, _, cx| {
                                let on = *on;
                                let _ = me.update(cx, |this, cx| {
                                    this.tags = on;
                                    cx.notify();
                                });
                            }),
                    ),
            );
        }
        root = root.child(
            div()
                .id("push-plan-then")
                .debug_selector(|| "push-plan-then".into())
                .text_sm()
                .child(self.then_line()),
        );
        if let Some((remote, count)) = self.force_rows().into_iter().next() {
            root = root.child(
                div()
                    .id("push-plan-force")
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.warning)
                    .child(m::force_note(u64::from(count), remote)),
            );
        }
        let rebase = gp::rebase_warning(&self.decisions());
        if !rebase.is_empty() {
            root = root.child(
                div()
                    .id("push-plan-rebase")
                    .text_sm()
                    .text_color(skin.warning)
                    .child(m::rebase_warn(rebase.join(", "))),
            );
        }
        root
    }
}
