//! Painting the Flow dialog: the form of each kind, the preview, the steps of a run and the hook-trust
//! question, with the buttons of the phase. The rows and words are the terminal UI's (`flow/dialog.rs`):
//! the same labels, the same step marks, the same buttons.

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::zoom::zpx;
use gitpoulpi_app::flow::form::label_of;
use gitpoulpi_app::flow::hook_trust::{LineKind, Pick};
use gitpoulpi_core::workflow::Token;
use gitpoulpi_i18n::msg::flow as msg;
use gitpoulpi_i18n::msg::flow_hook_trust as trust_msg;
use gitpoulpi_link::flow::actions::StepKind;
use gitpoulpi_link::flow::dialog_model::{step_text, untrusted, StepState};
use gpui_kit::component::{
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::trust::Event;
use super::{FlowDialog, FlowKind, Phase, SPIN_AFTER};
use crate::theme::Skin;

/// One terminal cell, the unit of the terminal UI's offsets.
const CELL: f32 = 8.0;

/// The terminal UI's label column: 16 cells.
pub const LABEL_COLUMN: f32 = 16.0 * CELL;

fn text(s: impl Into<SharedString>) -> gpui_kit::Div {
    div().text_sm().child(s.into())
}

impl FlowDialog {
    fn label(skin: &Skin, s: &str) -> gpui_kit::Div {
        div()
            .text_xs()
            .text_color(skin.muted)
            .child(SharedString::from(s.to_string()))
    }

    /// A label in the column left of its field, as the terminal UI's 16-cell label column.
    fn side_label(skin: &Skin, s: &str) -> gpui_kit::Div {
        div()
            .flex_none()
            .w(zpx(LABEL_COLUMN))
            .text_sm()
            .text_color(skin.muted)
            .overflow_hidden()
            .whitespace_nowrap()
            .child(SharedString::from(s.to_string()))
    }

    /// One row of the form: the label beside its field.
    fn beside(skin: &Skin, label: &str, field: impl IntoElement) -> gpui_kit::Div {
        h_flex()
            .items_center()
            .child(Self::side_label(skin, label))
            .child(div().flex_1().min_w_0().child(field))
    }

    /// A branch name shown as a fixed value beside its label.
    fn value_row(skin: &Skin, label: &str, value: &str) -> gpui_kit::Div {
        Self::beside(skin, label, text(value.to_string()))
    }

    /// An exclusive choice: the terminal UI's dropdown. A band with the chosen value and a `▾` opens the
    /// list under it (the chosen row marked `✓`); a click on a row picks it and closes the list.
    #[allow(clippy::too_many_arguments)]
    fn choice_row(
        skin: &Skin,
        id: &'static str,
        label: &str,
        options: &[String],
        selected: usize,
        open: bool,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + Clone + 'static,
    ) -> gpui_kit::Div {
        let shown = options
            .get(selected)
            .cloned()
            .unwrap_or_else(|| msg::PICK_TARGET.get().to_string());
        let band = h_flex()
            .id(id)
            .debug_selector(move || format!("{id}-box"))
            .h(zpx(26.0))
            .px_2()
            .gap_2()
            .justify_between()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(if open { skin.accent } else { skin.border })
            .text_sm()
            .text_color(skin.text)
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(div().overflow_hidden().whitespace_nowrap().child(shown))
            .child(div().text_color(skin.muted).child("\u{25be}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_choice = if this.open_choice == Some(id) {
                    None
                } else {
                    Some(id)
                };
                cx.notify();
            }))
            .nav_spot();
        let mut col = v_flex().gap_1().child(Self::beside(skin, label, band));
        if open {
            let mut list = v_flex()
                .ml(zpx(LABEL_COLUMN))
                .border_1()
                .border_color(skin.border)
                .rounded(zpx(3.0));
            for (o, text_of) in options.iter().enumerate() {
                let pick = pick.clone();
                let mark = if o == selected { "\u{2713} " } else { "  " };
                list = list.child(
                    div()
                        .id((id, o))
                        .debug_selector(move || format!("{id}-{o}"))
                        .px_2()
                        .h(zpx(24.0))
                        .flex()
                        .items_center()
                        .text_sm()
                        .text_color(skin.text)
                        .when(o == selected, |d| d.bg(skin.hover))
                        .hover(|d| d.bg(skin.hover))
                        .cursor_pointer()
                        .child(format!("{mark}{text_of}"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_choice = None;
                            pick(this, o, window, cx);
                            cx.notify();
                        })),
                );
            }
            col = col.child(list);
        }
        col
    }

    /// The start point (or new parent): the terminal UI's combo that also takes a typed value. A band
    /// with the name and a `\u{25be}`; a click opens the list under it, with its search line.
    fn point_row(
        &self,
        skin: &Skin,
        label: &str,
        input: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let open = self.point_combo.is_some();
        let shown = input.read(cx).value().to_string();
        let probe = self.point_bounds.clone();
        let band = h_flex()
            .id("flow-point")
            .debug_selector(|| "flow-point-box".into())
            .relative()
            .h(zpx(26.0))
            .px_2()
            .gap_2()
            .justify_between()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(if open { skin.accent } else { skin.border })
            .text_sm()
            .text_color(skin.text)
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(div().overflow_hidden().whitespace_nowrap().child(shown))
            .child(
                div()
                    .debug_selector(|| "flow-point-arrow".into())
                    .text_color(skin.muted)
                    .child("\u{25be}"),
            )
            .child(
                gpui_kit::canvas(move |b, _, _| probe.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                if this.point_combo.is_some() {
                    this.close_point_combo(window, cx);
                } else {
                    this.open_point_combo(window, cx);
                }
            }))
            .nav_spot();
        Self::beside(skin, label, band)
    }

    fn form(&mut self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().gap_2();
        match self.kind {
            FlowKind::Start(_) => {
                let labels = self.topic_labels();
                body = body.child(Self::choice_row(
                    skin,
                    "flow-type",
                    msg::FIELD_TYPE.get(),
                    &labels,
                    self.topic,
                    self.open_choice == Some("flow-type"),
                    cx,
                    |this, i, window, cx| this.pick_topic(i, window, cx),
                ));
                if self.has_issue_picker() {
                    let issues: Vec<String> = self
                        .issues()
                        .iter()
                        .take(8)
                        .map(|(r, t)| format!("{r}  {t}"))
                        .collect();
                    let picked = self.picked_issue();
                    body = body.child(Self::choice_row(
                        skin,
                        "flow-issue",
                        msg::FIELD_ISSUE.get(),
                        &issues,
                        picked.unwrap_or(usize::MAX),
                        self.open_choice == Some("flow-issue"),
                        cx,
                        |this, i, window, cx| this.pick_issue(i, window, cx),
                    ));
                }
                for (i, input) in self.inputs.fields.iter().enumerate() {
                    let token = self.form.fields[i].token;
                    body = body.child(Self::beside(
                        skin,
                        label_of(token),
                        div().child(Input::new(input).cleanable(true)).nav_spot(),
                    ));
                }
                if let Some(point) = self.inputs.point.clone() {
                    body =
                        body.child(self.point_row(skin, msg::FIELD_START_FROM.get(), &point, cx));
                }
                body = body.child(
                    div()
                        .ml(zpx(LABEL_COLUMN))
                        .mb_2()
                        .child(
                            Checkbox::new("flow-publish")
                                .label(msg::PUBLISH.get())
                                .checked(self.publish)
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_publish(cx))),
                        )
                        .nav_spot(),
                );
                let (name, color) = match self.name() {
                    Ok(name) => (name, skin.success),
                    Err(why) => (why, skin.warning),
                };
                body = body
                    .child(
                        Self::beside(
                            skin,
                            msg::FIELD_NAME.get(),
                            div()
                                .id("flow-name")
                                .debug_selector(|| "flow-name".into())
                                .text_sm()
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .text_color(color)
                                .child(SharedString::from(name)),
                        )
                        .debug_selector(|| "flow-name-row".into())
                        .mb_2(),
                    )
                    .child(Self::label(skin, msg::TOKEN_HELP.get()));
            }
            FlowKind::Sync => {
                body = body
                    .child(Self::value_row(skin, msg::FIELD_BRANCH.get(), &self.branch).mb_2())
                    .child(
                        div()
                            .ml(zpx(LABEL_COLUMN))
                            .child(
                                Checkbox::new("flow-children")
                                    .label(msg::WITH_CHILDREN.get())
                                    .checked(self.with_children)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.toggle_children(cx)),
                                    ),
                            )
                            .nav_spot(),
                    );
            }
            FlowKind::Promote => {
                let options: Vec<String> = self.targets.iter().map(|(l, _)| l.clone()).collect();
                body = body.child(Self::choice_row(
                    skin,
                    "flow-target",
                    msg::FIELD_PROMOTE.get(),
                    &options,
                    self.target,
                    self.open_choice == Some("flow-target"),
                    cx,
                    |this, i, _, cx| this.pick_target(i, cx),
                ));
            }
            FlowKind::SetParent => {
                body =
                    body.child(Self::value_row(skin, msg::FIELD_BRANCH.get(), &self.branch).mb_2());
                if let Some(point) = self.inputs.point.clone() {
                    body = body.child(self.point_row(skin, msg::FIELD_PARENT.get(), &point, cx));
                }
            }
            FlowKind::Finish if self.finish_asks => {
                let options: Vec<String> = self.targets.iter().map(|(l, _)| l.clone()).collect();
                body = body
                    .child(Self::value_row(skin, msg::FIELD_BRANCH.get(), &self.branch).mb_2())
                    .child(Self::choice_row(
                        skin,
                        "flow-target",
                        msg::FIELD_FINISH_BY.get(),
                        &options,
                        self.target,
                        self.open_choice == Some("flow-target"),
                        cx,
                        |this, i, _, cx| this.pick_target(i, cx),
                    ));
            }
            FlowKind::Finish | FlowKind::Resume => {}
        }
        body.into_any_element()
    }

    /// The issue whose reference the `{issue}` or `{issue_key}` field holds, among the listed ones.
    fn picked_issue(&self) -> Option<usize> {
        let held = |t: Token| self.form.value(t).trim().to_string();
        let (issue, key) = (held(Token::Issue), held(Token::IssueKey));
        self.issues().iter().take(8).position(|(r, _)| {
            let digits: String = r
                .trim_start_matches('#')
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            (!issue.is_empty() && digits == issue) || (!key.is_empty() && *r == key)
        })
    }

    fn preview_body(&mut self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Phase::Preview(preview) = &self.phase else {
            return div().into_any_element();
        };
        // The terminal UI's columns: headings at the left edge, the steps and the notes one cell in, the
        // hook commands three.
        let cell = zpx(CELL);
        let mut body = v_flex().gap_1();
        for why in &preview.blockers {
            body = body.child(text(why.clone()).id("flow-blocker").text_color(skin.danger));
        }
        if !preview.steps.is_empty() {
            body = body.child(
                text(msg::STEPS_HEADING.get())
                    .debug_selector(|| "flow-steps-heading".into())
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.accent),
            );
        }
        for (i, step) in preview.steps.iter().enumerate() {
            body = body.child(
                self.step_line(skin, i, step)
                    .ml(cell)
                    .debug_selector(move || format!("flow-step-{i}")),
            );
        }
        if !preview.irreversible.is_empty() {
            body = body.child(
                text(msg::IRREVERSIBLE_HEADING.get())
                    .mt_2()
                    .ml(cell)
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.warning),
            );
            for line in &preview.irreversible {
                body = body.child(text(format!("! {line}")).ml(cell).text_color(skin.warning));
            }
        }
        for line in &preview.warnings {
            body = body.child(text(line.clone()).ml(cell).text_color(skin.muted));
        }
        if !preview.hooks.is_empty() {
            body = body.child(
                text(msg::HOOKS_WARNING.get())
                    .mt_2()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.warning),
            );
            for hook in &preview.hooks {
                body = body.child(text(format!("$ {hook}")).ml(cell * 3.0));
            }
            if untrusted(preview) {
                body = body.child(
                    text(trust_msg::UNTRUSTED_NOTE.get())
                        .ml(cell)
                        .text_color(skin.muted),
                );
            } else {
                body = body.child(
                    div()
                        .ml(cell)
                        .child(
                            Checkbox::new("flow-hooks")
                                .label(msg::RUN_HOOKS.get())
                                .checked(self.run_hooks)
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_hooks(cx))),
                        )
                        .nav_spot(),
                );
            }
        }
        body.into_any_element()
    }

    fn step_line(
        &self,
        skin: &Skin,
        index: usize,
        step: &gitpoulpi_link::flow::actions::FlowStep,
    ) -> gpui_kit::Div {
        let (line, kind) = step_text(index, step);
        let color = match kind {
            StepKind::Normal => skin.text,
            StepKind::Hook => skin.muted,
            StepKind::Destructive => skin.warning,
        };
        text(line)
            .text_color(color)
            .when(kind == StepKind::Destructive, |d| {
                d.font_weight(gpui_kit::FontWeight::BOLD)
            })
    }

    fn steps_body(&self, skin: &Skin, failure: Option<(&str, &str)>) -> AnyElement {
        let run = match &self.phase {
            Phase::Running(r) | Phase::Done(r) | Phase::Stopped { run: r, .. } => r,
            _ => return div().into_any_element(),
        };
        let mut body = v_flex().gap_1();
        for (i, step) in run.progress.steps.iter().enumerate() {
            let (mark, color) = match run
                .progress
                .state
                .get(i)
                .copied()
                .unwrap_or(StepState::Pending)
            {
                StepState::Pending => ("[ ]", skin.muted),
                StepState::Running(_) => ("[>]", skin.accent),
                StepState::Done => ("[x]", skin.success),
                StepState::Failed => ("[!]", skin.danger),
            };
            let style = match step.kind {
                StepKind::Destructive => skin.warning,
                _ => skin.text,
            };
            body = body.child(
                h_flex()
                    .gap_2()
                    .child(text(mark).text_color(color))
                    .child(text(step.text.clone()).text_color(style)),
            );
        }
        if let Some((message, help)) = failure {
            body = body.child(
                text(message.to_string())
                    .id("flow-failure")
                    .mt_2()
                    .text_color(skin.danger),
            );
            if !help.is_empty() {
                body = body.child(text(help.to_string()).text_color(skin.muted));
            }
        }
        body.into_any_element()
    }

    /// The question about the committed hooks: the commands verbatim in a scroll pane and the two answers.
    fn trust_body(&mut self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(ui) = &self.trust else {
            return div().into_any_element();
        };
        let mut lines = v_flex().gap_0();
        for (kind, line) in ui.pane.lines() {
            let line = SharedString::from(line.clone());
            lines = lines.child(match kind {
                LineKind::Heading => div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.accent)
                    .child(line),
                LineKind::Phase => div().text_sm().text_color(skin.muted).child(line),
                LineKind::Command => div()
                    .text_sm()
                    .pl_3()
                    .font_family(crate::fonts::MONO_FAMILY)
                    .text_color(skin.text)
                    .child(line),
                LineKind::Blank => div().h(zpx(8.0)),
            });
        }
        // The terminal UI (`hook_trust.rs`): a changed hook first gets its heading on its own line, bold in
        // the warning colour; the question itself is plain.
        let changed = ui.pane.changed.then(|| {
            crate::weight::set(
                text(trust_msg::HEADING_CHANGED.get()),
                "flow-trust-changed",
                true,
            )
            .text_color(skin.warning)
        });
        let cursor = ui.pane.cursor();
        let waiting = ui.pending.is_some();
        let answer = |id: &'static str, n: usize, label: &str, pick: Pick| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .w_full()
                .h(zpx(24.0))
                .flex()
                .items_center()
                .text_sm()
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                // The terminal UI's answer rows: "> 1. label" on the selected one, in the accent and bold.
                .map(|d| {
                    if cursor == Some(n - 1) {
                        d.bg(skin.selection)
                            .text_color(skin.accent)
                            .font_weight(gpui_kit::FontWeight::BOLD)
                    } else {
                        d.text_color(skin.text)
                    }
                })
                .child(SharedString::from(format!(
                    "{}{n}. {label}",
                    if cursor == Some(n - 1) { "> " } else { "  " }
                )))
                .nav_spot()
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !waiting {
                        this.hook_trust_pick(pick, window, cx);
                    }
                }))
        };
        v_flex()
            .gap_2()
            .children(changed)
            .child(crate::weight::set(
                text(trust_msg::QUESTION.get()),
                "flow-trust-question",
                false,
            ))
            .child(
                div()
                    .id("flow-trust-pane")
                    .max_h(zpx(220.0))
                    .p_2()
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(3.0))
                    .overflow_y_scroll()
                    .track_scroll(&ui.pane.scroll)
                    .child(lines),
            )
            // One answer per row, as the terminal UI lists them.
            .child(
                v_flex()
                    .child(answer(
                        "flow-trust",
                        1,
                        trust_msg::ANSWER_TRUST.get(),
                        Pick::Trust,
                    ))
                    .child(answer(
                        "flow-skip",
                        2,
                        trust_msg::ANSWER_SKIP.get(),
                        Pick::Skip,
                    )),
            )
            .child(text(trust_msg::HINT.get()).text_color(skin.muted))
            .when(waiting, |d| {
                d.child(text(trust_msg::TRUSTING.get()).text_color(skin.muted))
            })
            .into_any_element()
    }

    pub(super) fn primary_label(&self) -> Option<&'static str> {
        match &self.phase {
            Phase::Form => Some(msg::BTN_PREVIEW.get()),
            Phase::Previewing { .. } | Phase::Running(_) => None,
            Phase::Preview(_) if self.trust.is_some() => None,
            Phase::Preview(p) => p.blockers.is_empty().then(|| match self.kind {
                FlowKind::Start(_) => msg::BTN_START.get(),
                FlowKind::Finish => msg::BTN_FINISH.get(),
                FlowKind::Sync => msg::BTN_SYNC.get(),
                FlowKind::Promote => msg::BTN_PROMOTE.get(),
                FlowKind::SetParent => msg::BTN_SET_PARENT.get(),
                FlowKind::Resume => msg::BTN_CONTINUE.get(),
            }),
            Phase::Stopped { conflict, .. } => conflict.then(|| msg::BTN_CONTINUE.get()),
            Phase::Done(_) => None,
        }
    }

    pub(super) fn secondary_label(&self) -> Option<&'static str> {
        match &self.phase {
            Phase::Form | Phase::Previewing { .. } => {
                Some(gitpoulpi_i18n::msg::dialog::CANCEL.get())
            }
            Phase::Preview(_) if self.trust.is_some() => {
                Some(gitpoulpi_i18n::msg::dialog::CANCEL.get())
            }
            Phase::Preview(_) if self.has_form() => Some(msg::BTN_BACK.get()),
            Phase::Preview(_) => Some(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
            Phase::Running(_) => None,
            Phase::Stopped { .. } | Phase::Done(_) => Some(msg::BTN_CLOSE.get()),
        }
    }

    /// The keys of the phases that have no text field: Enter (the main button), Escape (the second),
    /// `a` (Abort after a conflict) and the hook-trust question's own.
    fn on_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(ui) = &mut self.trust {
            if ui.pending.is_some() {
                return true;
            }
            return match ui.pane.on_key(key) {
                Event::Cancel => {
                    self.secondary(window, cx);
                    true
                }
                Event::Pick(pick) => {
                    self.hook_trust_pick(pick, window, cx);
                    true
                }
                Event::Handled => {
                    cx.notify();
                    true
                }
                Event::Ignored => false,
            };
        }
        match key {
            "escape" => {
                self.secondary(window, cx);
                true
            }
            "enter" if !matches!(self.phase, Phase::Form) => {
                self.primary(window, cx);
                true
            }
            "a" if self.is_conflict() => {
                self.abort(window, cx);
                true
            }
            _ => false,
        }
    }
}

impl Render for FlowDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let waited = self.entered.elapsed() >= SPIN_AFTER;
        let body: AnyElement = match &self.phase {
            Phase::Form => self.form(&skin, cx),
            Phase::Previewing { .. } => text(if waited { msg::READING_PLAN.get() } else { "" })
                .text_color(skin.muted)
                .into_any_element(),
            Phase::Preview(_) if self.trust.is_some() => self.trust_body(&skin, cx),
            Phase::Preview(_) => self.preview_body(&skin, cx),
            Phase::Running(_) | Phase::Done(_) => self.steps_body(&skin, None),
            Phase::Stopped {
                message, conflict, ..
            } => {
                let help = if *conflict {
                    msg::CONFLICT_HELP.get()
                } else {
                    ""
                };
                self.steps_body(&skin, Some((message, help)))
            }
        };
        let shown: Option<(String, gpui_kit::Hsla)> = match &self.message {
            Some(m) => Some((m.clone(), skin.danger)),
            None if matches!(self.phase, Phase::Done(_)) => {
                Some((msg::DONE.get().to_string(), skin.success))
            }
            None => None,
        };
        let button = |id: &'static str, label: &str, primary: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .when(primary, |d| crate::theme::primary_button(d, &skin))
                .child(SharedString::from(label.to_string()))
        };
        let mut buttons = h_flex().gap_2().justify_end();
        // The terminal UI's order, left to right: the main button, Abort, then the second one.
        if let Some(label) = self.primary_label() {
            buttons = buttons.child(
                button("flow-primary", label, true)
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| this.primary(window, cx))),
            );
        }
        if self.is_conflict() {
            buttons = buttons.child(
                button("flow-abort", msg::BTN_ABORT.get(), false)
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| this.abort(window, cx))),
            );
        }
        if let Some(label) = self.secondary_label() {
            buttons = buttons.child(
                button("flow-secondary", label, false)
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| this.secondary(window, cx))),
            );
        }
        let body_scroll = div()
            .id("flow-body")
            .max_h(zpx(420.0))
            .overflow_y_scroll()
            .child(body);
        v_flex()
            .key_context("GpFlow")
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let ks = &ev.keystroke;
                    if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                        return;
                    }
                    // A text field has the keys of its own: only Escape reaches the dialog from there.
                    let in_form = matches!(this.phase, Phase::Form);
                    if in_form && ks.key != "escape" {
                        return;
                    }
                    if this.on_key(&ks.key, window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(SharedString::from(self.title())),
            )
            .child(body_scroll)
            .when_some(shown, |d, (text_, color)| {
                d.child(
                    div()
                        .id("flow-message")
                        .text_sm()
                        .text_color(color)
                        .child(SharedString::from(text_)),
                )
            })
            .child(buttons)
            .children(
                self.point_combo
                    .as_ref()
                    .map(|o| crate::combo_popup::overlay_in_dialog(&o.view, window, cx)),
            )
    }
}
