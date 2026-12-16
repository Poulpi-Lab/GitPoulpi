//! What a confirmation says about Undo. An action the journal records
//! (discards, stash drops, ...) says Undo brings it back, naming the key
//! that runs it; the same action with `general.undo_enabled` off records
//! nothing, so it keeps the "cannot be undone" warning. The frontend's link
//! reports the setting ([`set_enabled`]) as the daemon's journal state
//! arrives; the setting is global, so one flag serves every tab.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::keymap::{self, Action};

static ENABLED: AtomicBool = AtomicBool::new(true);

thread_local! {
    static OVERRIDE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Records whether Undo is on (`general.undo_enabled`).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Whether the journal records what the user is about to confirm.
pub fn enabled() -> bool {
    OVERRIDE
        .with(Cell::get)
        .unwrap_or_else(|| ENABLED.load(Ordering::Relaxed))
}

/// Runs `f` with [`enabled`] pinned to `on` for this thread only, so a test
/// never disturbs the tests running beside it.
pub fn with_test_enabled<R>(on: bool, f: impl FnOnce() -> R) -> R {
    OVERRIDE.with(|c| c.set(Some(on)));
    let out = f();
    OVERRIDE.with(|c| c.set(None));
    out
}

/// The `{key}` of those messages: the key bound to Undo now, wrapped the
/// way the language writes a key name after a word (`input.undo_key`:
/// ` (Ctrl+Z)` in English, `（Ctrl+Z）` in Chinese and Japanese), or `""`
/// when none is bound, so the text never shows empty brackets.
pub fn key() -> String {
    let label = keymap::current().shown(Action::GlobalUndo);
    if label.is_empty() {
        String::new()
    } else {
        gitpoulpi_i18n::msg::input::undo_key(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_i18n::msg;

    #[test]
    fn the_key_follows_the_keymap() {
        assert_eq!(key(), " (Ctrl+Z)");
        let rebound = keymap::test_keymap(&[("global", "undo", &["Alt+U"])]);
        keymap::with_test_keymap(rebound, || assert_eq!(key(), " (Alt+U)"));
        let unbound = keymap::current().with_chords(Action::GlobalUndo, vec![]);
        keymap::with_test_keymap(unbound, || {
            assert_eq!(key(), "");
            assert_eq!(
                msg::input::drop_stash_undo(0, key()),
                "Drop stash@{0}? You can undo this with Undo."
            );
        });
    }

    #[test]
    fn each_language_places_its_own_brackets_around_the_key() {
        use gitpoulpi_i18n::{with_lang, Lang};
        let drop = |lang| with_lang(lang, || msg::input::drop_stash_undo(0, key()));
        assert_eq!(
            drop(Lang::ZhCn),
            "丢弃 stash@{0}？可以用“撤销”（Ctrl+Z）恢复。"
        );
        assert_eq!(
            drop(Lang::Ja),
            "stash@{0} を破棄しますか？ 「元に戻す」（Ctrl+Z）で取り消せます。"
        );
        assert!(
            drop(Lang::Ko).contains("실행 취소(Ctrl+Z)로 되돌릴 수 있습니다."),
            "{}",
            drop(Lang::Ko)
        );
        assert!(
            drop(Lang::Fr).ends_with("avec Annuler (Ctrl+Z)."),
            "{}",
            drop(Lang::Fr)
        );
        let unbound = keymap::current().with_chords(Action::GlobalUndo, vec![]);
        keymap::with_test_keymap(unbound, || {
            for lang in [Lang::ZhCn, Lang::Ja, Lang::Ko, Lang::Fr] {
                let text = drop(lang);
                for bracket in ["(", ")", "（", "）"] {
                    let stash = text.replace("stash@{0}", "");
                    let rest = stash.replace("(를)", "");
                    assert!(!rest.contains(bracket), "{lang:?}: {text}");
                }
            }
        });
    }

    #[test]
    fn the_thread_override_wins() {
        assert!(!with_test_enabled(false, enabled));
        assert!(with_test_enabled(true, enabled));
    }
}
