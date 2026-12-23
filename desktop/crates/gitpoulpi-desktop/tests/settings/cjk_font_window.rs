//! Chinese, Japanese and Korean text (`cjk_font`), through the real window: the language's own fonts are
//! named as fallbacks on the whole window, behind the font set in Settings; right under the Language, and
//! only for those three, Settings says which font is in use and downloads or removes the language's own,
//! which comes first once there. The network is a recorded transport and the machine's fonts a list, so no
//! test opens a socket or depends on what is installed.

use std::path::Path;
use std::sync::Arc;

use crate::commit_ops_common::{open, repo_with_side, said, wait_until};
use crate::gesture_common::settle;
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::cjk_font::file::{Spec, HOST, LICENSE_FILE};
use gitpoulpi_desktop::cjk_font::ui::{self, Act};
use gitpoulpi_desktop::cjk_font::{self, families, Os, Script};
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::weight::{drawn_text, forget};
use gitpoulpi_hosting::http::RecordedTransport;
use gitpoulpi_i18n::{msg::cjk_font as t, override_lang, Lang};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

const FONT: &[u8] = b"the bytes of a font";

/// The pinned file of the test: [`FONT`].
fn small(script: Script) -> Spec {
    Spec {
        sha256: gitpoulpi_update::fetch::sha256_hex(FONT),
        size: FONT.len() as u64,
        ..Spec::of(script)
    }
}

/// The host serves `bytes` for the font of `script` (`None`: it cannot be reached).
fn network(script: Script, bytes: Option<&[u8]>) -> Arc<RecordedTransport> {
    let transport = RecordedTransport::new();
    let transport = Arc::new(match bytes {
        Some(b) => transport.on_file(HOST, b.to_vec()),
        None => transport,
    });
    cjk_font::stand_for_download(script, small(script), transport.clone());
    transport
}

struct Win {
    window: AnyWindowHandle,
    _repo: gitpoulpi_testkit::FixtureRepo,
}

/// A window whose settings folder is `prefs`, on a machine that has the fonts `installed`.
fn launch(cx: &mut TestAppContext, prefs: &Path, installed: &[&str]) -> Win {
    cjk_font::stand_for_installed(installed);
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    settle(cx, window);
    Win {
        window,
        _repo: repo,
    }
}

/// The fallbacks the window's own text, the Refs pane's and a Log cell's are laid out with.
fn fallbacks(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    forget();
    settle(cx, window);
    let of = |sel: &str| drawn_text(sel).expect("drawn").fallbacks;
    let ui = of("font-area-ui");
    for sel in ["font-area-sidebar", "font-area-details", "log-message-text"] {
        assert_eq!(of(sel), ui, "{sel} has the window's fallbacks");
    }
    ui
}

fn font_file(prefs: &Path, script: Script) -> std::path::PathBuf {
    ConfigPaths::for_dir(prefs)
        .data_dir()
        .join("fonts")
        .join(Spec::of(script).file)
}

fn act(cx: &mut TestAppContext, window: AnyWindowHandle, act: Act) {
    cx.update(|cx| ui::run(act, cx));
    settle(cx, window);
}

/// The palette's `Fonts:` rows: `(label, dimmed)`.
fn palette() -> Vec<(String, bool)> {
    ui::palette_rows("")
        .into_iter()
        .map(|r| (r.label.to_string(), r.dim))
        .collect()
}

#[gpui_kit::test]
fn the_window_names_the_installed_fonts_of_its_language(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::Ja);
    let prefs = tempfile::tempdir().unwrap();
    let mine = families(Script::Jp, Os::HERE);
    let chinese = families(Script::Sc, Os::HERE)[0];
    let last = *mine.last().unwrap();
    let w = launch(cx, prefs.path(), &["Some Font", chinese, last]);
    assert_eq!(fallbacks(cx, w.window), [last], "the Japanese font alone");
    let family = drawn_text("font-area-ui").unwrap().family;
    assert_eq!(family.as_ref(), gitpoulpi_desktop::fonts::UI_FAMILY);
}

/// The palette's one row while no file is there.
fn download_row(lang: Lang) -> [(String, bool); 1] {
    [(t::cmd_download(lang.native_name()), false)]
}

/// The values of the two rows: the font in use, then the button's label.
fn rows() -> (String, String) {
    use gitpoulpi_app::settings::Control;
    let rows = ui::settings_rows();
    match (&rows[0].control, &rows[1].control) {
        (Control::Info(font), Control::Buttons(b)) => (font.clone(), b[0].label.clone()),
        other => panic!("{other:?}"),
    }
}

/// A machine with a font of its own: the download is an option, and wins over that font once made.
#[gpui_kit::test]
fn with_a_system_font_the_download_is_optional_and_comes_first(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::Ko);
    let prefs = tempfile::tempdir().unwrap();
    let transport = network(Script::Kr, Some(FONT));
    let system = families(Script::Kr, Os::HERE)[0];
    let w = launch(cx, prefs.path(), &[system]);
    let f = Spec::of(Script::Kr);
    assert_eq!(palette(), download_row(Lang::Ko));
    assert_eq!(rows(), (system.to_string(), t::btn_download_size(0)));
    // What the button does is said in place.
    let help = ui::settings_rows()[1].help.clone().unwrap();
    for said in [Lang::Ko.native_name(), f.family, HOST, "MB", "fonts"] {
        assert!(help.contains(said), "{said}: {help}");
    }
    act(cx, w.window, Act::Download);
    wait_until(cx, "the answer", |cx| said(cx, |l| l == t::done(f.family)));
    assert_eq!(fallbacks(cx, w.window), [f.family, system]);
    assert_eq!(rows().0, f.family);
    act(cx, w.window, Act::Remove);
    assert_eq!(fallbacks(cx, w.window), [system], "back to the system's");
    assert_eq!(rows().0, system);
    assert_eq!(transport.requests().len(), 1);
}

#[gpui_kit::test]
fn the_other_languages_have_nothing_extra(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let w = launch(cx, prefs.path(), &["Some Font"]);
    let mut seen = 0;
    // A file downloaded for another language is no reason either.
    let file = font_file(prefs.path(), Script::Jp);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, FONT).unwrap();
    network(Script::Jp, None);
    cx.update(|cx| cjk_font::open(cx));
    for lang in gitpoulpi_i18n::SHIPPED.iter().copied() {
        let _lang = override_lang(lang);
        cx.update(gitpoulpi_desktop::zoom::sync_theme);
        let cjk = Script::of(lang).is_some();
        assert_eq!(palette().is_empty(), !cjk, "{lang:?}");
        assert_eq!(ui::settings_rows().is_empty(), !cjk, "{lang:?}");
        if !cjk {
            assert!(fallbacks(cx, w.window).is_empty(), "{lang:?}");
        }
        seen += usize::from(!cjk);
    }
    assert!(seen >= 14);
}

#[gpui_kit::test]
fn the_font_set_in_settings_comes_first(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::ZhCn);
    let prefs = tempfile::tempdir().unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        "[ui]\nfont_ui_family = \"My Font\"\n",
    )
    .unwrap();
    let transport = network(Script::Sc, Some(FONT));
    let w = launch(cx, prefs.path(), &["My Font"]);
    let family = |cx: &mut TestAppContext| {
        fallbacks(cx, w.window);
        drawn_text("font-area-ui").unwrap().family.to_string()
    };
    assert_eq!(family(cx), "My Font");
    assert_eq!(palette(), download_row(Lang::ZhCn), "the action stays");
    assert_eq!(rows().0, "My Font");
    // Back to the built-in font: now the language has none.
    let set = |cx: &mut TestAppContext, value: &str| {
        cx.update(|cx| PrefsStore::set_setting(cx, "desktop.ui.font_ui_family", value))
            .unwrap();
        settle(cx, w.window);
    };
    set(cx, "");
    assert_eq!(rows().0, t::NONE_FOUND.get());
    act(cx, w.window, Act::Download);
    wait_until(cx, "the font in use", |_| {
        !cjk_font::loaded_families().is_empty()
    });
    // A downloaded font never takes the place of the one chosen.
    set(cx, "My Font");
    assert_eq!(family(cx), "My Font");
    assert_eq!(transport.requests().len(), 1);
}

#[gpui_kit::test]
fn the_download_starts_on_a_click_only_and_the_font_is_used_at_once(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::ZhCn);
    let prefs = tempfile::tempdir().unwrap();
    let transport = network(Script::Sc, Some(FONT));
    let w = launch(cx, prefs.path(), &["Some Font"]);
    assert_eq!(rows().0, t::NONE_FOUND.get());
    assert!(
        transport.requests().is_empty(),
        "nothing is fetched before the click"
    );
    assert!(fallbacks(cx, w.window).is_empty());

    act(cx, w.window, Act::Download);
    wait_until(cx, "the download's answer", |cx| {
        said(cx, |l| l == t::done("Noto Sans SC"))
    });
    settle(cx, w.window);
    assert_eq!(transport.requests()[0].url, Spec::of(Script::Sc).url);
    let file = font_file(prefs.path(), Script::Sc);
    assert_eq!(std::fs::read(&file).unwrap(), FONT);
    assert!(file.with_file_name(LICENSE_FILE).is_file());
    assert_eq!(fallbacks(cx, w.window), ["Noto Sans SC"]);
    if Os::HERE != Os::Linux {
        let family = drawn_text("font-area-ui").unwrap().family;
        assert_eq!(family.as_ref(), "Noto Sans SC");
    }

    // The next start reads it from the folder, asks nothing and fetches nothing.
    cx.update(|cx| cjk_font::open(cx));
    assert!(cjk_font::loaded_families().is_empty());
    cx.update(gitpoulpi_desktop::zoom::sync_theme);
    assert_eq!(cjk_font::loaded_families(), ["Noto Sans SC"]);
    assert_eq!(transport.requests().len(), 1);

    // Removed from the palette's row: the files go.
    let name = Lang::ZhCn.native_name();
    assert!(palette().contains(&(t::cmd_remove(name), false)));
    act(cx, w.window, Act::Remove);
    settle(cx, w.window);
    assert!(!file.exists() && !file.with_file_name(LICENSE_FILE).exists());
    assert!(fallbacks(cx, w.window).is_empty());
    assert_eq!(palette(), download_row(Lang::ZhCn));
}

/// Where nothing draws the language, the rows are in English: in the language they would be empty boxes.
#[gpui_kit::test]
fn the_rows_can_be_read_where_nothing_draws_the_language(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::ZhCn);
    let prefs = tempfile::tempdir().unwrap();
    network(Script::Sc, Some(FONT));
    cjk_font::stand_for_unreadable();
    let w = launch(cx, prefs.path(), &["Some Font"]);
    let english = |f: &dyn Fn() -> String| gitpoulpi_i18n::with_lang(Lang::En, f);
    let labels: Vec<String> = palette().into_iter().map(|r| r.0).collect();
    assert_eq!(labels, [english(&|| t::cmd_download("Simplified Chinese"))]);
    let rows = ui::settings_rows();
    assert!(rows.iter().all(|r| r.label.is_ascii()), "{rows:?}");
    assert!(rows[1]
        .help
        .as_ref()
        .unwrap()
        .contains("Simplified Chinese"));
    // The font once there, the language is back.
    act(cx, w.window, Act::Download);
    wait_until(cx, "the answer in Chinese", |cx| {
        said(cx, |l| l == t::done("Noto Sans SC"))
    });
    assert_eq!(
        ui::settings_rows()[1].label,
        t::row(Lang::ZhCn.native_name())
    );
}

#[gpui_kit::test]
fn a_wrong_file_or_no_network_says_so_and_leaves_nothing(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::Ko);
    let prefs = tempfile::tempdir().unwrap();
    network(Script::Kr, Some(b"The bytes of a font"));
    let w = launch(cx, prefs.path(), &["Some Font"]);
    let folder = font_file(prefs.path(), Script::Kr)
        .parent()
        .unwrap()
        .to_path_buf();
    act(cx, w.window, Act::Download);
    let wrong = t::failed("Noto Sans KR", t::WRONG_FILE.get());
    wait_until(cx, "the refusal", |cx| said(cx, |l| l == wrong));
    assert!(!folder.exists(), "nothing on disk");
    assert!(cjk_font::loaded_families().is_empty());
    assert!(fallbacks(cx, w.window).is_empty(), "drawn as before");

    network(Script::Kr, None);
    assert_eq!(palette(), download_row(Lang::Ko), "it can be tried again");
    act(cx, w.window, Act::Download);
    let start = t::failed("Noto Sans KR", "");
    wait_until(cx, "the network failure", |cx| {
        said(cx, |l| l.starts_with(&start) && l != wrong)
    });
    assert!(!folder.exists());
}

/// The rows of Settings > General around the Language, as the window lists them.
fn general(cx: &mut TestAppContext) -> Vec<(String, Option<String>)> {
    let view = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .expect("Settings is open");
    view.read_with(cx, |v, _| {
        v.page_rows(Page::General)
            .into_iter()
            .take(5)
            .map(|i| (i.row.label.clone(), i.key.clone()))
            .collect()
    })
}

fn open_general(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, win, cx| {
        gitpoulpi_desktop::settings::open(Some(Page::General), win, cx);
    })
    .unwrap();
    settle(cx, window);
}

/// Picking the Language shows and hides the rows right under it, at once; nothing else is offered.
#[gpui_kit::test]
fn the_rows_follow_the_language_setting_at_once(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let prefs = tempfile::tempdir().unwrap();
    let transport = network(Script::Jp, Some(FONT));
    let w = launch(cx, prefs.path(), &["Some Font"]);
    open_general(cx, w.window);
    let pick = |cx: &mut TestAppContext, code: &str| {
        cx.update(|cx| PrefsStore::set_setting(cx, "desktop.ui.language", code))
            .unwrap();
        settle(cx, w.window);
        general(cx)
    };
    let language = Some("desktop.ui.language".to_string());
    for code in ["en", "ja", "fr", "ko", "zh-CN", "de"] {
        let lang = Lang::parse(code).unwrap();
        let rows = pick(cx, code);
        assert_eq!(rows[0].1, language, "{code}");
        let own = [t::in_use(lang.native_name()), t::row(lang.native_name())];
        let under = [rows[1].0.clone(), rows[2].0.clone()];
        assert_eq!(under == own, Script::of(lang).is_some(), "{code}: {rows:?}");
    }
    pick(cx, "en");
    assert!(transport.requests().is_empty());
}

#[gpui_kit::test]
fn the_row_under_the_language_downloads_and_removes(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::Ja);
    let prefs = tempfile::tempdir().unwrap();
    network(Script::Jp, Some(FONT));
    let w = launch(cx, prefs.path(), &["Some Font"]);
    open_general(cx, w.window);
    let view = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .unwrap();
    // The Settings search finds it by the language, by what it is, and by the English words.
    let label = t::row(Lang::Ja.native_name());
    for query in [
        gitpoulpi_i18n::msg::settings::LANGUAGE.get(),
        "Noto",
        &label,
        "font for",
        "minimap",
    ] {
        let hits = view.read_with(cx, |v, cx| v.search_hits(query, cx));
        let found = hits.iter().any(|h| h.label == label);
        assert_eq!(found, query != "minimap", "{query}: {hits:?}");
        assert!(!hits.is_empty(), "{query}");
    }
    let button = |cx: &mut TestAppContext| general(cx)[2].1.clone().expect("the button's row");
    let press = |cx: &mut TestAppContext| {
        let key = button(cx);
        cx.update_window(w.window, |_, win, cx| {
            view.update(cx, |v, cx| v.press_key(&key, 0, win, cx))
        })
        .unwrap();
        settle(cx, w.window);
        key
    };
    let download = press(cx);
    let file = font_file(prefs.path(), Script::Jp);
    wait_until(cx, "the row to offer the removal", |cx| {
        settle(cx, w.window);
        file.is_file() && button(cx) != download
    });
    press(cx);
    wait_until(cx, "the row to offer the download again", |cx| {
        settle(cx, w.window);
        !file.exists() && button(cx) == download
    });
}

/// A file put in the folder by hand: the pinned one is used, any other is left alone and named.
#[gpui_kit::test]
fn a_file_placed_by_hand_is_used_when_it_is_the_right_one(cx: &mut TestAppContext) {
    let _lang = override_lang(Lang::ZhCn);
    let prefs = tempfile::tempdir().unwrap();
    let transport = network(Script::Sc, None);
    let file = font_file(prefs.path(), Script::Sc);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, FONT).unwrap();
    let w = launch(cx, prefs.path(), &["Some Font"]);
    assert_eq!(fallbacks(cx, w.window), ["Noto Sans SC"]);
    assert!(transport.requests().is_empty());

    std::fs::write(&file, b"another font, or half").unwrap();
    cx.update(|cx| cjk_font::open(cx));
    cx.update(gitpoulpi_desktop::zoom::sync_theme);
    assert!(fallbacks(cx, w.window).is_empty());
    let rows = ui::settings_rows();
    assert_eq!(rows[1].warning.as_deref(), Some(t::WRONG_FILE.get()));
}
