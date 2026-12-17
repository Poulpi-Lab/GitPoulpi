//! Settings > Integrations: the "Use this account for git over HTTPS on <host>" row of a connected code host,
//! as the terminal UI draws it (`crates/gitpoulpi-tui/src/integrations_page/git_https.rs`): a checkbox with its
//! help under the account card, saved at once as `git_https` in `config.toml`, refused (the reason under the
//! row) when another profile of the host already has it, and absent from an unconnected profile. Real clicks
//! and keys on the real window.

use std::sync::Arc;

use crate::gesture_common::{bounds, click_at, drawn, reveal, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::{
    set_list_in_file, Config, ConfigPaths, ConnectedUser, Integration, IntegrationKind,
};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::integrations::{self, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_i18n::msg::git_https_settings as gmsg;
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext,
    VisualTestContext,
};

fn profile(id: &str, kind: IntegrationKind, url: &str, connected: bool, on: bool) -> Integration {
    let mut i = Integration::new(id, kind, url);
    if connected {
        i.user = Some(ConnectedUser {
            login: "ada".into(),
            name: String::new(),
            id: "1".into(),
        });
    }
    i.git_https = on;
    i
}

fn open(
    cx: &mut TestAppContext,
    list: Vec<Integration>,
) -> (
    AnyWindowHandle,
    ConfigPaths,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), "").unwrap();
    set_list_in_file(&paths.config_file(), "integrations", &list).unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let tokens = Arc::new(InMemoryTokens::default());
    for i in &list {
        tokens.store(&i.token_ref, "ghp-SECRET").unwrap();
    }
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens,
                transport: None,
            },
        )
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Integrations), w, cx);
    })
    .unwrap();
    settle(cx, window);
    (window, paths, dir, repo)
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal(cx, window, sel);
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

fn keys(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The label of the row `key`.
fn label_of(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) -> Option<String> {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.key.as_deref() == Some(key))
                .map(|it| it.row.label.clone()),
            _ => None,
        })
    })
}

fn github(id: &str, connected: bool, on: bool) -> Integration {
    profile(
        id,
        IntegrationKind::Github,
        "https://github.com",
        connected,
        on,
    )
}

#[gpui_kit::test]
fn the_row_sits_under_the_account_card_ticks_on_a_click_and_is_saved_at_once(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(cx, vec![github("gh1", true, false)]);

    // The terminal's order: account card, then this row (with its help), then the SSH key, then the Radar.
    let k = keys(cx, window);
    let at = |prefix: &str| k.iter().position(|x| x.starts_with(prefix)).unwrap();
    assert!(at("@integration:") < at("@git-https:gh1"));
    assert!(at("@git-https:gh1") < at("@int-head:ssh:"));
    assert!(at("@git-https:gh1") < at("@int-head:radar:"));
    // The same words as the terminal UI, from the same keys, with the host of the profile.
    assert_eq!(
        label_of(cx, window, "@git-https:gh1").as_deref(),
        Some(gmsg::row("github.com").as_str())
    );
    reveal(cx, window, "int-check-git-https");
    assert!(drawn(cx, window, "int-git-https-help"));
    assert!(!drawn(cx, window, "int-git-https-refusal"));
    let (card, row) = (
        bounds(cx, window, "int-card"),
        bounds(cx, window, "int-check-git-https"),
    );
    assert!(card.bottom() <= row.top() + px(1.0), "under the card");
    assert!(
        !config(&paths).integrations[0].git_https,
        "off by default: nothing is written"
    );

    // A click on the box turns it on, and the file holds it at once.
    click(cx, window, "int-check-git-https");
    assert!(config(&paths).integrations[0].git_https);
    // The keyboard (the click put it on the row) turns it off again.
    press(cx, window, "space");
    assert!(!config(&paths).integrations[0].git_https);
}

#[gpui_kit::test]
fn a_second_profile_of_the_same_host_is_refused_with_the_reason_under_the_row(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(
        cx,
        vec![github("first", true, true), github("second", true, false)],
    );
    // The first profile has it on: its box is ticked.
    assert!(config(&paths).integrations[0].git_https);
    click(cx, window, "int-chip-1");
    click(cx, window, "int-check-git-https");
    assert!(
        !config(&paths).integrations[1].git_https,
        "refused: nothing written"
    );
    assert!(config(&paths).integrations[0].git_https);
    reveal(cx, window, "int-git-https-refusal");
    assert!(drawn(cx, window, "int-git-https-refusal"));
    let shown = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.row.warning.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert!(
        shown.contains(&gmsg::refused_taken("first")),
        "the terminal's sentence: {shown:?}"
    );
    // Turning it on for the second profile after the first let go works.
    click(cx, window, "int-chip-0");
    click(cx, window, "int-check-git-https");
    assert!(!config(&paths).integrations[0].git_https);
    click(cx, window, "int-chip-1");
    click(cx, window, "int-check-git-https");
    assert!(config(&paths).integrations[1].git_https);
    assert!(!drawn(cx, window, "int-git-https-refusal"));
}

#[gpui_kit::test]
fn a_profile_that_is_not_connected_has_no_row(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _paths, _dir, _repo) = open(cx, vec![github("gh1", false, false)]);
    assert!(!keys(cx, window)
        .iter()
        .any(|k| k.starts_with("@git-https:")));
    assert!(!drawn(cx, window, "int-check-git-https"));
    let _ = VisualTestContext::from_window(window, cx);
}

/// A connected Redmine profile has the terminal UI's "Text format of the server: <format>" row under its
/// account card (`integrations_page/redmine.rs`), with its help; a click swaps Textile and Markdown and
/// the file holds it at once, Enter on the row swaps it back. A code host has no such row.
///
/// Falsified: without the row in `rows::items` there is no `int-markup` to click; without the press
/// handling the file keeps Textile.
#[gpui_kit::test]
fn a_redmine_profile_switches_its_text_format_from_its_row(cx: &mut TestAppContext) {
    use gitpoulpi_config::RedmineMarkup;
    use gitpoulpi_i18n::msg::redmine_settings as rmsg;
    gitpoulpi_desktop::process_lock::exclusive();
    let redmine = profile(
        "rm1",
        IntegrationKind::Redmine,
        "https://redmine.example.com",
        true,
        false,
    );
    let (window, paths, _dir, _repo) = open(cx, vec![github("gh1", true, false), redmine]);
    // A code host: no format row.
    assert!(!keys(cx, window)
        .iter()
        .any(|k| k.starts_with("@redmine-markup:")));
    // The Redmine product, picked with a click in the left list.
    let n = integrations::rows::kinds()
        .iter()
        .position(|k| *k == IntegrationKind::Redmine)
        .unwrap();
    click(cx, window, &format!("set-kind-{n}"));
    let k = keys(cx, window);
    let at = |prefix: &str| k.iter().position(|x| x.starts_with(prefix)).unwrap();
    assert!(at("@integration:rm1") < at("@redmine-markup:rm1"), "{k:?}");
    assert_eq!(
        config(&paths).integrations[1].markup,
        RedmineMarkup::Textile
    );
    assert_eq!(
        label_of(cx, window, "@redmine-markup:rm1").as_deref(),
        Some(rmsg::markup_row("Textile").as_str())
    );
    let (card, row) = (
        bounds(cx, window, "int-card"),
        bounds(cx, window, "int-markup"),
    );
    assert!(card.bottom() <= row.top() + px(1.0), "under the card");
    click(cx, window, "int-markup");
    assert_eq!(
        config(&paths).integrations[1].markup,
        RedmineMarkup::Markdown
    );
    assert_eq!(
        label_of(cx, window, "@redmine-markup:rm1").as_deref(),
        Some(rmsg::markup_row("Markdown").as_str())
    );
    // The click put the keyboard on the row: Enter swaps it back.
    press(cx, window, "enter");
    assert_eq!(
        config(&paths).integrations[1].markup,
        RedmineMarkup::Textile
    );
}

/// A product without a profile shows the terminal UI's empty state: its two lines, then Connect at the
/// start of the view (not out in the control column), and a click on it opens the connect form.
///
/// Falsified: without the integrations' own Connect line the generic row draws it in the control column,
/// far right of the strip.
#[gpui_kit::test]
fn the_empty_state_connect_sits_at_the_start_of_the_view(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _paths, _dir, _repo) = open(cx, Vec::new());
    let strip = bounds(cx, window, "int-strip");
    // The page's last button row is the empty state's Connect.
    let connect = (0..200)
        .rev()
        .map(|ix| format!("set-btn-{ix}-0"))
        .find(|sel| drawn(cx, window, sel))
        .expect("the Connect button");
    reveal(cx, window, &connect);
    let b = bounds(cx, window, &connect);
    assert!(
        (b.left() - strip.left()).abs() <= px(24.0),
        "Connect starts with the view: {b:?} vs the strip {strip:?}"
    );
    click(cx, window, &connect);
    assert!(
        drawn(cx, window, "int-inline-form"),
        "the connect form opens"
    );
}
