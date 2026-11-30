//! "Split commit": the editor that recomposes one commit into several, in the centre of the window.
//!
//! The model (changes, parts, the plan the daemon takes, the daemon's own check) is `gitpoulpi_app::split`; this file
//! is the screen around it. The left column lists the new commits, oldest first, each with a message and
//! controls to move or delete it; the right column lists the files and hunks of the original commit (a
//! hunk's lines in line mode) with one button per new commit: a click gives the row to it. Applying sends
//! `Action::SplitCommit` (one undo entry; the rewrite never touches the index or the working tree).
//!
//! Keys: `1`..`9` give the row under the cursor to that commit, `0` takes it back, `n` gives it to a new
//! commit, `v` (`split.line_mode`) opens a hunk's lines, `Alt+Up` / `Alt+Down` (`split.move_up` /
//! `split.move_down`) move the selected commit, `Shift+R` (`split.reset`) starts over, `s` signs, Up / Down
//! move the cursor, `Ctrl+S` / `Ctrl+Enter` split and `Esc` leaves.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::{self, Action as Bind, Ctx};
use gitpoulpi_app::split::{RowOwner as Owner, SplitModel, SplitRow as Row};
use gitpoulpi_core::domain::{Oid, OperationKind, SplitRefusal, SplitSource};
use gitpoulpi_i18n::msg::{self, split_ui as t};
use gitpoulpi_link::Action;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window,
};

use super::facts::short;
use super::message::{FieldNews, MessageFields};
use crate::agent_view::proposal::Mark;
use crate::commands::history_ops::SplitCmd;
use crate::daemon::Shared;
use crate::theme::Skin;

/// The key context of the editor.
pub const CONTEXT: &str = "GpSplit";

/// What the editor tells the window.
pub enum SplitEvent {
    /// Leave the editor; `back_to` is the rebase popup's upstream to return to.
    Close {
        back_to: Option<Oid>,
    },
    Say(String),
}

/// One new commit's message fields.
struct PartFields {
    fields: MessageFields,
    _subs: Vec<Subscription>,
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
    parts: Vec<PartFields>,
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
            parts: Vec::new(),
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let commit = source.commit;
        let mut view = Self {
            backend,
            commit,
            summary: String::new(),
            back_to: None,
            load: Load::Loading,
            parts: Vec::new(),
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
        for message in messages_of(&model) {
            let part = view.part_fields(&message, window, cx);
            view.parts.push(part);
        }
        view.load = Load::Ready(Box::new(model));
        view
    }

    fn on_source(
        &mut self,
        answer: Result<SplitSource, gitpoulpi_core::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(source) => {
                self.summary = source.message.lines().next().unwrap_or("").to_string();
                let model = SplitModel::new(source);
                for message in messages_of(&model) {
                    let part = self.part_fields(&message, window, cx);
                    self.parts.push(part);
                }
                self.load = Load::Ready(Box::new(model));
            }
            Err(error) => {
                self.load = Load::Failed(crate::daemon::host::failure_text(&error));
            }
        }
        cx.notify();
    }

    fn part_fields(
        &mut self,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PartFields {
        let (fields, subs) = MessageFields::new(
            message,
            window,
            cx,
            |this: &mut SplitView, news, window, cx| match news {
                FieldNews::Changed => {
                    this.error = None;
                    cx.notify();
                }
                FieldNews::SummaryEnter => {
                    if let Some(p) = this.parts.get(this.part_cursor()) {
                        p.fields.focus_description(window, cx);
                    }
                }
                FieldNews::Apply => this.apply(window, cx),
            },
        );
        PartFields {
            fields,
            _subs: subs,
        }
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
        self.parts.len()
    }

    /// The message of each new commit as typed (tests).
    pub fn messages(&self, cx: &App) -> Vec<String> {
        self.parts.iter().map(|p| p.fields.text(cx)).collect()
    }

    /// Types the message of new commit `k` (tests).
    pub fn set_message(
        &mut self,
        k: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = self.parts.get(k) {
            p.fields.set(text, window, cx);
        }
        self.error = None;
        cx.notify();
    }

    fn rows(&self) -> Vec<Row> {
        self.model().map(|m| m.rows()).unwrap_or_default()
    }

    /// The model with the typed messages in it (what validation and Apply read).
    fn synced(&self, cx: &App) -> Option<SplitModel> {
        let mut model = self.model()?.clone();
        for (k, p) in self.parts.iter().enumerate() {
            model.set_part_message(k, p.fields.text(cx));
        }
        Some(model)
    }

    /// Why Split is disabled, in the UI language.
    pub fn validation_text(&self, cx: &App) -> Option<String> {
        let model = self.synced(cx)?;
        model.validation().err().map(refusal_text)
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
        let last = self.rows().len().saturating_sub(1);
        if let Load::Ready(m) = &mut self.load {
            m.row_cursor = ix.min(last);
        }
        cx.notify();
    }

    fn step_row(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Load::Ready(m) = &mut self.load {
            m.move_cursor(delta, false);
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
        let part = self.part_fields("", window, cx);
        self.parts.push(part);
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
            Ok(()) => {
                if k < self.parts.len() {
                    self.parts.remove(k);
                }
                self.error = None;
            }
            Err(why) => self.error = Some(refusal_text(why)),
        }
        cx.notify();
    }

    /// Moves the selected new commit up (`-1`) or down (`1`); its changes go with it.
    pub fn move_part(&mut self, delta: isize, cx: &mut Context<Self>) {
        let k = self.part_cursor();
        if let Load::Ready(m) = &mut self.load {
            m.move_part(k, delta);
            let j = m.selected_part();
            if j != k {
                self.parts.swap(k, j);
            }
        }
        cx.notify();
    }

    pub fn select_part(&mut self, k: usize, cx: &mut Context<Self>) {
        let last = self.parts.len().saturating_sub(1);
        if let Load::Ready(m) = &mut self.load {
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
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Load::Ready(m) = &mut self.load else {
            return;
        };
        m.reset();
        // The shared reset keeps the sign box; this editor puts it back to the commit's default.
        m.set_sign(m.source.sign_default);
        let messages = messages_of(m);
        self.parts.clear();
        for message in messages {
            let part = self.part_fields(&message, window, cx);
            self.parts.push(part);
        }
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
        let Some(model) = self.synced(cx) else {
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
            SplitCmd::LineMode => self.toggle_line_mode(cx),
            SplitCmd::MoveUp => self.move_part(-1, cx),
            SplitCmd::MoveDown => self.move_part(1, cx),
            SplitCmd::Reset => self.reset(window, cx),
        }
    }

    /// The editor's own keys (digits, `n`, `s`, the arrows, Esc and the split chords). `true` when used.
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
        match ks.key.as_str() {
            "escape" => self.close(cx),
            "up" => self.step_row(-1, cx),
            "down" => self.step_row(1, cx),
            "n" => self.new_part_from_cursor(window, cx),
            "s" => self.toggle_sign(cx),
            "0" => self.assign_cursor(None, cx),
            d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
                self.assign_cursor(Some((d.as_bytes()[0] - b'1') as usize), cx)
            }
            _ => return false,
        }
        true
    }

    // ---- painting --------------------------------------------------------------------------------------

    fn row_label(&self, row: Row) -> String {
        let Some(m) = self.model() else {
            return String::new();
        };
        let files = &m.source.files;
        match row {
            Row::File(fi) => {
                let f = &files[fi];
                let note = match f.whole_only {
                    Some(reason) => format!("  ({})", whole_text(reason)),
                    None => String::new(),
                };
                format!("{}{note}", f.path.display())
            }
            Row::Hunk(fi, hi) => {
                let h = &files[fi].hunks[hi];
                format!(
                    "    @@ -{},{} +{},{} @@",
                    h.old_start, h.old_lines, h.new_start, h.new_lines
                )
            }
            Row::Line(fi, hi, li) => {
                let line = &files[fi].hunks[hi].lines[li as usize];
                let mark = match line.origin {
                    gitpoulpi_core::domain::LineOrigin::Add => '+',
                    gitpoulpi_core::domain::LineOrigin::Delete => '-',
                    gitpoulpi_core::domain::LineOrigin::Context => ' ',
                };
                format!("        {mark} {}", line.content.trim_end())
            }
        }
    }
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
            Load::Ready(model) => {
                let n = self.parts.len();
                let parts = v_flex()
                    .id("split-parts")
                    .gap_2()
                    .p_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t::PARTS_TITLE.get()),
                    )
                    .children(self.parts.iter().enumerate().map(|(k, p)| {
                        let on = k == self.part_cursor();
                        v_flex()
                            .id(("split-part", k))
                            .gap_1()
                            .p_2()
                            .rounded(zpx(3.0))
                            .border_1()
                            .border_color(if on { accent } else { border })
                            .on_click(cx.listener(move |this, _, _, cx| this.select_part(k, cx)))
                            .child(
                                h_flex()
                                    .gap_1()
                                    .items_center()
                                    .child(div().flex_1().text_sm().child(format!("{}", k + 1)))
                                    .child(
                                        chip(("split-up", k), "\u{2191}".into(), false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.select_part(k, cx);
                                                this.move_part(-1, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        chip(("split-down", k), "\u{2193}".into(), false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.select_part(k, cx);
                                                this.move_part(1, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        chip(("split-del", k), "\u{00D7}".into(), false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.remove_part(k, cx)
                                            }),
                                        ),
                                    ),
                            )
                            .child(p.fields.render(
                                msg::composer::SUMMARY.get().to_string(),
                                msg::composer::DESCRIPTION.get().to_string(),
                                cx,
                            ))
                    }))
                    .child(
                        chip(("split-new", 0), t::NEW_PART.get().to_string(), false).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.add_part(window, cx);
                            }),
                        ),
                    )
                    .child(
                        Checkbox::new("split-sign")
                            .label(t::SIGN.get())
                            .checked(model.sign)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_sign(cx))),
                    )
                    .when(!model.sign, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(t::SIGN_OFF_NOTE.get()),
                        )
                    });
                let rows = model.rows();
                let changes = v_flex()
                    .id("split-changes")
                    .gap_1()
                    .p_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t::CHANGES_TITLE.get()),
                    )
                    .children(rows.iter().copied().enumerate().map(|(ix, row)| {
                        let owner = model.row_owner(row);
                        let selected = ix == self.row_cursor();
                        let is_hunk = matches!(row, Row::Hunk(..));
                        h_flex()
                            .id(("split-row", ix))
                            .gap_1()
                            .items_center()
                            .flex_wrap()
                            .px_2()
                            .rounded(zpx(3.0))
                            .cursor_pointer()
                            .hover(move |d| d.bg(hover))
                            .when(selected, move |d| d.bg(sel))
                            .on_click(cx.listener(move |this, _, _, cx| this.select_row(ix, cx)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(zpx(160.0))
                                    .truncate()
                                    .text_sm()
                                    .child(self.row_label(row)),
                            )
                            .child(
                                chip(
                                    ("split-own-none", ix),
                                    t::COMBO_UNASSIGNED.get().to_string(),
                                    owner == Owner::Unassigned,
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.assign_row(ix, None, cx)
                                    }),
                                ),
                            )
                            .children((0..n).map(|k| {
                                chip(
                                    ("split-own", ix * 32 + k),
                                    format!("{}", k + 1),
                                    owner == Owner::Part(k),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.assign_row(ix, Some(k), cx),
                                ))
                            }))
                            .when(is_hunk, |d| {
                                d.child(
                                    chip(
                                        ("split-lines", ix),
                                        t::LINE_MODE.get().to_string(),
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.select_row(ix, cx);
                                            this.toggle_line_mode(cx);
                                        },
                                    )),
                                )
                            })
                    }));
                h_flex()
                    .id("split-body")
                    .items_start()
                    .flex_wrap()
                    .child(div().flex_1().min_w(zpx(320.0)).child(parts))
                    .child(div().flex_1().min_w(zpx(360.0)).child(changes))
                    .into_any_element()
            }
        };
        let ready = matches!(self.load, Load::Ready(_));
        let why = self.error.clone().or_else(|| self.validation_text(cx));
        let count = self.parts.len();
        let unassigned = self.synced(cx).map(|m| m.unassigned_count()).unwrap_or(0);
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
                        muted
                    })
                    .child(match (&why, unassigned) {
                        (Some(w), _) => w.clone(),
                        (None, 0) => String::new(),
                        (None, n) => t::unassigned_left(n as u64),
                    }),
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
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                // Keys typed into a message field are the field's.
                if this.focus.is_focused(window)
                    || ev.keystroke.modifiers.control
                    || ev.keystroke.modifiers.alt
                {
                    if this.own_key(ev, window, cx) {
                        cx.stop_propagation();
                    }
                } else if ev.keystroke.key == "escape" {
                    this.close(cx);
                    cx.stop_propagation();
                }
            }))
            .child(head)
            .child(
                div()
                    .id("split-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(foot)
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
