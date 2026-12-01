//! A desktop-only string follows the interface language: the About window's tagline lives in the
//! catalog's `[desktop]` section and shows in French when the language is French. Its own test binary,
//! because the language is process-wide.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_i18n::{msg, Lang};

#[gpui_kit::test]
fn a_desktop_only_string_shows_in_french(cx: &mut gpui_kit::TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, _ws) = open(cx, repo.root(), prefs.path());
    gitpoulpi_i18n::set(Lang::Fr);
    press(cx, window, "ctrl-n a");
    assert!(dialog_open(cx, window), "Ctrl+N a opens About");
    let spec = cx
        .update(|cx| dialogs::current(cx))
        .expect("a question is open")
        .read_with(cx, |q, _| q.spec().clone());
    let text = spec.lines.join("\n");
    let french = msg::desktop::ABOUT_TAGLINE.get_in(Lang::Fr);
    assert!(
        french.starts_with("Un client Git"),
        "the catalog holds the French text: {french}"
    );
    assert!(text.contains(french), "the tagline is French: {text}");
    assert!(
        !text.contains(msg::desktop::ABOUT_TAGLINE.get_in(Lang::En)),
        "and not English: {text}"
    );
    gitpoulpi_i18n::set(Lang::En);
}
