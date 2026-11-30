//! `AI: Insert Prompt Variable`: the global custom instructions in an editor with a Variables list. A
//! variable is `${name}` in the instructions, replaced by its value when a prompt is sent (the shared
//! `gitpoulpi_ai::vars`). The editor opens with the list showing (the terminal UI opens Settings > AI on
//! the same editor); choosing a variable puts it at the caret, and Save writes `ai.global_instructions`
//! of `config.toml` (the terminal UI reads the same key). Variables also work in the per-action and
//! repository instructions, which are edited in Settings.

use std::rc::Rc;

use gitpoulpi_ai::vars::{self, VARIABLES};
use gitpoulpi_i18n::msg::ai_page as m;
use gpui_kit::{App, Window};

use crate::commands::picker::{self, PickRow, Provider};
use crate::commands::{palette::filtered, status};
use crate::form_dialog::{self, Field, FormSpec};
use crate::prefs::PrefsStore;

/// The sentence describing variable `name`.
pub fn description(name: &str) -> &'static str {
    match name {
        "uilang" => m::VAR_UILANG,
        "repo" => m::VAR_REPO,
        "branch" => m::VAR_BRANCH,
        "ref" => m::VAR_REF,
        "commit" => m::VAR_COMMIT,
        "commit_subject" => m::VAR_COMMIT_SUBJECT,
        "date" => m::VAR_DATE,
        "time" => m::VAR_TIME,
        "datetime" => m::VAR_DATETIME,
        "user" => m::VAR_USER,
        "email" => m::VAR_EMAIL,
        "remote" => m::VAR_REMOTE,
        "host" => m::VAR_HOST,
        "files" => m::VAR_FILES,
        _ => m::VAR_ACTION,
    }
    .get()
}

/// "description (e.g. example)" for variable `name`.
pub fn hint(name: &str) -> String {
    let example = VARIABLES
        .iter()
        .find(|v| v.name == name)
        .map_or("", |v| v.example);
    m::variable_hint(description(name), example)
}

/// The editor of the global instructions, with the Variables list open over it.
pub fn open(window: &mut Window, cx: &mut App) {
    let text = cx
        .global::<PrefsStore>()
        .common()
        .ai
        .global_instructions
        .clone();
    let spec = FormSpec {
        title: m::CUSTOM_INSTRUCTIONS.get().to_string(),
        intro: vec![m::GLOBAL_HELP.get().to_string()],
        fields: vec![Field::area(m::CUSTOM_INSTRUCTIONS.get(), "", &text)],
        submit: m::BTN_SAVE.get().to_string(),
        cancel: m::BTN_CANCEL.get().to_string(),
    };
    let form = form_dialog::open(window, cx, spec, validate, |values, _, cx| {
        save(values.texts.first().map(String::as_str).unwrap_or(""), cx)
    });
    form.update(cx, |f, cx| {
        f.set_extra(
            m::VARIABLES_BUTTON.get().to_string(),
            Rc::new(pick_variable),
            cx,
        )
    });
    // Over the editor, as the terminal UI's dropdown is.
    window.defer(cx, pick_variable);
}

/// The variables a text names that no prompt knows ("sent as written"): a warning, not a refusal.
fn validate(_: &form_dialog::Values) -> Result<(), String> {
    Ok(())
}

fn save(text: &str, cx: &mut App) {
    let result = PrefsStore::write_config_file(cx, |path| {
        gitpoulpi_config::set_in_file(path, "ai.global_instructions", text).map(|_| ())
    });
    let unknown = vars::unknown_in(text);
    status::set(
        cx,
        match result {
            Err(why) => m::write_failed("ai.global_instructions", why),
            Ok(()) if !unknown.is_empty() => m::unknown_variables(unknown.join(", ")),
            Ok(()) => m::list_saved("ai.global_instructions"),
        },
    );
}

/// The list of variables; the choice goes to the caret of the open editor.
fn pick_variable(window: &mut Window, cx: &mut App) {
    let rows: Vec<PickRow> = VARIABLES
        .iter()
        .map(|v| {
            let name = v.name;
            PickRow {
                label: format!("${{{name}}}  {}", hint(name)).into(),
                shortcut: "".into(),
                reason: None,
                dim: false,
                rule_above: false,
                run: Rc::new(move |window, cx| insert(name, window, cx)),
            }
        })
        .collect();
    let title = m::VARIABLES_BUTTON.get();
    let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
    picker::open(
        window,
        cx,
        crate::commands::palette::simple_texts(title, title),
        provider,
    );
}

/// `${name}` at the caret of the open editor.
fn insert(name: &str, window: &mut Window, cx: &mut App) {
    if let Some(form) = form_dialog::current(cx) {
        let text = format!("${{{name}}}");
        form.update(cx, |f, cx| f.insert_text(0, &text, window, cx));
    }
}
