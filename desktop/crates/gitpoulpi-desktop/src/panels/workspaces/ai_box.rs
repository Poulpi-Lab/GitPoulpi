//! The workspace form's "AI instructions" popup (the terminal UI's `workspace_ui::ai_box`): what the AI is
//! told in every repository of the workspace, for every action or for one, and how it combines with the
//! global instructions. One text area switched by the "For" list between the "every action" text and each
//! action's, the "Combine" list, Cancel and Apply. An empty text means "nothing here". It is the shared
//! form dialog, so the lists, the text area and the buttons are the ones every other form has.

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_config::{AiAction, RepoAiInstructions, RepoInstructionsMode, WorkspaceAi};
use gitpoulpi_i18n::msg::workspace_ai as m;
use gpui_kit::{App, Window};

use crate::form_dialog::{self, ComboOption, Field, FormSpec, FormView, Values};

/// The field indexes.
const SCOPE: usize = 0;
const MODE: usize = 1;
const TEXT: usize = 2;

/// The actions the "For" list offers, in the registry's order.
fn actions() -> Vec<(&'static str, &'static str)> {
    #[cfg(feature = "ai")]
    {
        AiAction::ALL
            .iter()
            .map(|a| (a.key(), gitpoulpi_link::ai_request::action_label(*a)))
            .collect()
    }
    #[cfg(not(feature = "ai"))]
    {
        let _ = AiAction::ALL;
        Vec::new()
    }
}

fn mode_value(mode: RepoInstructionsMode) -> &'static str {
    match mode {
        RepoInstructionsMode::Add => "add",
        RepoInstructionsMode::Replace => "replace",
    }
}

fn mode_label(mode: RepoInstructionsMode) -> &'static str {
    match mode {
        RepoInstructionsMode::Add => m::MODE_ADD.get(),
        RepoInstructionsMode::Replace => m::MODE_REPLACE.get(),
    }
}

/// The whole set being edited and the scope whose text is on screen (`""`: every action).
struct State {
    draft: WorkspaceAi,
    current: String,
}

impl State {
    fn entry(&self, key: &str) -> RepoAiInstructions {
        if key.is_empty() {
            self.draft.general.clone()
        } else {
            self.draft.actions.get(key).cloned().unwrap_or_default()
        }
    }

    /// Writes the text and mode on screen into the draft (an action with no text is removed).
    fn commit(&mut self, v: &Values) {
        let entry = RepoAiInstructions {
            text: v.text(TEXT).to_string(),
            mode: if v.text(MODE) == "replace" {
                RepoInstructionsMode::Replace
            } else {
                RepoInstructionsMode::Add
            },
        };
        if self.current.is_empty() {
            self.draft.general = entry;
        } else if entry.text.is_empty() {
            self.draft.actions.remove(&self.current);
        } else {
            self.draft.actions.insert(self.current.clone(), entry);
        }
    }
}

/// The popup over the workspace form. `on_apply` gets the whole set once Apply is chosen.
pub fn open(
    ai: WorkspaceAi,
    window: &mut Window,
    cx: &mut App,
    on_apply: impl FnOnce(WorkspaceAi, &mut Window, &mut App) + 'static,
) -> gpui_kit::Entity<FormView> {
    let state = Rc::new(RefCell::new(State {
        draft: ai,
        current: String::new(),
    }));
    let first = state.borrow().entry("");
    let mut scopes = vec![ComboOption::new(m::SCOPE_ALL.get(), "")];
    scopes.extend(
        actions()
            .into_iter()
            .map(|(key, name)| ComboOption::new(name, key)),
    );
    let modes = vec![
        ComboOption::new(m::MODE_ADD.get(), mode_value(RepoInstructionsMode::Add)),
        ComboOption::new(
            m::MODE_REPLACE.get(),
            mode_value(RepoInstructionsMode::Replace),
        ),
    ];
    let spec = FormSpec {
        title: m::BOX_TITLE.get().to_string(),
        intro: vec![format!(
            "{} {}",
            crate::agent_view::SPARK,
            m::BOX_HELP.get()
        )],
        fields: vec![
            Field::combo(m::SCOPE.get(), "", scopes, "", false),
            Field::combo(m::MODE.get(), "", modes, mode_value(first.mode), false),
            Field::area("", m::PLACEHOLDER, &first.text),
        ],
        submit: m::APPLY.get().to_string(),
        cancel: m::CANCEL.get().to_string(),
    };
    let on_submit = {
        let state = state.clone();
        move |values: Values, window: &mut Window, cx: &mut App| {
            let ai = {
                let mut st = state.borrow_mut();
                st.commit(&values);
                st.draft.clone()
            };
            on_apply(ai, window, cx);
        }
    };
    let form = form_dialog::open(window, cx, spec, |_| Ok(()), on_submit);
    let weak = form.downgrade();
    form.update(cx, |f, cx| {
        // The terminal UI's twelve-wide label column left of For and Mode.
        f.set_beside_only(vec![SCOPE, MODE], 12, cx);
        f.set_on_edit(Rc::new(move |ix, window, cx| {
            if ix != SCOPE {
                return;
            }
            let Some(form) = weak.upgrade() else {
                return;
            };
            // The "For" list moved: keep what was typed, show the other scope's text and mode.
            let values = form.read(cx).values(cx);
            let wanted = values.text(SCOPE).to_string();
            let entry = {
                let mut st = state.borrow_mut();
                if wanted == st.current {
                    return;
                }
                st.commit(&values);
                st.current = wanted.clone();
                st.entry(&wanted)
            };
            form.update(cx, |f, cx| {
                f.set_combo_text(MODE, mode_label(entry.mode), window, cx);
                f.set_text(TEXT, &entry.text, window, cx);
            });
        }));
    });
    form
}
