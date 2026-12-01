//! The Keybindings page: every rebindable shortcut of the shared keymap, edited with the shared conflict
//! analysis (`gitpoulpi_app::keymap::conflict::analyse`), written to `[keybindings]` of `desktop.toml`.

use gitpoulpi_app::keymap::chord::KeyChord;
use gitpoulpi_app::keymap::conflict::{analyse, KeyTransport, Level};
use gitpoulpi_app::keymap::{self, Action, Ctx, ACTIONS};
use gitpoulpi_app::settings::search;
use gitpoulpi_app::surface::Surface;
use gitpoulpi_i18n::msg::{keys_page as msg, settings_screen as screen};
use gpui_kit::{App, Context, Window};

use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};
use crate::prefs::PrefsStore;

/// One shortcut of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    pub action: Action,
    pub ctx: Ctx,
    pub label: String,
    pub label_en: String,
    /// The keys now, joined by ", " (empty: unbound).
    pub keys: String,
    /// `<context>.<name>`, as `[keybindings]` names it.
    pub id: String,
    pub modified: bool,
}

/// Every rebindable action the desktop offers, in the keymap's order.
pub fn rows() -> Vec<KeyRow> {
    let km = keymap::current();
    ACTIONS
        .iter()
        .filter(|d| d.built() && d.rebindable && matches!(d.surface, Surface::Any))
        .map(|d| KeyRow {
            action: d.action,
            ctx: d.ctx,
            label: d.display_label().into_owned(),
            label_en: d.english_label().into_owned(),
            keys: km.shown_labels(d.action).join(", "),
            id: d.config_id().to_string(),
            modified: km.is_modified(d.action),
        })
        .collect()
}

/// Whether a search finds the shortcut: its label, its id or its keys.
pub fn matches(words: &[String], row: &KeyRow) -> bool {
    let hay = format!(
        "{} {} {} {} {}",
        row.label,
        row.label_en,
        row.id,
        row.keys,
        row.ctx.title().get()
    )
    .to_lowercase();
    !words.is_empty() && words.iter().all(|w| hay.contains(w))
}

/// The page's own search words are the Settings search's.
pub fn words(query: &str) -> Vec<String> {
    search::query_words(query)
}

/// `[keybindings]` names: the context and the action inside it.
fn names(row: &KeyRow) -> (&'static str, String) {
    let name = row
        .id
        .split_once('.')
        .map_or(row.id.as_str(), |(_, n)| n)
        .to_string();
    (row.ctx.name(), name)
}

fn parse(text: &str) -> Result<Vec<KeyChord>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| KeyChord::parse(t).map_err(|e| msg::bad_chord(t, e.to_string())))
        .collect()
}

/// What saving `text` for `row` would do: the refusal, the action it takes a key from, the notes.
pub fn check(
    row: &KeyRow,
    text: &str,
) -> Result<gitpoulpi_app::keymap::conflict::Analysis, String> {
    let chords = parse(text)?;
    let analysis = analyse(
        &keymap::current(),
        KeyTransport::Desktop,
        row.action,
        &chords,
    );
    match &analysis.refusal {
        Some(why) => Err(why.clone()),
        None => Ok(analysis),
    }
}

fn chords_text(chords: &[KeyChord]) -> String {
    let texts: Vec<String> = chords.iter().map(ToString::to_string).collect();
    if texts.is_empty() {
        msg::UNBOUND.get().to_string()
    } else {
        texts.join(", ")
    }
}

fn label_of(action: Action) -> String {
    ACTIONS
        .iter()
        .find(|d| d.action == action)
        .map(|d| d.display_label().into_owned())
        .unwrap_or_default()
}

/// Stores `chords` for `action`; the shipped keys are stored as "not modified".
pub(super) fn save(cx: &mut App, action: Action, chords: &[KeyChord]) -> Result<(), String> {
    let Some(def) = ACTIONS.iter().find(|d| d.action == action) else {
        return Ok(());
    };
    let (ctx, name) = match def.config_id().split_once('.') {
        Some((_, n)) => (def.ctx.name(), n.to_string()),
        None => (def.ctx.name(), def.config_id().to_string()),
    };
    let class = |l: &[KeyChord]| l.iter().map(|c| c.class()).collect::<Vec<_>>();
    let defaults: Vec<KeyChord> = def
        .defaults
        .iter()
        .filter_map(|t| KeyChord::parse(t).ok())
        .collect();
    if class(chords) == class(&defaults) {
        PrefsStore::reset_keybinding(cx, ctx, &name)
    } else {
        let texts: Vec<String> = chords.iter().map(ToString::to_string).collect();
        PrefsStore::set_keybinding(cx, ctx, &name, &texts)
    }
}

/// The form that rebinds the shortcut `b`.
pub fn rebind(
    view: &mut SettingsView,
    b: usize,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    rebind_with(view, b, false, window, cx);
}

/// The form that rebinds the shortcut `b`; `add` starts it from the keys it has plus a comma (one more
/// key, the terminal's `a`).
pub fn rebind_with(
    view: &mut SettingsView,
    b: usize,
    add: bool,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    let Some(row) = view.bindings.get(b).cloned() else {
        return;
    };
    let initial = if add && !row.keys.is_empty() {
        format!("{}, ", row.keys)
    } else {
        row.keys.clone()
    };
    let me = cx.entity().downgrade();
    let spec = FormSpec {
        title: format!("{} - {}", msg::CAPTURE_TITLE.get(), row.label),
        intro: vec![row.id.clone()],
        fields: vec![
            Field::text(
                gitpoulpi_i18n::msg::desktop::KEYBINDING_FIELD.get(),
                "Ctrl+K, F5",
                &initial,
            ),
            Field::check(msg::BTN_REPLACE.get(), false),
        ],
        submit: msg::BTN_SAVE.get().to_string(),
        cancel: screen::CANCEL.get().to_string(),
    };
    let for_check = row.clone();
    form_dialog::open(
        window,
        cx,
        spec,
        move |values| match check(&for_check, values.text(0)) {
            Err(why) => Err(why),
            Ok(a) => match a.replace {
                Some(other) if !values.check(1) => Err(msg::replace_unbinds(label_of(other))),
                _ => Ok(()),
            },
        },
        move |values, _window, cx| {
            let Ok(chords) = parse(values.text(0)) else {
                return;
            };
            let replace = check(&row, values.text(0)).ok().and_then(|a| a.replace);
            let mut result = Ok(());
            if let (Some(other), true) = (replace, values.check(1)) {
                let km = keymap::current();
                let classes: Vec<KeyChord> = chords.iter().map(|c| c.class()).collect();
                let rest: Vec<KeyChord> = km
                    .chords_of(other)
                    .iter()
                    .copied()
                    .filter(|c| !classes.contains(&c.class()))
                    .collect();
                result = save(cx, other, &rest);
            }
            let result = result.and_then(|()| save(cx, row.action, &chords));
            let _ = me.update(cx, |v, cx| match result {
                Ok(()) => v.say(
                    Notice::info(msg::saved_chords(&row.label, chords_text(&chords))),
                    cx,
                ),
                Err(why) => v.say(Notice::error(why), cx),
            });
        },
    );
}

/// Opens the Keybindings page on the shortcut of `action` and the form that sets it.
pub fn show_for(
    view: &mut SettingsView,
    action: Action,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> bool {
    let Some(b) = view.bindings.iter().position(|r| r.action == action) else {
        return false;
    };
    view.set_page(gitpoulpi_app::settings::Page::Keybindings, window, cx);
    if let Some(at) = view
        .visible()
        .iter()
        .position(|v| *v == super::view::Vis::Binding(b))
    {
        view.select(at, cx);
    }
    rebind(view, b, window, cx);
    true
}

/// Back to the shipped keys of the shortcut `b`.
pub fn reset(
    view: &mut SettingsView,
    b: usize,
    _window: &mut Window,
    cx: &mut Context<SettingsView>,
) {
    let Some(row) = view.bindings.get(b).cloned() else {
        return;
    };
    let (ctx, name) = names(&row);
    match PrefsStore::reset_keybinding(cx, ctx, &name) {
        Ok(()) => view.say(Notice::info(msg::reset_one(&row.label)), cx),
        Err(why) => view.say(Notice::error(why), cx),
    }
}

/// "Reset all keybindings", after the question.
pub fn ask_reset_all(window: &mut Window, cx: &mut App) {
    let spec = Spec {
        title: msg::CONFIRM_TITLE.get().to_string(),
        lines: vec![
            msg::CONFIRM_LINE_1.get().to_string(),
            gitpoulpi_i18n::msg::desktop::KEYBINDINGS_RESET_FILE
                .get()
                .to_string(),
        ],
        choices: vec![
            Choice::new(screen::CANCEL.get()),
            Choice::destructive(msg::BTN_RESET_ALL.get()),
        ],
        hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
            .get()
            .to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        |answer, cx| {
            if answer == 1 {
                if let Err(why) = PrefsStore::reset_all_keybindings(cx) {
                    crate::commands::status::set_error(cx, why);
                }
            }
        },
        || {},
    );
}

/// The problems the keymap has (clashes), as the page's heading note.
pub fn problems() -> usize {
    keymap::current()
        .conflicts()
        .iter()
        .filter(|c| c.level == Level::Error)
        .count()
}
