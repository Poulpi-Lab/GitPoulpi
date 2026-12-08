//! The Integrations page's right-hand view as the terminal UI lays it out, through the real window: the
//! strip of profile chips with `+ Add profile`, the connected-account card with its buttons, the SSH key
//! block and the Radar block below it, each in the terminal's order and each answering a real click.

use std::sync::Arc;

use crate::gesture_common::{bounds, click_at, drawn, reveal, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::{
    set_list_in_file, Config, ConfigPaths, ConnectedUser, Integration, IntegrationKind,
};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings::integrations::{self, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis, Zone};
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::Focusable as _;
use gpui_kit::{
    px, size, AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext,
    VisualTestContext,
};

fn connected(id: &str, login: &str, name: &str, kind: IntegrationKind, url: &str) -> Integration {
    let mut i = Integration::new(id, kind, url);
    i.user = Some(ConnectedUser {
        login: login.into(),
        name: name.into(),
        id: "1".into(),
    });
    i
}

fn open(
    cx: &mut TestAppContext,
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
    let list = vec![
        connected(
            "gh1",
            "ada",
            "Ada Example",
            IntegrationKind::Github,
            "https://github.com",
        ),
        connected(
            "gh2",
            "grace",
            "",
            IntegrationKind::Github,
            "https://github.com",
        ),
        Integration::new("gh3", IntegrationKind::Github, "https://github.com"),
    ];
    set_list_in_file(&paths.config_file(), "integrations", &list).unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let tokens = Arc::new(InMemoryTokens::default());
    tokens.store("integration:gh1", "ghp-SECRET").unwrap();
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

/// The keys of the page's rows, in order.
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

/// The profile whose account card is shown.
fn card_of(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    keys(cx, window)
        .iter()
        .find_map(|k| k.strip_prefix("@integration:").map(str::to_string))
        .expect("an account card")
}

#[gpui_kit::test]
fn the_integrations_view_has_the_chip_strip_the_account_card_the_ssh_and_radar_blocks(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(cx);

    // ---- The strip: one chip per profile of the product, then `+ Add profile`, on one line.
    let c0 = bounds(cx, window, "int-chip-0");
    let c1 = bounds(cx, window, "int-chip-1");
    let c2 = bounds(cx, window, "int-chip-2");
    let add = bounds(cx, window, "int-add-chip");
    assert!(
        !drawn(cx, window, "int-chip-3"),
        "three profiles, three chips"
    );
    assert!(c0.right() <= c1.left() && c1.right() <= c2.left() && c2.right() <= add.left());
    assert!((c0.top() - add.top()).abs() < px(1.0), "one line");
    // The kind's header is above the strip, the card below it.
    let header = bounds(cx, window, "settings-kind-header");
    let card = bounds(cx, window, "int-card");
    assert!(header.bottom() <= c0.top() + px(1.0), "header, then strip");
    assert!(c0.bottom() <= card.top() + px(1.0), "strip, then card");

    // ---- The card: the focus profile only (the first connected one), its account line first, then the
    // facts, then the three buttons on one line.
    assert_eq!(card_of(cx, window), "gh1");
    assert_eq!(
        keys(cx, window)
            .iter()
            .filter(|k| k.starts_with("@integration:"))
            .count(),
        1,
        "one card, not one line per profile"
    );
    let who = bounds(cx, window, "int-card-who");
    assert!(who.top() <= card.top() + px(2.0));
    let mut b = Vec::new();
    for n in 0..4 {
        if drawn(cx, window, &format!("int-card-btn-{n}")) {
            b.push(bounds(cx, window, &format!("int-card-btn-{n}")));
        }
    }
    assert_eq!(b.len(), 3, "Edit, Disconnect, Remove");
    assert!(b.windows(2).all(|w| w[0].right() <= w[1].left()));
    assert!(b.iter().all(|x| (x.top() - b[0].top()).abs() < px(1.0)));
    assert!(who.bottom() < b[0].top(), "the buttons are under the facts");

    // ---- SSH then Radar under the card, in the terminal's order.
    let k = keys(cx, window);
    let at = |prefix: &str| k.iter().position(|x| x.starts_with(prefix)).unwrap();
    assert!(at("@integration:") < at("@int-head:ssh:"));
    assert!(at("@int-head:ssh:") < at("@ssh:"));
    assert!(at("@ssh:") < at("@int-head:radar:"));
    assert!(at("@int-head:radar:") < at("@radar:gh1:review_requests"));
    assert!(at("@radar:gh1:open_requests") < at("@radar:gh1:include_drafts"));
    assert!(at("@radar:gh1:assigned_issues") < at("@radar:gh1:namespaces"));
    assert!(at("@radar:gh1:namespaces") < at("@radar:gh1:namespaces_regex"));
    assert!(at("@radar:gh1:namespaces_regex") < at("@radar:gh1:review_mode"));
    // The switches are one under the other, the Namespaces field and the choice under their labels.
    reveal(cx, window, "int-field-review_mode");
    let review = bounds(cx, window, "int-check-review_requests");
    let open_r = bounds(cx, window, "int-check-open_requests");
    let ns = bounds(cx, window, "int-field-namespaces");
    let mode = bounds(cx, window, "int-field-review_mode");
    assert!(review.bottom() <= open_r.top() + px(1.0));
    assert!(open_r.bottom() < ns.top());
    assert!(ns.bottom() <= mode.top() + px(60.0));
    let card = bounds(cx, window, "int-card");
    assert!(card.bottom() < review.top());

    // ---- A real click on a Radar switch writes the profile's options.
    let before = config(&paths).integrations[0]
        .radar_options()
        .include_drafts;
    click(cx, window, "int-check-include_drafts");
    assert_eq!(
        config(&paths).integrations[0]
            .radar_options()
            .include_drafts,
        !before,
        "the click flipped the switch"
    );

    // ---- A click on another chip shows that profile's card (the profile in focus follows the chip).
    click(cx, window, "int-chip-1");
    assert_eq!(card_of(cx, window), "gh2");
    assert!(keys(cx, window)
        .iter()
        .any(|k| k.starts_with("@radar:gh2:")));
    // A profile that was never connected has its card without the account.
    click(cx, window, "int-chip-2");
    assert_eq!(card_of(cx, window), "gh3");
    assert!(
        !keys(cx, window).iter().any(|k| k.starts_with("@radar:")),
        "no Radar for a profile that is not connected"
    );

    // ---- The keyboard walks the chips: on the strip Right moves to the next one, Left back.
    on_view(cx, window, |v, _, cx| {
        let ix = v
            .visible()
            .iter()
            .position(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).is_some_and(|it| {
                    it.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("@integration-add:"))
                        && it.row.label == gitpoulpi_i18n::msg::integrations::ADD_PROFILE.get()
                }),
                _ => false,
            })
            .expect("the strip row");
        v.select_row(ix, cx);
        assert_eq!(v.zone(), Zone::Rows);
    });
    press(cx, window, "left");
    assert_eq!(card_of(cx, window), "gh2");
    press(cx, window, "left");
    assert_eq!(card_of(cx, window), "gh1");
    press(cx, window, "right");
    assert_eq!(card_of(cx, window), "gh2");

    // ---- `+ Add profile` is a chip too: a click opens the connect form of the product.
    click(cx, window, "int-add-chip");
    assert!(cx.update(|cx| form_dialog::current(cx)).is_some());
    press(cx, window, "escape");

    // ---- A narrow window: the strip wraps instead of running off the right edge, the card stays inside.
    {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(size(px(760.0), px(900.0)));
    }
    settle(cx, window);
    let edge = px(760.0);
    for sel in ["int-chip-0", "int-add-chip", "int-card"] {
        assert!(
            bounds(cx, window, sel).right() <= edge,
            "`{sel}` stays inside a 760 px window"
        );
    }
}

/// The Radar's Namespaces row holds several lines like the terminal's text area: Enter adds a line, a
/// pasted newline is kept, and the lines are written when the keyboard leaves the area.
#[gpui_kit::test]
fn the_radar_namespaces_row_is_a_several_line_area(cx: &mut TestAppContext) {
    let (window, paths, _dir, _repo) = open(cx);
    reveal(cx, window, "int-field-namespaces");
    let ns = bounds(cx, window, "int-field-namespaces");
    // The area shows the terminal's four rows, not one.
    assert!(
        ns.size.height > px(60.0),
        "four visible rows, got {:?}",
        ns.size.height
    );
    click(cx, window, "int-field-namespaces");
    let key = "@radar:gh1:namespaces";
    let focused = on_view(cx, window, |v, w, cx| {
        v.area_of(key)
            .map(|a| a.read(cx).focus_handle(cx).is_focused(w))
    });
    assert_eq!(focused, Some(true), "a click on the field focuses the area");
    cx.simulate_input(window, "alpha");
    press(cx, window, "enter");
    cx.simulate_input(window, "beta");
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("gamma\r\ndelta".into()))
    });
    press(cx, window, "ctrl-v");
    let text = on_view(cx, window, |v, _, cx| {
        v.area_of(key).map(|a| a.read(cx).value().to_string())
    });
    assert_eq!(text.as_deref(), Some("alpha\nbetagamma\ndelta"));
    // Nothing is written while the keyboard is in the area; it is when it leaves.
    assert!(config(&paths).integrations[0]
        .radar_options()
        .namespaces
        .is_empty());
    click(cx, window, "int-check-include_drafts");
    assert_eq!(
        config(&paths).integrations[0].radar_options().namespaces,
        vec!["alpha", "betagamma", "delta"]
    );
}

/// The page's keys one by one, as the terminal UI's (`integrations.*`): on a profile `o` opens its token
/// page, `e` its form, `d` asks first, `a` opens an empty form; on a product with no profile `o` opens the
/// product's token page from its empty form, and `e` and `d` do nothing.
#[gpui_kit::test]
fn every_integrations_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    use crate::commit_ops_common::dialog_open;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _paths, _dir, _repo) = open(cx);
    let form_open = |cx: &mut TestAppContext| cx.update(|cx| form_dialog::current(cx)).is_some();
    let message = |cx: &mut TestAppContext| {
        on_view(cx, window, |v, _, _| v.message().map(|m| m.text.clone()))
    };
    // On the focus profile (gh1).
    press(cx, window, "o");
    let url = cx.opened_url().expect("o opened the token page");
    assert!(url.starts_with("https://github.com/"), "{url}");
    press(cx, window, "e");
    assert!(form_open(cx), "e opens the profile's form");
    press(cx, window, "escape");
    assert!(!form_open(cx));
    press(cx, window, "d");
    assert!(dialog_open(cx, window), "d asks before removing");
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    press(cx, window, "a");
    assert!(form_open(cx), "a opens an empty form");
    press(cx, window, "escape");
    assert!(!form_open(cx));
    // A product with no profile.
    on_view(cx, window, |v, _, cx| {
        v.select_kind(IntegrationKind::Gitlab, cx)
    });
    let before = message(cx);
    let sel = on_view(cx, window, |v, _, _| v.selected_profile());
    assert_eq!(sel, None, "no GitLab profile");
    assert!(!form_open(cx) && !dialog_open(cx, window), "before e");
    press(cx, window, "e");
    assert!(!form_open(cx) && !dialog_open(cx, window), "e");
    press(cx, window, "d");
    assert!(!form_open(cx) && !dialog_open(cx, window));
    assert_eq!(message(cx), before, "e and d say nothing without a profile");
    // `o` opens the product's token page from its empty form (GitLab: gitlab.com).
    press(cx, window, "o");
    let url = cx.opened_url().expect("o opened the token page");
    assert!(url.starts_with("https://gitlab.com/"), "{url}");
}

/// Down through a profile's rows keeps the selected row in view, as the terminal UI scrolls its card:
/// the rows of the block are one item of the list, so they are brought into view by their own bounds.
/// Falsified: without the reveal, the selection goes under the window's bottom edge.
#[gpui_kit::test]
fn down_through_a_profiles_rows_keeps_the_selected_row_in_view(cx: &mut TestAppContext) {
    let (window, _paths, _dir, _repo) = open(cx);
    {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(size(px(1200.0), px(560.0)));
    }
    settle(cx, window);
    on_view(cx, window, |v, w, cx| v.focus_profile("gh1", false, w, cx));
    let mut radar = false;
    for _ in 0..12 {
        press(cx, window, "down");
        settle(cx, window);
        let key = on_view(cx, window, |v, _, _| v.selected_key()).unwrap_or_default();
        radar |= key.starts_with("@radar:");
        let row = bounds(cx, window, "settings-block-selected");
        let rows = bounds(cx, window, "settings-rows");
        assert!(
            row.top() >= rows.top() - px(1.0) && row.bottom() <= rows.bottom() + px(1.0),
            "{key} at {row:?} outside {rows:?}"
        );
    }
    assert!(radar, "the moves reached the Radar block, low in the card");
}
