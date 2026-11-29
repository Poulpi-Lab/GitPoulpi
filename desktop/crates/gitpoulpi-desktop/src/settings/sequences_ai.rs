//! "Create with AI" and "Edit with AI" of the Sequences page: the user writes what the sequence must do
//! (or how to change the selected one), the AI proposes, the user reads and validates.
//!
//! **The AI only proposes.** The form asks for the description and for the "send context" box (off by
//! default: only the description goes, plus the remote names, AI profile ids and Open in labels when the
//! box is ticked). "What is sent" is the gate every AI request goes through (`crate::ai::gates`): the
//! exact request is shown and nothing leaves before Send. The answer is `gitpoulpi_link::ai_data`'s plain
//! `SeqDraftAnswer`; it is shown as a proposal (with a diff against the current sequence in Edit mode,
//! what was left out and why, the notes and a suggested shortcut checked against the live keymap, never
//! bound). Nothing is written before **Accept** (or **Edit before saving**), which is one write like any
//! other edit of the page, and nothing is ever run.

use gitpoulpi_app::keymap::KeyChord;
use gitpoulpi_config::sequences::{self as seqs, PauseMode, SequenceDef, StepSpec};
use gitpoulpi_i18n::msg::sequence_ai as ai;
use gitpoulpi_i18n::msg::settings_sequences as t;
use gitpoulpi_link::ai_data::{SeqDraftAnswer, SeqDraftRequest};
use gitpoulpi_link::ai_request::{AiAnswer, AiOutcome, AiRequest};
use gpui_kit::{Context, Window};

use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};
use crate::strings;

/// What happened to one step of the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDiff {
    /// Kept as it is: (old index, new index).
    Same(usize, usize),
    /// The same command with another pause or other options.
    Changed(usize, usize),
    Added(usize),
    Removed(usize),
}

/// Steps are matched by their command (a longest common subsequence), so an inserted step does not make
/// every later one look changed; a matched pair is `Same` or `Changed` by its pause and options.
pub fn diff_steps(old: &[StepSpec], new: &[StepSpec]) -> Vec<StepDiff> {
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i].run == new[j].run {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old[i].run == new[j].run && lcs[i][j] == lcs[i + 1][j + 1] + 1 {
            out.push(if old[i] == new[j] {
                StepDiff::Same(i, j)
            } else {
                StepDiff::Changed(i, j)
            });
            i += 1;
            j += 1;
        } else if i < n && (j >= m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.push(StepDiff::Removed(i));
            i += 1;
        } else {
            out.push(StepDiff::Added(j));
            j += 1;
        }
    }
    out
}

fn pause_text(mode: PauseMode) -> &'static str {
    match mode {
        PauseMode::Default => t::PAUSE_DEFAULT.get(),
        PauseMode::Always => t::PAUSE_ALWAYS.get(),
        PauseMode::Never => t::PAUSE_NEVER.get(),
    }
}

/// A step's pause and options as one line, without its name; empty when they are all at their defaults.
fn step_details(step: &StepSpec) -> String {
    let mut parts = Vec::new();
    if step.pause != PauseMode::Default {
        parts.push(format!("{}: {}", t::PAUSE.get(), pause_text(step.pause)));
    }
    for (key, value) in &step.options {
        let shown = match value {
            toml::Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        parts.push(format!("{key}: {shown}"));
    }
    parts.join(", ")
}

fn step_line(step: &StepSpec) -> String {
    let label = crate::sequence_run::resolve(&step.run).1;
    let details = step_details(step);
    if details.is_empty() {
        label
    } else {
        format!("{label}  ({details})")
    }
}

/// What the dialog shows and whether the proposal can be accepted.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub def: SequenceDef,
    pub lines: Vec<String>,
    /// Why Accept is not possible, when it is not.
    pub blocker: Option<String>,
}

/// The proposal of `answer` against the sequence it edits (`None`: a new one).
pub fn proposal(edit: Option<&SequenceDef>, answer: SeqDraftAnswer) -> Proposal {
    let mut def = answer.def;
    if def.name.trim().is_empty() {
        def.name = def.id.clone();
    }
    let mut lines: Vec<String> = Vec::new();
    let delta = edit.map(|old| diff_steps(&old.steps, &def.steps));
    let no_change = edit.is_some_and(|old| {
        old.name == def.name
            && old.description.clone().unwrap_or_default()
                == def.description.clone().unwrap_or_default()
            && delta
                .as_ref()
                .is_some_and(|d| d.iter().all(|s| matches!(s, StepDiff::Same(..))))
    });
    match (edit, &delta) {
        (Some(old), Some(delta)) => diff_lines(old, &def, delta, no_change, &mut lines),
        _ => new_lines(&def, &mut lines),
    }
    if !answer.problems.is_empty() {
        lines.push(String::new());
        lines.push(ai::RES_LEFT_OUT.get().to_string());
        for p in &answer.problems {
            lines.push(if p.position == 0 {
                ai::res_left_item(&p.what, &p.reason)
            } else {
                ai::res_left_step(p.position as u64, &p.what, &p.reason)
            });
        }
    }
    if !answer.notes.is_empty() {
        lines.push(String::new());
        lines.push(ai::RES_NOTES.get().to_string());
        lines.extend(answer.notes.iter().cloned());
    }
    if let Some(key) = &answer.suggested_shortcut {
        lines.push(String::new());
        lines.push(ai::res_shortcut(key));
        lines.push(shortcut_note(key));
    }
    let blocker = if def.steps.is_empty() {
        Some(ai::RES_NO_STEPS.get().to_string())
    } else if let Some(p) = seqs::validate(&def).into_iter().next() {
        Some(p.reason)
    } else if no_change {
        Some(ai::RES_NO_CHANGE.get().to_string())
    } else {
        None
    };
    Proposal {
        def,
        lines,
        blocker,
    }
}

/// What the live keymap says about a suggested key. It is never bound.
fn shortcut_note(key: &str) -> String {
    let Ok(chord) = KeyChord::parse(key) else {
        return ai::RES_SHORTCUT_UNUSABLE.get().to_string();
    };
    match gitpoulpi_app::keymap::current()
        .global_holders(chord)
        .first()
    {
        Some(label) => ai::res_shortcut_taken(label),
        None => ai::RES_SHORTCUT_FREE.get().to_string(),
    }
}

fn new_lines(def: &SequenceDef, lines: &mut Vec<String>) {
    lines.push(format!("{}: {}", t::NAME.get(), def.name));
    lines.push(format!("{}: {}", t::ID.get(), def.id));
    if let Some(d) = def.description.as_ref().filter(|d| !d.is_empty()) {
        lines.push(format!("{}: {d}", t::DESCRIPTION.get()));
    }
    lines.push(String::new());
    lines.push(ai::res_steps(def.steps.len() as u64));
    for (i, step) in def.steps.iter().enumerate() {
        lines.push(format!("{}. {}", i + 1, step_line(step)));
    }
}

fn diff_lines(
    old: &SequenceDef,
    new: &SequenceDef,
    delta: &[StepDiff],
    no_change: bool,
    lines: &mut Vec<String>,
) {
    lines.push(ai::RES_LEGEND.get().to_string());
    if no_change {
        lines.push(ai::RES_NO_CHANGE.get().to_string());
    }
    let shown = |s: &str| {
        if s.is_empty() {
            ai::RES_NONE.get().to_string()
        } else {
            s.to_string()
        }
    };
    if old.name != new.name {
        lines.push(format!(
            "~ {}",
            ai::res_field_changed(t::NAME.get(), shown(&old.name), shown(&new.name))
        ));
    }
    let text = |d: &SequenceDef| d.description.clone().unwrap_or_default();
    if text(old) != text(new) {
        lines.push(format!(
            "~ {}",
            ai::res_field_changed(t::DESCRIPTION.get(), shown(&text(old)), shown(&text(new)))
        ));
    }
    lines.push(String::new());
    lines.push(ai::res_steps(new.steps.len() as u64));
    let defaults = |s: String| {
        if s.is_empty() {
            ai::RES_DEFAULTS.get().to_string()
        } else {
            s
        }
    };
    for s in delta {
        lines.push(match *s {
            StepDiff::Same(_, j) => format!("  {}. {}", j + 1, step_line(&new.steps[j])),
            StepDiff::Added(j) => format!("+ {}. {}", j + 1, step_line(&new.steps[j])),
            StepDiff::Removed(i) => format!("- {}", step_line(&old.steps[i])),
            StepDiff::Changed(i, j) => format!(
                "~ {}. {}: {} -> {}",
                j + 1,
                crate::sequence_run::resolve(&new.steps[j].run).1,
                defaults(step_details(&old.steps[i])),
                defaults(step_details(&new.steps[j])),
            ),
        });
    }
}

impl SettingsView {
    /// `Sequence: Create with AI...`: the request form.
    pub fn sequence_ai_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sequence_ai_open(None, window, cx);
    }

    /// "Edit with AI" on the selected sequence.
    pub(super) fn sequence_ai_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cur) = self.seq_cur(cx) else { return };
        self.sequence_ai_open(Some(cur), window, cx);
    }

    fn sequence_ai_open(
        &mut self,
        edit: Option<SequenceDef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !crate::ai::enabled() {
            return self.say(Notice::error(ai::DLG_OFF.get()), cx);
        }
        if crate::ai::running() {
            return self.say(Notice::error(ai::DLG_BUSY.get()), cx);
        }
        // A request runs for a repository (its profile override, its remotes).
        if crate::app::workspace_of(cx).is_none() {
            return self.say(Notice::error(strings::OPEN_A_REPOSITORY_FIRST), cx);
        }
        let (title, label, example) = match &edit {
            Some(def) => (
                ai::DLG_TITLE_EDIT.get().to_string(),
                ai::dlg_label_edit(&def.name),
                ai::DLG_EXAMPLE_EDIT.get().to_string(),
            ),
            None => (
                ai::DLG_TITLE_CREATE.get().to_string(),
                ai::DLG_LABEL_CREATE.get().to_string(),
                ai::DLG_EXAMPLE_CREATE.get().to_string(),
            ),
        };
        let spec = FormSpec {
            title: format!("{} {title}", crate::ai::SPARK),
            intro: vec![
                ai::DLG_CONTEXT_OFF.get().to_string(),
                ai::DLG_FOOTER.get().to_string(),
            ],
            fields: vec![
                Field::area(label, example, ""),
                Field::check(ai::DLG_CONTEXT.get(), false),
            ],
            submit: ai::DLG_SEND.get().to_string(),
            cancel: ai::DLG_CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |v| {
                if v.text(0).trim().is_empty() {
                    Err(ai::DLG_NEED_TEXT.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, window, cx| {
                let (description, context) = (v.text(0).trim().to_string(), v.check(1));
                let edit = edit.clone();
                let _ = me.update(cx, |this, cx| {
                    this.sequence_ai_send(description, context, edit, window, cx)
                });
            },
        );
    }

    /// The request of what the form said. Nothing leaves before the "What is sent" question is answered.
    fn sequence_ai_send(
        &mut self,
        description: String,
        context: bool,
        edit: Option<SequenceDef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = crate::app::workspace_of(cx) else {
            return;
        };
        let backend = ws.read(cx).backend().clone();
        let config = self.seq_config(cx);
        let (ai_profiles, open_in_labels, remotes) = if context {
            (
                config.ai.profiles.iter().map(|p| p.id.clone()).collect(),
                config
                    .ui
                    .open_in
                    .iter()
                    .flatten()
                    .map(|e| e.label.clone())
                    .collect(),
                self.extras
                    .repo
                    .as_ref()
                    .map(|s| s.remotes.clone())
                    .unwrap_or_default(),
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        let request = SeqDraftRequest {
            description,
            edit: edit.clone(),
            taken_ids: self.seq_entries(cx).iter().map(|d| d.id.clone()).collect(),
            context,
            remotes,
            ai_profiles,
            open_in_labels,
        };
        let me = cx.entity().downgrade();
        let started = crate::ai::start(
            AiRequest::SequenceDraft(Box::new(request)),
            &backend,
            window,
            cx,
            move |outcome, window, cx| match me.upgrade() {
                Some(view) => view.update(cx, |this, cx| {
                    this.sequence_ai_answer(edit, outcome, window, cx)
                }),
                None => crate::commands::status::set(cx, ai::DLG_CLOSED.get()),
            },
        );
        match started {
            Ok(line) => self.say(Notice::info(line), cx),
            Err(why) => self.say(Notice::error(why), cx),
        }
    }

    fn sequence_ai_answer(
        &mut self,
        edit: Option<SequenceDef>,
        outcome: AiOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            AiOutcome::Done(_, Ok(AiAnswer::SequenceDraft(answer))) => {
                self.sequence_ai_show(edit, *answer, window, cx)
            }
            AiOutcome::Done(_, Err(why)) => self.say(Notice::error(why), cx),
            AiOutcome::Canceled(_) => self.say(
                Notice::info(gitpoulpi_i18n::msg::window::AI_CANCELED.get()),
                cx,
            ),
            AiOutcome::Done(..) => {}
        }
    }

    /// The proposal: Accept, Edit before saving, Reject. A proposal that cannot be accepted says why and
    /// only offers Reject.
    fn sequence_ai_show(
        &mut self,
        edit: Option<SequenceDef>,
        answer: SeqDraftAnswer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let proposal = proposal(edit.as_ref(), answer);
        let title = if edit.is_some() {
            ai::RES_TITLE_EDIT.get()
        } else {
            ai::RES_TITLE_CREATE.get()
        };
        let mut lines = proposal.lines.clone();
        if let Some(why) = &proposal.blocker {
            lines.push(String::new());
            lines.push(ai::res_blocked(why));
        }
        lines.push(String::new());
        lines.push(ai::DLG_FOOTER.get().to_string());
        let blocked = proposal.blocker.is_some();
        let choices = if blocked {
            vec![Choice::new(ai::BTN_REJECT.get())]
        } else {
            vec![
                Choice::new(ai::BTN_ACCEPT.get()),
                Choice::new(ai::BTN_EDIT_FIRST.get()),
                Choice::new(ai::BTN_REJECT.get()),
            ]
        };
        let me = cx.entity().downgrade();
        let def = proposal.def;
        dialogs::open(
            window,
            cx,
            Spec {
                title: format!("{} {title}", crate::ai::SPARK),
                lines,
                choices,
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if blocked || ix > 1 {
                    return;
                }
                let _ = me.update(cx, |this, cx| {
                    this.sequence_ai_accept(edit, def, ix == 1, cx)
                });
            },
            || {},
        );
    }

    /// Accept (and, with `tweak`, open the steps to tweak): one write, then the list selects it.
    fn sequence_ai_accept(
        &mut self,
        edit: Option<SequenceDef>,
        def: SequenceDef,
        tweak: bool,
        cx: &mut Context<Self>,
    ) {
        let name = def.name.clone();
        let result = self.seq_commit(edit.as_ref(), def, cx);
        match result {
            Ok(()) => {
                if tweak {
                    self.extras.seq.in_steps = true;
                    self.extras.seq.step = 0;
                    self.rebuild(cx);
                }
                let said = if edit.is_some() {
                    ai::accepted_edit(&name)
                } else {
                    ai::accepted_create(&name)
                };
                self.say(Notice::info(said), cx);
            }
            Err(why) => self.say(Notice::error(ai::res_blocked(&why)), cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(steps: &[&str]) -> SequenceDef {
        let mut d = gitpoulpi_app::sequences::test_def("x");
        d.steps = steps.iter().map(|s| StepSpec::new(s)).collect();
        d
    }

    #[test]
    fn an_inserted_step_does_not_make_the_later_ones_look_changed() {
        let old = def(&["stage_all", "push"]);
        let new = def(&["stage_all", "commit", "push"]);
        assert_eq!(
            diff_steps(&old.steps, &new.steps),
            vec![
                StepDiff::Same(0, 0),
                StepDiff::Added(1),
                StepDiff::Same(1, 2)
            ]
        );
    }

    #[test]
    fn a_pause_change_is_a_changed_step() {
        let old = def(&["push"]);
        let mut new = def(&["push"]);
        new.steps[0].pause = PauseMode::Always;
        assert_eq!(
            diff_steps(&old.steps, &new.steps),
            vec![StepDiff::Changed(0, 0)]
        );
    }
}
