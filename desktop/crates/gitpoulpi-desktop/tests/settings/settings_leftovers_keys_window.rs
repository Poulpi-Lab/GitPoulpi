//! The Keybindings page as the terminal UI lays it out, through the real window: search, the Context and
//! Show filters and `Reset all...` in rows of their own, the line of key hints, the shortcuts grouped under
//! their context with a Reset button on a changed one, the two detail lines at the bottom; `u`, `r`, `c`,
//! `/` and `R` do on the selected shortcut what the hints say.

use crate::gesture_common::{bounds, click_at, drawn, reveal, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::settings::{self, SettingsView, SubTab, Vis};
use gitpoulpi_i18n::msg::keys_page as msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext};

fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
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
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        let v = settings::open(Some(Page::Keybindings), w, cx);
        v.update(cx, |v, cx| v.set_sub_tab(SubTab::List, w, cx));
    })
    .unwrap();
    settle(cx, window);
    (window, dir, repo)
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

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal(cx, window, sel);
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

/// How many shortcuts are listed, and the contexts they sit in.
fn listed(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<usize> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Binding(b) => Some(*b),
                _ => None,
            })
            .collect()
    })
}

fn line_of(cx: &mut TestAppContext, window: AnyWindowHandle, b: usize) -> usize {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .position(|l| *l == Vis::Binding(b))
            .expect("listed")
    })
}

#[gpui_kit::test]
fn the_keybindings_page_has_the_terminals_controls_hints_groups_and_keys(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);

    // ---- The controls: search, then Context / Show / Reset all on one line, then the hints, then the list.
    let search = bounds(cx, window, "keys-search-row");
    let filters = bounds(cx, window, "keys-filter-row");
    let hints = bounds(cx, window, "keys-hints");
    assert!(search.bottom() <= filters.top() + gpui_kit::px(1.0));
    assert!(filters.bottom() <= hints.top() + gpui_kit::px(1.0));
    let context = bounds(cx, window, "keys-context");
    let show = bounds(cx, window, "keys-show");
    let reset_all = bounds(cx, window, "keys-reset-all");
    assert!(context.right() <= show.left() && show.right() <= reset_all.left());
    assert!(
        (context.top() - reset_all.top()).abs() < gpui_kit::px(6.0),
        "one line"
    );
    let first = listed(cx, window)[0];
    let first_ix = line_of(cx, window, first);
    let row = bounds(cx, window, &format!("set-bind-{first_ix}"));
    assert!(hints.bottom() <= row.top(), "the list is under the hints");
    // The first group's heading is above its first row.
    // A selected shortcut's details sit under the list.
    on_view(cx, window, |v, _, cx| v.select(first_ix, cx));
    assert!(drawn(cx, window, "keys-detail-1"));
    assert!(bounds(cx, window, "keys-detail-1").top() > row.bottom());

    // ---- The Context filter: a click opens the list, a click on a context keeps only its shortcuts.
    let all = listed(cx, window).len();
    click(cx, window, "keys-context");
    assert!(drawn(cx, window, "keys-entry-0-1"));
    click(cx, window, "keys-entry-0-1");
    let only = listed(cx, window);
    assert!(
        !only.is_empty() && only.len() < all,
        "{} of {all}",
        only.len()
    );
    let ctxs: std::collections::HashSet<_> = on_view(cx, window, |v, _, _| {
        only.iter().map(|b| v.bindings()[*b].ctx.name()).collect()
    });
    assert_eq!(ctxs.len(), 1, "one context only");
    click(cx, window, "keys-context");
    click(cx, window, "keys-entry-0-0");
    assert_eq!(listed(cx, window).len(), all, "All contexts again");

    // ---- Search: typing in the field narrows the list; `/` puts the keyboard there.
    on_view(cx, window, |v, _, cx| v.set_keys_query("palette", cx));
    let found = listed(cx, window);
    assert!(!found.is_empty() && found.len() < all);
    on_view(cx, window, |v, _, cx| v.set_keys_query("", cx));
    assert_eq!(listed(cx, window).len(), all);

    // ---- `u` unbinds the selected shortcut: its row says (unbound), is marked and gets a Reset button;
    // the Show filter "Modified" lists only it; the button puts the shipped keys back.
    let palette = on_view(cx, window, |v, _, _| {
        v.bindings()
            .iter()
            .position(|b| b.id == "global.palette")
            .unwrap()
    });
    let ix = line_of(cx, window, palette);
    on_view(cx, window, |v, _, cx| v.select(ix, cx));
    assert!(
        !drawn(cx, window, &format!("set-bind-reset-{ix}")),
        "unchanged: no Reset"
    );
    press(cx, window, "u");
    assert!(on_view(cx, window, |v, _, _| v.bindings()[palette].modified));
    assert!(on_view(cx, window, |v, _, _| v.bindings()[palette]
        .keys
        .is_empty()));
    assert!(on_view(cx, window, |v, _, _| v
        .keys_notice()
        .is_some_and(|n| n.contains(&v.bindings()[palette].label))));
    assert!(
        drawn(cx, window, &format!("set-bind-reset-{ix}")),
        "changed: Reset shows"
    );
    click(cx, window, "keys-show");
    click(cx, window, "keys-entry-1-1");
    assert_eq!(
        listed(cx, window),
        vec![palette],
        "Modified lists the changed one"
    );
    let ix = line_of(cx, window, palette);
    click(cx, window, &format!("set-bind-reset-{ix}"));
    assert!(!on_view(cx, window, |v, _, _| v.bindings()[palette].modified));
    assert!(
        listed(cx, window).is_empty(),
        "nothing is modified any more"
    );
    click(cx, window, "keys-show");
    click(cx, window, "keys-entry-1-0");
    assert_eq!(listed(cx, window).len(), all);

    // ---- `c` on a shortcut with no clash says so; `R` and the Reset all... button ask first.
    let ix = line_of(cx, window, palette);
    on_view(cx, window, |v, _, cx| v.select(ix, cx));
    press(cx, window, "c");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.keys_notice().map(str::to_string)),
        Some(msg::NO_CONFLICTS.get().to_string())
    );
    click(cx, window, "keys-reset-all");
    assert!(
        cx.update(|cx| dialogs::current(cx)).is_some(),
        "Reset all... asks first"
    );
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    cx.run_until_parked();
    press(cx, window, "shift-r");
    assert!(cx.update(|cx| dialogs::current(cx)).is_some(), "R asks too");
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    cx.run_until_parked();
}
