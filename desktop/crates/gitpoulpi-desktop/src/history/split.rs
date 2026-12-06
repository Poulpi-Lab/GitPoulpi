//! "Split commit": the editor that recomposes one commit into several, in the centre of the window.
//!
//! The model (changes, parts, the plan the daemon takes, the daemon's own check) is `gitpoulpi_app::split`; this file
//! is the screen around it. The left column lists the new commits, oldest first, each with a message and
//! controls to move or delete it; the right column lists the files and hunks of the original commit (a
//! hunk's lines in line mode) with one button per new commit: a click gives the row to it. Applying sends
//! `Action::SplitCommit` (one undo entry; the rewrite never touches the index or the working tree).
//!
//! Keys, as in the terminal UI: Tab switches between the commits and the changes. On the changes `1`..`9`
//! give the row under the cursor to that commit, `0` takes it back, `n` gives it to a new commit, `m` or
//! Enter opens the list of commits to choose from, `v` (`split.line_mode`) opens a hunk's lines, Up / Down
//! move the cursor (Shift extends the selection). On the commits Up / Down select, `e` or Enter edits the
//! message in the Reword popup, `d` deletes, `n` adds one. Everywhere `Alt+Up` / `Alt+Down`
//! (`split.move_up` / `split.move_down`) move the selected commit, `Shift+R` (`split.reset`) starts over,
//! `s` signs, `Ctrl+S` / `Ctrl+Enter` split and `Esc` leaves.

use crate::check::Checkbox;
use crate::zoom::zpx;
use gitpoulpi_app::keymap::{self, Action as Bind, Ctx};
use gitpoulpi_app::split::{RowOwner as Owner, SplitModel, SplitPane, SplitRow as Row};
use gitpoulpi_core::domain::{Oid, OperationKind, SplitRefusal, SplitSource};
use gitpoulpi_i18n::msg::{self, split_ui as t};
use gitpoulpi_link::Action;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::facts::short;
use crate::agent_view::proposal::Mark;
use crate::commands::history_ops::SplitCmd;
use crate::daemon::Shared;
use crate::theme::Skin;

/// The key context of the editor.
pub const CONTEXT: &str = "GpSplit";

gpui_kit::actions!(gp_split, [SwitchPane]);

/// Tab switches the pane (the framework's own Tab would walk the focus out of the editor).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", SwitchPane, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("shift-tab", SwitchPane, Some(CONTEXT)),
    ]);
}

/// What the editor tells the window.
pub enum SplitEvent {
    /// Leave the editor; `back_to` is the rebase popup's upstream to return to.
    Close {
        back_to: Option<Oid>,
    },
    Say(String),
}

enum Load {
    Loading,
    Ready(Box<SplitModel>),
    Failed(String),
}

pub struct SplitView {
    backend: Shared,
    commit: Oid,
    summary: String,
    back_to: Option<Oid>,
    load: Load,
    /// The list of commits a row can be given to is open on this row, with this entry highlighted (`m`, Enter, or a
    /// click on the row's field): the terminal UI's assignment combo.
    combo: Option<(usize, usize)>,
    /// The Reword popup of a part is open: the flag says whether it still is.
    editing: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    error: Option<String>,
    /// An agent's proposal filled the editor in: it hears what the user applies.
    proposal: Option<Mark>,
    focus: FocusHandle,
}

impl EventEmitter<SplitEvent> for SplitView {}

impl SplitView {
    pub fn new(
        backend: Shared,
        commit: Oid,
        back_to: Option<Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fut = backend.call_typed::<SplitSource>(
            OperationKind::SplitSource,
            serde_json::json!({ "commit": commit }),
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = fut.await;
            let _ = this.update_in(cx, |this, window, cx| this.on_source(answer, window, cx));
        })
        .detach();
        Self {
            backend,
            commit,
            summary: String::new(),
            back_to,
            load: Load::Loading,
            combo: None,
            editing: None,
            error: None,
            proposal: None,
            focus: cx.focus_handle(),
        }
    }

    /// The editor opened on what the AI proposed: the commit's changes, already read, and the plan the model
    /// made for them. A plan that is not there leaves the plain editor with the reason in its note.
    pub fn from_ai(
        backend: Shared,
        source: SplitSource,
        plan: Result<Vec<gitpoulpi_core::domain::SplitPart>, String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let commit = source.commit;
        let mut view = Self {
            backend,
            commit,
            summary: String::new(),
            back_to: None,
            load: Load::Loading,
            combo: None,
            editing: None,
            error: None,
            proposal: None,
            focus: cx.focus_handle(),
        };
        view.summary = source.message.lines().next().unwrap_or("").to_string();
        let model = match plan {
            Ok(parts) => SplitModel::with_parts(source, parts),
            Err(why) => {
                let mut model = SplitModel::new(source);
                model.note(t::ai_failed(&why));
                model
            }
        };
        view.load = Load::Ready(Box::new(model));
        view
    }

    fn on_source(
        &mut self,
        answer: Result<SplitSource, gitpoulpi_core::Error>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(source) => {
                self.summary = source.message.lines().next().unwrap_or("").to_string();
                let model = SplitModel::new(source);
                self.load = Load::Ready(Box::new(model));
            }
            Err(error) => {
                self.load = Load::Failed(crate::daemon::host::failure_text(&error));
            }
        }
        cx.notify();
    }

    // ---- reading (render and tests) ------------------------------------------------------------------

    /// The commit being split.
    pub fn commit(&self) -> Oid {
        self.commit
    }

    /// Marks the editor as an agent's proposal. Nothing is split: the user's own Apply is the only confirm.
    pub fn propose(&mut self, mark: Mark) {
        if let Some(model) = self.model() {
            mark.set_proposed(&plan_text(&model.request().parts));
        }
        self.proposal = Some(mark);
    }

    pub fn model(&self) -> Option<&SplitModel> {
        match &self.load {
            Load::Ready(m) => Some(m),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.load, Load::Loading)
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn part_count(&self) -> usize {
        self.model().map_or(0, |m| m.part_count())
    }

    /// The message of each new commit.
    pub fn messages(&self, _cx: &App) -> Vec<String> {
        self.model().map(messages_of).unwrap_or_default()
    }

    /// Sets the message of new commit `k` (what the Reword popup's Apply does).
    pub fn set_message(
        &mut self,
        k: usize,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Load::Ready(m) = &mut self.load {
            if k < m.part_count() {
                m.set_part_message(k, text.to_string());
            }
        }
        self.error = None;
        cx.notify();
    }

    /// Whether the Reword popup of a part is open.
    pub fn is_editing_message(&self) -> bool {
        self.editing.as_ref().is_some_and(|open| open.get())
    }

    /// Opens the Reword popup on the message of new commit `k` (the terminal UI embeds the same popup);
    /// Apply puts the text back into the part.
    pub fn edit_part(&mut self, k: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.model() else { return };
        if k >= m.part_count() {
            return;
        }
        let message = m.part_message(k).to_string();
        let me = cx.entity().downgrade();
        self.editing = Some(super::reword::open_embedded(
            window,
            cx,
            self.backend.clone(),
            self.commit,
            &message,
            move |text, window, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.set_message(k, &text, window, cx);
                    this.focus.focus(window, cx);
                });
            },
        ));
        cx.notify();
    }

    fn rows(&self) -> Vec<Row> {
        self.model().map(|m| m.rows()).unwrap_or_default()
    }

    /// Why Split is disabled, in the UI language.
    pub fn validation_text(&self, _cx: &App) -> Option<String> {
        self.model()?.validation().err().map(refusal_text)
    }

    /// The selected new commit.
    pub fn part_cursor(&self) -> usize {
        self.model().map_or(0, |m| m.selected_part())
    }

    /// The row of the changes list under the cursor.
    pub fn row_cursor(&self) -> usize {
        self.model().map_or(0, |m| m.row_cursor)
    }

    pub fn cursor_row(&self) -> Option<Row> {
        self.model().and_then(|m| m.cursor_row())
    }

    // ---- editing the plan ----------------------------------------------------------------------------

    pub fn select_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        let rows = self.rows();
        if let (Load::Ready(m), Some(row)) = (
            &mut self.load,
            rows.get(ix.min(rows.len().saturating_sub(1))),
        ) {
            m.select_row(*row);
        }
        cx.notify();
    }

    fn step_row(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.move_cursor(delta, extend);
        }
        cx.notify();
    }

    /// Gives the row under the cursor to `part` (`None` takes it back).
    pub fn assign_cursor(&mut self, part: Option<usize>, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.assign_selection(part);
        }
        self.error = None;
        cx.notify();
    }

    /// Gives `row` (a click on a row's button) to `part`.
    pub fn assign_row(&mut self, ix: usize, part: Option<usize>, cx: &mut Context<Self>) {
        self.select_row(ix, cx);
        self.assign_cursor(part, cx);
    }

    /// Appends an empty new commit (and selects it); returns its index.
    pub fn add_part(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        let Load::Ready(m) = &mut self.load else {
            return None;
        };
        let k = m.add_part();
        let _ = window;
        cx.notify();
        Some(k)
    }

    /// Puts the row under the cursor into a new last commit.
    pub fn new_part_from_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(k) = self.add_part(window, cx) {
            self.assign_cursor(Some(k), cx);
        }
    }

    pub fn remove_part(&mut self, k: usize, cx: &mut Context<Self>) {
        let Load::Ready(m) = &mut self.load else {
            return;
        };
        match m.try_remove_part(k) {
            Ok(()) => self.error = None,
            Err(why) => self.error = Some(refusal_text(why)),
        }
        cx.notify();
    }

    /// Moves the selected new commit up (`-1`) or down (`1`); its changes go with it.
    pub fn move_part(&mut self, delta: isize, cx: &mut Context<Self>) {
        let k = self.part_cursor();
        if let Load::Ready(m) = &mut self.load {
            m.move_part(k, delta);
        }
        cx.notify();
    }

    pub fn select_part(&mut self, k: usize, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            let last = m.part_count().saturating_sub(1);
            m.select_part(k.min(last));
        }
        cx.notify();
    }

    pub fn toggle_sign(&mut self, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.set_sign(!m.sign());
        }
        cx.notify();
    }

    /// Back to what the editor opened with.
    pub fn reset(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Load::Ready(m) = &mut self.load else {
            return;
        };
        m.reset();
        // The shared reset keeps the sign box; this editor puts it back to the commit's default.
        m.set_sign(m.source.sign_default);
        self.combo = None;
        self.error = None;
        cx.notify();
    }

    /// Line mode: the hunk under the cursor lists its changed lines; again, back to hunks.
    pub fn toggle_line_mode(&mut self, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.toggle_line_mode();
        }
        cx.notify();
    }

    // ---- apply, leave --------------------------------------------------------------------------------

    /// Sends the split when the plan is valid; otherwise says why not.
    pub fn apply(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model().cloned() else {
            return;
        };
        if let Err(why) = model.validation() {
            self.error = Some(refusal_text(why));
            return cx.notify();
        }
        let req = model.request();
        if let Some(mark) = &self.proposal {
            mark.confirm(&plan_text(&req.parts));
        }
        self.backend.submit(Action::SplitCommit { req });
        cx.emit(SplitEvent::Say(t::SPLITTING.get().to_string()));
        cx.emit(SplitEvent::Close { back_to: None });
    }

    /// Leaves without splitting.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(SplitEvent::Close {
            back_to: self.back_to,
        });
    }

    /// Runs a `split.*` command.
    pub fn run(&mut self, cmd: SplitCmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            // The changes' key: nothing from the commits pane (the terminal UI's `split_ui`).
            SplitCmd::LineMode if self.pane() == SplitPane::Changes => self.toggle_line_mode(cx),
            SplitCmd::LineMode => {}
            SplitCmd::MoveUp => self.move_part(-1, cx),
            SplitCmd::MoveDown => self.move_part(1, cx),
            SplitCmd::Reset => self.reset(window, cx),
        }
    }

    /// Opens the list of commits the selected rows can be given to, on the cursor row (the terminal UI's
    /// assignment combo): Unassigned, every commit with its number and summary, and a new commit.
    pub fn open_combo(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.model() else { return };
        let Some(row) = m.cursor_row() else { return };
        let at = m.rows().iter().position(|r| *r == row).unwrap_or(0);
        // The current owner starts highlighted: entry 0 is Unassigned, then the commits, then New.
        let highlighted = match m.row_owner(row) {
            Owner::Part(k) => k + 1,
            _ => 0,
        };
        self.combo = Some((at, highlighted));
        cx.notify();
    }

    /// The entries of the open list: Unassigned, the commits, a new commit.
    fn combo_len(&self) -> usize {
        self.model().map_or(0, |m| m.part_count() + 2)
    }

    /// Picks entry `i` of the open list and closes it.
    pub fn pick_combo(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.model().map_or(0, |m| m.part_count());
        self.combo = None;
        if i == 0 {
            self.assign_cursor(None, cx);
        } else if i <= n {
            self.assign_cursor(Some(i - 1), cx);
        } else {
            self.new_part_from_cursor(window, cx);
        }
        cx.notify();
    }

    /// Whether the list of commits is open (tests).
    pub fn combo_open(&self) -> bool {
        self.combo.is_some()
    }

    /// Tab: the keyboard goes to the other pane.
    pub fn toggle_pane(&mut self, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.toggle_pane();
        }
        cx.notify();
    }

    /// The pane that has the keyboard.
    pub fn pane(&self) -> SplitPane {
        self.model().map_or(SplitPane::Changes, |m| m.pane())
    }

    /// The editor's own keys, as the terminal UI's `on_key`. `true` when used.
    fn own_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ks = &ev.keystroke;
        let ctrl_or_alt = ks.modifiers.control || ks.modifiers.alt;
        if ctrl_or_alt {
            let Some(chord) = crate::commands::keys::chord_of(ks) else {
                return false;
            };
            if keymap::current().action_exact(Ctx::Compose, chord) == Some(Bind::ComposeApply) {
                self.apply(window, cx);
                return true;
            }
            return false;
        }
        // The open list is modal: its own keys, nothing else.
        if let Some((row, at)) = self.combo {
            let n = self.combo_len();
            match ks.key.as_str() {
                "escape" => self.combo = None,
                "up" | "k" => self.combo = Some((row, at.saturating_sub(1))),
                "down" | "j" => self.combo = Some((row, (at + 1).min(n.saturating_sub(1)))),
                "enter" => self.pick_combo(at, window, cx),
                _ => {}
            }
            cx.notify();
            return true;
        }
        if self.is_editing_message() {
            return false;
        }
        let shift = ks.modifiers.shift;
        match (ks.key.as_str(), self.pane()) {
            ("escape", _) => self.close(cx),
            ("tab", _) => self.toggle_pane(cx),
            ("s", _) if !shift => self.toggle_sign(cx),
            // The commits.
            ("up" | "k", SplitPane::Parts) if !shift => self.move_part_cursor(-1, cx),
            ("down" | "j", SplitPane::Parts) if !shift => self.move_part_cursor(1, cx),
            ("e" | "enter", SplitPane::Parts) if !shift => {
                let k = self.part_cursor();
                self.edit_part(k, window, cx)
            }
            ("d" | "delete", SplitPane::Parts) if !shift => {
                let k = self.part_cursor();
                self.remove_part(k, cx)
            }
            ("n", SplitPane::Parts) if !shift => {
                self.add_part(window, cx);
            }
            (d, SplitPane::Parts) if d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9') => {
                self.select_part((d.as_bytes()[0] - b'1') as usize, cx)
            }
            // The changes.
            ("up", SplitPane::Changes) => self.step_row(-1, shift, cx),
            ("down", SplitPane::Changes) => self.step_row(1, shift, cx),
            ("k", SplitPane::Changes) if !shift => self.step_row(-1, false, cx),
            ("j", SplitPane::Changes) if !shift => self.step_row(1, false, cx),
            ("n", SplitPane::Changes) if !shift => self.new_part_from_cursor(window, cx),
            ("0", SplitPane::Changes) => self.assign_cursor(None, cx),
            ("m" | "enter", SplitPane::Changes) if !shift => self.open_combo(cx),
            (d, SplitPane::Changes) if d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9') => {
                self.assign_cursor(Some((d.as_bytes()[0] - b'1') as usize), cx)
            }
            _ => return false,
        }
        true
    }

    /// Up / Down on the commits: the selection moves, without leaving the list.
    fn move_part_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.move_part_cursor(delta);
        }
        cx.notify();
    }

    // ---- painting --------------------------------------------------------------------------------------
}

/// The message of each part of the model, oldest first.
fn messages_of(model: &SplitModel) -> Vec<String> {
    (0..model.part_count())
        .map(|k| model.part_message(k).to_string())
        .collect()
}

fn whole_text(reason: gitpoulpi_core::domain::WholeReason) -> &'static str {
    use gitpoulpi_core::domain::WholeReason as W;
    match reason {
        W::Binary => t::WHOLE_BINARY,
        W::ModeOnly => t::WHOLE_MODE,
        W::Added => t::WHOLE_ADDED,
        W::Deleted => t::WHOLE_DELETED,
        W::Submodule => t::WHOLE_SUBMODULE,
        W::Lfs => t::WHOLE_LFS,
    }
    .get()
}

/// A refusal in the UI language: the words the typed error uses.
fn refusal_text(refusal: SplitRefusal) -> String {
    gitpoulpi_link::error_text::split_refusal(refusal)
        .get()
        .to_string()
}

impl Focusable for SplitView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// What a split plan reads as, for "edited" to compare: the plan itself (messages and pieces), so moving a
/// change is an edit too.
fn plan_text(parts: &[gitpoulpi_core::domain::SplitPart]) -> String {
    serde_json::to_string(parts).unwrap_or_default()
}

impl SplitView {
    /// The colour of new commit `k`: the graph's lane palette, in order.
    fn part_color(skin: &Skin, k: usize) -> gpui_kit::Hsla {
        let lanes = &skin.lanes;
        lanes
            .get(k % lanes.len().max(1))
            .copied()
            .unwrap_or(skin.accent)
    }

    /// The one-cell owner mark of a row: the commit's number in its colour, `*` for several, a dot for none.
    fn owner_mark(skin: &Skin, owner: Owner) -> (String, gpui_kit::Hsla) {
        match owner {
            Owner::Part(k) => ((k + 1).to_string(), Self::part_color(skin, k)),
            Owner::Mixed => ("*".to_string(), skin.warning),
            Owner::Unassigned => ("\u{b7}".to_string(), skin.warning),
        }
    }

    /// Both panes, as the terminal UI lays them out: the new commits on the left (heading, the unassigned
    /// note, one row each, "+ New commit", the sign box), the changes of the original commit on the right.
    fn ready_body(
        &self,
        model: &SplitModel,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let (accent, muted, hover, sel) = (skin.accent, skin.muted, skin.hover, skin.selection);
        let n = model.part_count();
        let parts_focused = model.pane() == SplitPane::Parts;
        let changes_focused = model.pane() == SplitPane::Changes;
        let heading = |text: String, focused: bool| {
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(if focused { accent } else { skin.text })
                .child(text)
        };
        let ctl = |id: (&'static str, usize), glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .debug_selector(move || format!("{}-{}", id.0, id.1))
                .px_1()
                .text_sm()
                .rounded(zpx(3.0))
                .text_color(if enabled { skin.text } else { skin.disabled })
                .when(enabled, |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
                .child(glyph)
        };
        let unassigned = model.unassigned_count();
        let parts =
            v_flex()
                .id("split-parts")
                .debug_selector(|| "split-parts".to_string())
                .flex_1()
                .border_r_1()
                .border_color(skin.border)
                .min_w(zpx(240.0))
                .gap_1()
                .p_2()
                .child(heading(t::PARTS_TITLE.get().to_string(), parts_focused))
                .children((unassigned > 0).then(|| {
                    div()
                        .id("split-unassigned")
                        .text_sm()
                        .text_color(skin.warning)
                        .child(format!("! {}", t::unassigned_left(unassigned as u64)))
                }))
                .children((0..n).map(|k| {
                    let selected = k == model.selected_part();
                    let (summary, _) = gitpoulpi_app::reword::split_message(model.part_message(k));
                    let empty = summary.trim().is_empty();
                    h_flex()
                        .id(("split-part", k))
                        .debug_selector(move || format!("split-part-{k}"))
                        .gap_1()
                        .items_center()
                        .px_1()
                        .h(zpx(24.0))
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .when(selected && parts_focused, move |d| d.bg(sel))
                        .on_click(cx.listener(
                            move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                                this.select_part(k, cx);
                                if ev.click_count() >= 2 {
                                    this.edit_part(k, window, cx);
                                }
                            },
                        ))
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(Self::part_color(skin, k))
                                .child(format!("{}", k + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(if empty { muted } else { skin.text })
                                .child(if empty {
                                    t::NO_MESSAGE.get().to_string()
                                } else {
                                    summary
                                }),
                        )
                        .when(selected, |d| {
                            d.child(
                                ctl(("split-edit", k), "\u{270E}", true).on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.select_part(k, cx);
                                        this.edit_part(k, window, cx);
                                    },
                                )),
                            )
                            .child(
                                ctl(("split-up", k), "\u{25B2}", k > 0).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.select_part(k, cx);
                                        this.move_part(-1, cx);
                                    },
                                )),
                            )
                            .child(ctl(("split-down", k), "\u{25BC}", k + 1 < n).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.select_part(k, cx);
                                    this.move_part(1, cx);
                                }),
                            ))
                            .child(
                                ctl(("split-del", k), "\u{2715}", n > 2).on_click(
                                    cx.listener(move |this, _, _, cx| this.remove_part(k, cx)),
                                ),
                            )
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("{}", model.part_pieces(k))),
                        )
                }))
                .child(
                    div()
                        .id("split-new")
                        .px_1()
                        .text_sm()
                        .text_color(accent)
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .child(t::NEW_PART.get().to_string())
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(k) = this.add_part(window, cx) {
                                this.select_part(k, cx);
                            }
                        })),
                )
                // The sign box sits at the foot of the column, as the terminal UI's.
                .child(div().flex_1())
                .child(
                    v_flex()
                        .debug_selector(|| "split-sign-box".to_string())
                        .gap_1()
                        .child(
                            Checkbox::new("split-sign")
                                .label(t::SIGN.get())
                                .checked(model.sign())
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_sign(cx))),
                        )
                        .when(!model.sign(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(t::SIGN_OFF_NOTE.get()),
                            )
                        }),
                );

        let rows = model.rows();
        let selected_rows = model.selection();
        let cursor = model.cursor_row();
        let mut heading_text = t::CHANGES_TITLE.get().to_string();
        if model.line_mode() {
            heading_text.push_str(&format!("  \u{b7} {}", t::LINE_MODE.get()));
        }
        let cursor_at = cursor
            .and_then(|c| rows.iter().position(|r| *r == c))
            .unwrap_or(0);
        let combo = self.combo;
        let changes = v_flex()
            .id("split-changes")
            .flex_1()
            .min_w(zpx(320.0))
            .gap_px()
            .p_2()
            .child(
                h_flex()
                    .justify_between()
                    .child(heading(heading_text, changes_focused))
                    .child(div().text_xs().text_color(muted).child(format!(
                        "{}/{}",
                        cursor_at + 1,
                        rows.len()
                    ))),
            )
            .children(rows.iter().copied().enumerate().map(|(ix, row)| {
                let owner = model.row_owner(row);
                let (mark, color) = Self::owner_mark(skin, owner);
                let selected = selected_rows.contains(&row) && changes_focused;
                let files = &model.source.files;
                let text = match row {
                    Row::File(fi) => {
                        let f = &files[fi];
                        let note = f
                            .whole_only
                            .map(|r| format!("  {}", whole_text(r)))
                            .unwrap_or_default();
                        format!("{} {}{note}", status_letter(f.status), f.path.display())
                    }
                    Row::Hunk(fi, hi) => {
                        let h = &files[fi].hunks[hi];
                        format!(
                            "  @@ -{},{} +{},{} @@",
                            h.old_start, h.old_lines, h.new_start, h.new_lines
                        )
                    }
                    Row::Line(fi, hi, li) => {
                        let line = &files[fi].hunks[hi].lines[li as usize];
                        let sign = match line.origin {
                            gitpoulpi_core::domain::LineOrigin::Add => '+',
                            gitpoulpi_core::domain::LineOrigin::Delete => '-',
                            gitpoulpi_core::domain::LineOrigin::Context => ' ',
                        };
                        format!("    {sign} {}", line_text(&line.content))
                    }
                };
                let text_color = match row {
                    Row::Hunk(..) => accent,
                    Row::Line(fi, hi, li) => match files[fi].hunks[hi].lines[li as usize].origin {
                        gitpoulpi_core::domain::LineOrigin::Add => skin.diff.add_fg,
                        gitpoulpi_core::domain::LineOrigin::Delete => skin.diff.del_fg,
                        gitpoulpi_core::domain::LineOrigin::Context => skin.text,
                    },
                    Row::File(_) => skin.text,
                };
                let open_here = combo.filter(|(r, _)| *r == ix);
                h_flex()
                    .id(("split-row", ix))
                    .debug_selector(move || format!("split-row-{ix}"))
                    .relative()
                    .gap_1()
                    .items_center()
                    .px_1()
                    .h(zpx(22.0))
                    .rounded(zpx(3.0))
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(selected, move |d| d.bg(sel))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_row(ix, cx)))
                    .child(
                        div()
                            .w(zpx(16.0))
                            .flex_none()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(color)
                            .child(mark.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(text_color)
                            .when(matches!(row, Row::File(_)), |d| {
                                d.font_weight(gpui_kit::FontWeight::BOLD)
                            })
                            .child(text),
                    )
                    // The dropdown at the right end: the owner and a `▾`, a click opens the list of commits.
                    .child(
                        div()
                            .id(("split-assign", ix))
                            .debug_selector(move || format!("split-assign-{ix}"))
                            .flex_none()
                            .px_2()
                            .rounded(zpx(3.0))
                            .bg(skin.button)
                            .text_xs()
                            .text_color(color)
                            .cursor_pointer()
                            .hover(|d| d.opacity(0.85))
                            .child(format!("{mark} \u{25BE}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_row(ix, cx);
                                this.open_combo(cx);
                            })),
                    )
                    .children(open_here.map(|(_, at)| self.combo_list(model, at, skin, cx)))
            }));
        h_flex()
            .id("split-body")
            .flex_1()
            .items_stretch()
            .flex_wrap()
            .child(parts)
            .child(changes)
            .into_any_element()
    }

    /// The list of commits a row can be given to, hanging from its dropdown: Unassigned, each commit with its
    /// number and summary, and a new commit.
    fn combo_list(
        &self,
        model: &SplitModel,
        highlighted: usize,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let n = model.part_count();
        let (hover, sel) = (skin.hover, skin.selection);
        let mut entries = vec![t::COMBO_UNASSIGNED.get().to_string()];
        entries.extend((0..n).map(|k| model.part_label(k)));
        entries.push(t::COMBO_NEW.get().to_string());
        let list = v_flex()
            .id("split-combo")
            .debug_selector(|| "split-combo".to_string())
            .occlude()
            .absolute()
            .top(zpx(22.0))
            .right_0()
            .min_w(zpx(220.0))
            .py_1()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.dropdown_bg)
            .children(entries.into_iter().enumerate().map(|(i, label)| {
                div()
                    .id(("split-combo-row", i))
                    .debug_selector(move || format!("split-combo-row-{i}"))
                    .px_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(i == highlighted, move |d| d.bg(sel))
                    .child(label)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.pick_combo(i, window, cx)),
                    )
            }));
        // Painted after the rows below its own: in tree order they showed through it.
        gpui_kit::deferred(list)
            .with_priority(gpui_kit::base::POPUP_PRIORITY)
            .into_any_element()
    }
}

/// The letter of a file's status.
fn status_letter(status: gitpoulpi_core::domain::FileStatus) -> char {
    use gitpoulpi_core::domain::FileStatus as S;
    match status {
        S::Untracked | S::Added | S::Staged => 'A',
        S::Modified => 'M',
        S::Conflicted => 'U',
        S::Renamed => 'R',
        S::Deleted => 'D',
    }
}

/// The text of a changed line: its first line, tabs spread, no newline.
fn line_text(content: &str) -> String {
    content
        .trim_end_matches(['\n', '\r'])
        .replace('\t', "    ")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

impl Render for SplitView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let (accent, border, hover, sel, muted) = (
            skin.accent,
            skin.border,
            skin.hover,
            skin.selection,
            skin.muted,
        );
        let chip = move |id: (&'static str, usize), label: String, on: bool| {
            div()
                .id(id)
                .px_2()
                .h(zpx(22.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if on { accent } else { border })
                .text_xs()
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .when(on, move |d| d.bg(sel))
                .child(label)
        };
        let mut title = t::title(short(self.commit), &self.summary);
        if let Some(mark) = &self.proposal {
            title = format!(
                "{title} {} {}",
                crate::agent_view::SPARK,
                msg::ui_intent::proposed_by(mark.client())
            );
        }
        let head = h_flex()
            .gap_2()
            .items_center()
            .p_2()
            .border_b_1()
            .border_color(skin.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                chip(("split-close", 0), "\u{00D7}".into(), false)
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
            );
        let body: gpui_kit::AnyElement = match &self.load {
            Load::Loading => div()
                .p_3()
                .text_sm()
                .text_color(muted)
                .child("\u{2026}")
                .into_any_element(),
            Load::Failed(why) => div()
                .p_3()
                .text_sm()
                .text_color(skin.danger)
                .child(why.clone())
                .into_any_element(),
            Load::Ready(model) => self.ready_body(model, &skin, cx),
        };
        let ready = matches!(self.load, Load::Ready(_));
        let why = self.error.clone().or_else(|| self.validation_text(cx));
        let count = self.part_count();
        let me = cx.entity().downgrade();
        let (m_cancel, m_reset, m_apply) = (me.clone(), me.clone(), me);
        let foot = h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .p_2()
            .border_t_1()
            .border_color(skin.border)
            .child(
                div()
                    .id("split-note")
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(if self.error.is_some() {
                        skin.danger
                    } else {
                        skin.warning
                    })
                    .child(why.clone().unwrap_or_default()),
            )
            .child(
                chip(
                    ("split-reset", 0),
                    msg::rebase_ui::RESET.get().to_string(),
                    false,
                )
                .on_click(move |_, window, cx| {
                    let _ = m_reset.update(cx, |this, cx| this.reset(window, cx));
                }),
            )
            .child(
                chip(
                    ("split-cancel", 0),
                    msg::dialog::CANCEL.get().to_string(),
                    false,
                )
                .on_click(move |_, _, cx| {
                    let _ = m_cancel.update(cx, |this, cx| this.close(cx));
                }),
            )
            .child(
                chip(("split-apply", 0), t::split_into(count as u64), true)
                    .when(!ready || why.is_some(), |d| d.opacity(0.5))
                    .on_click(move |_, window, cx| {
                        let _ = m_apply.update(cx, |this, cx| this.apply(window, cx));
                    }),
            );
        v_flex()
            .id("split")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .on_action(cx.listener(|this, _: &SwitchPane, _, cx| {
                // The editor's list and the Reword popup are not part of the pane walk.
                if this.combo.is_none() && !this.is_editing_message() {
                    this.toggle_pane(cx);
                }
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.own_key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(head)
            .child(
                div()
                    .id("split-scroll")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    // The panes fill the height, so the sign box can sit at the column's foot.
                    .child(v_flex().flex_grow(1.0).flex_shrink_0().child(body)),
            )
            .child(foot)
            .child(
                div()
                    .id("split-keys")
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(t::footer_keys(keymap::current().shown(Bind::ComposeApply))),
            )
    }
}

/// The rebase popup's "split...": opens the editor on `commit` and remembers to come back to the popup
/// on `upstream`.
pub fn open_from_rebase(commit: Oid, upstream: Oid, window: &mut Window, cx: &mut App) {
    if let Some(ws) = crate::app::workspace_of(cx) {
        ws.update(cx, |ws, cx| {
            ws.open_split(commit, Some(upstream), window, cx)
        });
    }
}
