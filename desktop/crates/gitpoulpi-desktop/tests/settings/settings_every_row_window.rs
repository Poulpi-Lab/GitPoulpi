//! Every plain setting of the desktop's Settings (a switch, a choice, a number) can be changed through
//! the Settings view and is then on disk where the model says: no row of a page is decoration only.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::{Control, Target};
use gitpoulpi_config::{Config, ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn stored(paths: &ConfigPaths, key: &str) -> Option<serde_json::Value> {
    match key.strip_prefix("desktop.") {
        Some(rest) => DesktopConfig::load(paths).ok()?.get(rest).ok(),
        None => Config::load(&paths.config_file()).ok()?.get(key).ok(),
    }
}

#[gpui_kit::test]
fn every_switch_choice_and_number_row_changes_and_persists(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(None, w, cx);
    })
    .unwrap();
    cx.run_until_parked();

    let pages = cx.update(|cx| settings::model::pages(PrefsStore::get(cx)));
    let mut tried = 0;
    let mut failures: Vec<String> = Vec::new();
    for page in &pages {
        for item in &page.items {
            let Some(key) = item.key.clone() else {
                continue;
            };
            if !matches!(item.row.target, Target::Global(_)) {
                continue;
            }
            let (edit, expected): (Edit, serde_json::Value) = match &item.row.control {
                Control::Toggle(on) => (Edit::Toggle(!on), serde_json::json!(!on)),
                Control::Choice { options, index } => {
                    let to = (index + 1) % options.len().max(1);
                    match options.get(to) {
                        Some(o) if to != *index => (Edit::Index(to), serde_json::json!(o)),
                        _ => continue,
                    }
                }
                Control::Number {
                    value, min, max, ..
                } => {
                    let to = if value == min { *max } else { *min };
                    (Edit::Text(to.to_string()), serde_json::json!(to))
                }
                _ => continue,
            };
            // Stored elsewhere (the installation entry, its own port writer) and asking first: each has its own test.
            if key.starts_with("installation.")
                || key == "mcp.port"
                || key == "general.undo_enabled"
            {
                continue;
            }
            let expected = if key == "desktop.ui.language" {
                serde_json::json!(gitpoulpi_app::settings::language_choices(
                    gitpoulpi_config::UiLanguage::Auto
                )[1]
                .as_str())
            } else if key == "ai.review.run_in_repository" {
                // The choice lists the words; the file keeps the key of the next one (Profile -> Yes).
                serde_json::json!(gitpoulpi_config::RunInRepo::Yes.key())
            } else {
                expected
            };
            tried += 1;
            let view = cx
                .update(|cx| settings::current(cx))
                .expect("Settings is open");
            let key2 = key.clone();
            cx.update_window(window, move |_, w, cx| {
                view.update(cx, |v: &mut SettingsView, cx| v.edit(&key2, edit, w, cx));
            })
            .unwrap();
            cx.run_until_parked();
            let message = cx
                .update(|cx| settings::current(cx))
                .and_then(|v| v.read_with(cx, |v, _| v.message().map(|m| m.text.clone())));
            if let Some(m) = message {
                failures.push(format!("{key}: refused with {m:?}"));
                continue;
            }
            match stored(&paths, &key) {
                Some(v)
                    if v == expected
                        || v.to_string().trim_matches('"')
                            == expected.to_string().trim_matches('"') => {}
                other => failures.push(format!("{key}: expected {expected}, file has {other:?}")),
            }
        }
    }
    assert!(tried > 40, "the sweep reached the rows: {tried}");
    assert!(failures.is_empty(), "{failures:#?}");
}
