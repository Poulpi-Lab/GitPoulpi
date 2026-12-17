//! A desktop-only string follows the interface language: the About window's tagline lives in the
//! catalog's `[desktop]` section and shows in French when the language is French. Its own test binary,
//! because the language is process-wide.

use crate::commit_ops_common;

use commit_ops_common::*;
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
    let tagline = gitpoulpi_desktop::info::desktop_rows("", 0)[1].text.clone();
    assert_eq!(
        gitpoulpi_desktop::info::desktop_rows("", 0)[0].text,
        "GitPoulpi Desktop"
    );
    let french = msg::desktop::ABOUT_TAGLINE.get_in(Lang::Fr);
    assert_eq!(
        tagline, french,
        "the About tagline is the catalog's French text"
    );
    assert_ne!(tagline, msg::desktop::ABOUT_TAGLINE.get_in(Lang::En));
    gitpoulpi_i18n::set(Lang::En);
}
