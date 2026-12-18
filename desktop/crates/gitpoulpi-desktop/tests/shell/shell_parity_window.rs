//! The window's shell against the terminal UI, driven by real clicks and keys on the headless window: the
//! toolbar's buttons and split arrows, the title bar, the tab bar, the Home tab (title, buttons, search line,
//! per-row buttons, column order, key hints) and the command palette (full-width rows, aligned shortcut, the
//! `[k]` button, dimmed unavailable rows, the reason band).

use crate::tabs_common;

use std::path::Path;

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::panels::home::model::{Row, Section};
use gpui_kit::{px, size};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext,
};
use tabs_common::*;

fn sim<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, window: AnyWindowHandle, event: E) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(event);
    v.run_until_parked();
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn must(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Bounds<Pixels> {
    draw(cx, window);
    bounds(cx, window, id).unwrap_or_else(|| panic!("{id} is drawn"))
}

fn click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        },
    );
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) {
    let at = must(cx, window, id).center();
    click_at(cx, window, at);
}

fn fake_repo(parent: &Path, name: &str) -> std::path::PathBuf {
    let p = parent.join(name);
    std::fs::create_dir_all(p.join(".git")).unwrap();
    p
}

/// A start outside any repository on a config folder that remembers `tabs`, with `fav` starred.
fn home_with(cx: &mut TestAppContext, tabs: &[&Path], fav: &[&Path]) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    for t in tabs {
        store.open(t, false);
    }
    for f in fav {
        store.toggle_favorite(f);
    }
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

// -- G1: the toolbar ----------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_toolbar_is_the_terminal_uis_buttons_in_order_with_split_arrows(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    draw(cx, w.window);

    // Undo Redo Pull Push Branch Tag Stash Pop Search, left to right.
    let order = [
        "tb-undo",
        "tb-redo",
        "tb-pull",
        "tb-push",
        "tb-branch",
        "tb-tag",
        "tb-stash",
        "tb-pop",
        "tb-search",
    ];
    let mut last = -1.0_f32;
    for id in order {
        let b = bounds(cx, w.window, id).unwrap_or_else(|| panic!("{id} is drawn"));
        assert!(
            b.origin.x.as_f32() > last,
            "{id} is right of the previous button"
        );
        last = b.origin.x.as_f32();
    }
    // No Fetch (it lives in Pull's menu), no LFS in a repository that does not use it, no Flow without a
    // workflow.
    for id in ["tb-fetch", "tb-lfs", "tb-flow"] {
        assert!(bounds(cx, w.window, id).is_none(), "{id} is not on the bar");
    }
    // Undo, Pull and Push carry an arrow of their own.
    for id in ["tb-pull-arrow", "tb-push-arrow"] {
        let b = bounds(cx, w.window, id).unwrap_or_else(|| panic!("{id} is drawn"));
        let button = bounds(cx, w.window, &id.replace("-arrow", "")).unwrap();
        assert!(b.origin.x >= button.origin.x + button.size.width - px(1.0));
    }

    // The Pull arrow opens the pull dropdown (a menu, see below), not a pull and not a question.
    click(cx, w.window, "tb-pull-arrow");
    draw(cx, w.window);
    assert!(!dialog_open(cx, w.window), "the Pull arrow opens a menu");
    assert!(bounds(cx, w.window, "tb-pull-row-0").is_some());
    press(cx, w.window, "escape");
    // The Branch button names the branch inline in the Log (no form), as the terminal UI does.
    click(cx, w.window, "tb-branch");
    assert!(!dialog_open(cx, w.window), "no form");
    assert!(
        w.ws(cx, 0)
            .read_with(cx, |ws, cx| ws.log.read(cx).inline_name_open()),
        "Branch opens the inline box"
    );
    press(cx, w.window, "escape");
}

// -- G3: the title ------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_title_carries_the_build_hash_the_path_and_open_in_only_on_a_repository(
    cx: &mut TestAppContext,
) {
    let label = gitpoulpi_desktop::app::version_label();
    assert!(
        label.starts_with(concat!("v", env!("CARGO_PKG_VERSION"))),
        "{label}"
    );
    if let Some(hash) = option_env!("GITPOULPI_GIT_HASH") {
        assert_eq!(
            label,
            format!("v{} ({hash})", env!("CARGO_PKG_VERSION")),
            "a development build shows its short hash"
        );
    }

    let work = tempfile::tempdir().unwrap();
    let a = repo_with(1);
    let _ = work;
    let (w, _o) = home_with(cx, &[a.root()], &[]);
    assert_eq!(w.active(cx), Which::Home);
    draw(cx, w.window);
    // With no repository tab on screen the title names the section after the `--`, as it names a path
    // (falsified: with `(no repository)` back the probes below are not drawn).
    let home = format!(
        "title-place:{}",
        gitpoulpi_i18n::msg::settings_value::STARTUP_HOME.get()
    );
    assert!(
        bounds(cx, w.window, &home).is_some(),
        "the Home names itself in the title"
    );
    w.activate(cx, Which::Radar);
    draw(cx, w.window);
    let radar = format!("title-place:{}", gitpoulpi_i18n::msg::radar::TITLE.get());
    assert!(
        bounds(cx, w.window, &radar).is_some(),
        "the Radar names itself in the title"
    );
    w.activate(cx, Which::Home);
    draw(cx, w.window);
    assert!(
        bounds(cx, w.window, "title-open-in").is_none(),
        "no Open in without a repository"
    );
    w.open_path(cx, a.root());
    wait_until(cx, "the tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    // Room for the whole path and Open in, however long the temp folder makes the fixture's path.
    crate::gesture_common::widen_for(cx, w.window, a.root());
    draw(cx, w.window);
    assert!(bounds(cx, w.window, "title-path").is_some());
    let open_in = must(cx, w.window, "title-open-in");
    let path = must(cx, w.window, "title-path");
    assert!(
        open_in.origin.x > path.origin.x + path.size.width - px(1.0),
        "Open in follows the path"
    );
}

// -- G2: the tab bar ----------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_tab_bar_keeps_its_ellipsis_at_the_far_right_and_the_arrows_only_when_the_tabs_overflow(
    cx: &mut TestAppContext,
) {
    let (a, b) = (repo_with(1), repo_with(1));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    wait_until(cx, "two tabs", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 2
    });
    draw(cx, w.window);
    draw(cx, w.window);
    for id in ["tab-left", "tab-right"] {
        assert!(
            bounds(cx, w.window, id).is_none(),
            "{id} is only drawn when tabs overflow (the terminal UI's rule)"
        );
    }
    let last = must(cx, w.window, "tab-1");
    let plus = must(cx, w.window, "tab-new");
    assert!(
        plus.origin.x >= last.origin.x + last.size.width - px(1.0)
            && plus.origin.x - (last.origin.x + last.size.width) < px(40.0),
        "the + sits right after the last tab: {plus:?} / {last:?}"
    );
    // The `...` (the tab list) is always there, at the bar's far right end, past the +.
    let at_far_right = |cx: &mut TestAppContext, width: f32| {
        let list = must(cx, w.window, "tab-list");
        let plus = must(cx, w.window, "tab-new");
        assert!(
            list.origin.x >= plus.origin.x + plus.size.width,
            "the `...` comes after the +: {list:?} / {plus:?}"
        );
        let end = list.origin.x + list.size.width;
        assert!(
            end <= px(width) && (px(width) - end) < px(12.0),
            "the `...` ends at the bar's right end, inside the window ({width}): {list:?}"
        );
    };
    let wide = window_width(cx, &w);
    at_far_right(cx, wide);

    // A narrow window: the tabs scroll between two arrows; the `...` is still at the end and opens the picker.
    // Narrow, yet wide enough for the bar's fixed controls (the house, the Radar tab, the arrows, the + and
    // the `...`).
    const NARROW: f32 = 300.0;
    let v = VisualTestContext::from_window(w.window, cx);
    v.simulate_resize(size(px(NARROW), px(600.0)));
    draw(cx, w.window);
    draw(cx, w.window);
    for id in ["tab-left", "tab-right", "tab-list"] {
        assert!(
            bounds(cx, w.window, id).is_some(),
            "{id} is drawn once the tabs overflow"
        );
    }
    let right = must(cx, w.window, "tab-right");
    let plus = must(cx, w.window, "tab-new");
    let list = must(cx, w.window, "tab-list");
    assert!(
        right.origin.x < plus.origin.x && plus.origin.x < list.origin.x,
        "order: the arrows, the +, then the `...`"
    );
    at_far_right(cx, NARROW);
    // The `...` opens the searchable tab list (a picker dialog).
    click(cx, w.window, "tab-list");
    assert!(dialog_open(cx, w.window), "the `...` opens the tab list");
    press(cx, w.window, "escape");
}
// The command palette's button is in the title bar (`title_bar_hover_window.rs`).

/// The window's width now.
fn window_width(cx: &mut TestAppContext, w: &Win) -> f32 {
    cx.update_window(w.window, |_, window, _| {
        window.viewport_size().width.as_f32()
    })
    .unwrap()
}

// -- H1: the Home -------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_home_has_the_terminal_uis_layout_rows_buttons_columns_and_key_hints(
    cx: &mut TestAppContext,
) {
    let work = tempfile::tempdir().unwrap();
    let a = fake_repo(work.path(), "alpha");
    let b = fake_repo(work.path(), "beta");
    let missing = work.path().join("gone");
    std::fs::create_dir_all(missing.join(".git")).unwrap();
    let (w, _o) = home_with(cx, &[&a], &[&b, &missing]);
    std::fs::remove_dir_all(&missing).unwrap();
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    home.update(cx, |h, cx| h.reload(cx));
    draw(cx, w.window);

    // Title, then the buttons line, then the search line (its own), top to bottom.
    let title = must(cx, w.window, "home-title");
    // Bold as the terminal UI's page title and section headers (`repo_manager/render.rs`).
    assert!(crate::gesture_common::is_bold(cx, w.window, "home-title"));
    assert!(crate::gesture_common::is_bold(
        cx,
        w.window,
        "home-section-title-0"
    ));
    let browse = must(cx, w.window, "home-browse");
    let search = must(cx, w.window, "home-search-row");
    assert!(title.origin.y < browse.origin.y && browse.origin.y < search.origin.y);
    let clone = must(cx, w.window, "home-clone");
    let init = must(cx, w.window, "home-init");
    let collapse = must(cx, w.window, "home-collapse");
    let expand = must(cx, w.window, "home-expand");
    assert!(browse.origin.x < clone.origin.x && clone.origin.x < init.origin.x);
    assert!(
        init.origin.x < collapse.origin.x && collapse.origin.x < expand.origin.x,
        "Collapse all and Expand all are at the far end"
    );
    assert_eq!(
        collapse.origin.y, browse.origin.y,
        "one line of buttons: Browse Clone Init ... Collapse Expand"
    );

    // Every row of every section carries its buttons without a hover, columns in the terminal UI's order.
    let rows = home.read_with(cx, |h, _| h.model.rows());
    let mut seen_repo_rows = 0;
    for (ix, row) in rows.iter().enumerate() {
        let Row::Repo { section, repo } = *row else {
            continue;
        };
        seen_repo_rows += 1;
        let (name, exists) = home.read_with(cx, |h, _| {
            (h.model.repos[repo].name.clone(), h.model.repos[repo].exists)
        });
        assert!(
            bounds(cx, w.window, &format!("home-menu-{ix}")).is_some(),
            "{name} in {section:?} has its menu button"
        );
        let has_open = bounds(cx, w.window, &format!("home-open-{ix}")).is_some();
        assert_eq!(
            has_open, exists,
            "{name}: Open/Switch only for a folder that exists"
        );
        let has_close = bounds(cx, w.window, &format!("home-close-{ix}")).is_some();
        let want_close = match section {
            Section::Open | Section::Recent | Section::All => true,
            Section::Favorites => !exists,
        };
        assert_eq!(has_close, want_close, "{name} in {section:?}: Close/Remove");
        let mut x = |what: &str| {
            bounds(cx, w.window, &format!("home-{what}-{ix}"))
                .unwrap_or_else(|| panic!("home-{what}-{ix} is drawn"))
                .origin
                .x
        };
        let (n, o, br, ch, p) = (x("name"), x("owner"), x("branch"), x("changes"), x("path"));
        assert!(
            n < o && o < br && br < ch && ch < p,
            "{name}: name, owner (fx), branch, changes, path"
        );
    }
    assert!(seen_repo_rows >= 5, "open + favorites + recent + all rows");

    // The footer's key hints, the terminal UI's list and order.
    let hints = gitpoulpi_desktop::panels::home::view::footer_hints();
    let labels: Vec<&str> = hints.iter().map(|(_, l)| l.as_str()).collect();
    use gitpoulpi_i18n::msg::{dialog, home};
    assert_eq!(
        labels,
        [
            dialog::HINT_OPEN.get(),
            home::HINT_FAVORITE.get(),
            home::HINT_CLOSE_REMOVE.get(),
            home::HINT_MENU.get(),
            home::HINT_SEARCH.get(),
            home::HINT_FOLD.get(),
            home::HINT_BACK.get(),
            home::HINT_QUIT.get(),
        ]
    );
    assert!(bounds(cx, w.window, "home-hints").is_some());
}

/// The page ends on its key hints, as the terminal UI's does: no line of its own for the session under
/// them. A repository's branch is in the local branches' green (`refs.local`), not the accent.
#[gpui_kit::test]
fn the_home_ends_on_its_hints_and_a_branch_is_green(cx: &mut TestAppContext) {
    let repo = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let (w, _o) = home_with(cx, &[repo.root()], &[]);
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    home.update(cx, |h, cx| h.reload(cx));
    let row = (0..200)
        .find_map(|_| {
            draw(cx, w.window);
            let found = home.read_with(cx, |h, _| {
                h.model.rows().iter().position(|r| match *r {
                    Row::Repo { repo, .. } => h.model.repos[repo].facts.is_some(),
                    _ => false,
                })
            });
            if found.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            found
        })
        .expect("the repository was probed");
    let skin = crate::gesture_common::window_skin(cx);
    let color = crate::gesture_common::text_color_of(cx, w.window, &format!("home-branch-{row}"));
    assert_eq!(
        color, skin.local,
        "the branch is in the local branches' colour"
    );
    assert!(
        bounds(cx, w.window, "home-status").is_none(),
        "no session line under the hints"
    );
    let hints = must(cx, w.window, "home-hints");
    let view = cx
        .update_window(w.window, |_, win, _| win.viewport_size())
        .unwrap();
    assert!(
        view.height - hints.bottom() < px(2.0),
        "the hints are the page's last line: {hints:?} in {view:?}"
    );
}

#[gpui_kit::test]
fn the_home_row_buttons_work_without_a_hover(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(2));
    let (w, _o) = home_with(cx, &[], &[a.root(), b.root()]);
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    draw(cx, w.window);
    let ix = home
        .read_with(cx, |h, _| {
            h.model.rows().iter().position(|r| {
                matches!(r, Row::Repo { section: Section::Favorites, repo }
                    if h.model.repos[*repo].path == b.root())
            })
        })
        .unwrap();
    // The Open button of a favorite opens it in a tab.
    click(cx, w.window, &format!("home-open-{ix}"));
    wait_until(cx, "the tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    // Back on the Home, the row now says Switch and the same button switches to it.
    w.activate(cx, Which::Home);
    draw(cx, w.window);
    let ix = home
        .read_with(cx, |h, _| {
            h.model.rows().iter().position(|r| {
                matches!(r, Row::Repo { section: Section::Open, repo }
                    if h.model.repos[*repo].path == b.root())
            })
        })
        .unwrap();
    click(cx, w.window, &format!("home-open-{ix}"));
    assert_eq!(w.active(cx), Which::Repo(0));
    // And its menu button opens the row's menu.
    w.activate(cx, Which::Home);
    draw(cx, w.window);
    click(cx, w.window, &format!("home-menu-{ix}"));
    assert!(
        w.shell.read_with(cx, |s, _| s.tab_menu().is_some()),
        "the row's menu button opens its menu"
    );
    press(cx, w.window, "escape");
    // Close on the open row closes the tab.
    draw(cx, w.window);
    click(cx, w.window, &format!("home-close-{ix}"));
    wait_until(cx, "the tab to close", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 0 || dialog_open(cx, w.window)
    });
}

// -- P1: the palette ----------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_palette_rows_span_the_list_align_their_shortcut_dim_unavailable_rows_and_offer_the_key_button(
    cx: &mut TestAppContext,
) {
    let (w, _o) = home_with(cx, &[], &[]);
    w.run(cx, "global.palette");
    let picker = cx
        .update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
        .expect("the palette is open");
    assert!(picker.read_with(cx, |p, _| p.is_palette()));
    cx.update_window(w.window, |_, window, cx| {
        picker.update(cx, |p, cx| p.set_query("git: push", window, cx))
    })
    .unwrap();
    draw(cx, w.window);

    // Rows run the whole width of the list: the selection highlights the full row.
    let r0 = must(cx, w.window, "pick-row-0");
    let r1 = must(cx, w.window, "pick-row-1");
    assert_eq!(r0.size.width, r1.size.width);
    assert!(r0.size.width > px(500.0), "a full-width row: {r0:?}");

    // `Git: Push` is the first match; at the Home it cannot run: dimmed, with the reason under the list.
    let (label, dim, footer) = picker.read_with(cx, |p, _| {
        (
            p.selected_label().unwrap().to_string(),
            p.rows()[0].dim,
            p.footer_text().map(|t| t.to_string()),
        )
    });
    assert_eq!(label, "Git: Push");
    assert!(
        dim,
        "a command that needs a repository is dimmed on the Home"
    );
    let footer = footer.expect("a reason band");
    assert!(
        footer.starts_with('\u{26A0}')
            && footer.contains(gitpoulpi_i18n::msg::palette::WHY_NEEDS_REPOSITORY.get()),
        "{footer:?}"
    );

    // The shortcut sits at the right, then the `[k]` button at the very end of the row, drawn as a small
    // keyboard icon (falsified: with the `[k]` text back, no icon is drawn).
    let key = must(cx, w.window, "pick-key-0");
    let icon = must(cx, w.window, "pick-key-icon-0");
    assert!(
        icon.size.width > px(0.0)
            && icon.size.width <= key.size.width
            && icon.origin.x >= key.origin.x,
        "the keyboard icon sits in the button: {icon:?} / {key:?}"
    );
    assert!(
        (r0.origin.x + r0.size.width - (key.origin.x + key.size.width)).abs() < px(16.0),
        "the [k] button ends the row: {key:?} / {r0:?}"
    );

    // Down moves the selection (and the reason band follows it).
    press(cx, w.window, "down");
    assert_eq!(picker.read_with(cx, |p, _| p.selected()), 1);

    // A real click on the `[k]` button of the first row opens the shortcut form in Settings.
    click(cx, w.window, "pick-key-0");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::settings::current(cx))
            .is_some(),
        "the [k] button opens Settings on the row's shortcut"
    );
}

#[gpui_kit::test]
fn the_palette_header_counts_the_whole_catalogue_as_the_terminal_ui_does(cx: &mut TestAppContext) {
    let (w, _o) = home_with(cx, &[], &[]);
    w.run(cx, "global.palette");
    let picker = cx
        .update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
        .expect("the palette is open");
    let total = cx.update(|_| gitpoulpi_desktop::commands::palette::title_total());
    let (title, listed) = picker.read_with(cx, |p, _| (p.title_text(), p.rows().len()));
    assert_eq!(
        title,
        gitpoulpi_i18n::msg::palette::title(listed as u64, total as u64),
        "`Command Palette (listed/total)`, the total being every row an empty query can list"
    );
    assert!(listed > 500);
    assert!(listed <= total, "{title}");
}

// -- leftovers: the Home footer follows the search box, the Pull and Push dropdowns ------------------------

#[gpui_kit::test]
fn the_home_footer_hints_switch_while_the_search_box_has_the_keyboard(cx: &mut TestAppContext) {
    let a = repo_with(2);
    let (w, _o) = home_with(cx, &[], &[a.root()]);
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    draw(cx, w.window);
    assert!(
        bounds(cx, w.window, "home-hint-Space").is_some(),
        "the list's hints"
    );
    assert!(bounds(cx, w.window, "home-hint-type").is_none());
    // A click in the search box puts the keyboard there: type, Enter opens the best match, Esc leaves.
    click(cx, w.window, "home-search");
    draw(cx, w.window);
    assert!(
        cx.update_window(w.window, |_, window, cx| home
            .read(cx)
            .search_focused(window, cx))
            .unwrap(),
        "the click focused the search box"
    );
    draw(cx, w.window);
    for key in [
        gitpoulpi_i18n::msg::home::HINT_TYPE.get().to_string(),
        "Enter".to_string(),
        "Esc".to_string(),
    ] {
        assert!(
            bounds(cx, w.window, &format!("home-hint-{key}")).is_some(),
            "`{key}` is a hint of the focused search"
        );
    }
    assert!(
        bounds(cx, w.window, "home-hint-Space").is_none(),
        "the list's hints are gone"
    );
    // Escape leaves the search: the list's hints come back.
    cx.update_window(w.window, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    draw(cx, w.window);
    assert!(
        bounds(cx, w.window, "home-hint-Space").is_some(),
        "the list's hints are back"
    );
    assert!(bounds(cx, w.window, "home-hint-type").is_none());
}

#[gpui_kit::test]
fn the_pull_arrow_opens_the_terminal_uis_menu_and_a_row_runs(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    draw(cx, w.window);
    click(cx, w.window, "tb-pull-arrow");
    draw(cx, w.window);
    assert!(!dialog_open(cx, w.window), "a menu, not a question");
    // Fetch All, the three modes, a separator, Pull all branches and the two other modes (row 4 is the rule).
    for ix in [0, 1, 2, 3, 5, 6, 7] {
        assert!(
            bounds(cx, w.window, &format!("tb-pull-row-{ix}")).is_some(),
            "row {ix} of the Pull menu"
        );
    }
    assert!(bounds(cx, w.window, "tb-pull-row-8").is_none());
    // A row is a real command: Fetch All.
    click(cx, w.window, "tb-pull-row-0");
    wait_until(cx, "the fetch to be said", |cx| {
        notice(cx).to_lowercase().contains("fetch")
    });
}

/// A dropdown row that explains itself shows its tip at the side of the menu, never over the rows (the
/// terminal's `RemoteMenuRow` tooltip), while the pointer is on the row and only then.
#[gpui_kit::test]
fn a_pull_row_shows_its_tip_beside_the_menu_while_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    draw(cx, w.window);
    click(cx, w.window, "tb-pull-arrow");
    draw(cx, w.window);
    assert!(
        bounds(cx, w.window, "tb-pull-tip-0").is_none(),
        "no tip until the pointer is on a row"
    );
    // Fetch All is row 0 and has a tip.
    let row = bounds(cx, w.window, "tb-pull-row-0").expect("the row");
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    v.simulate_mouse_move(row.center(), None, gpui_kit::Modifiers::default());
    draw(cx, w.window);
    draw(cx, w.window);
    let tip = bounds(cx, w.window, "tb-pull-tip-0").expect("the tip is drawn on hover");
    assert!(
        tip.left() >= row.right() || tip.right() <= row.left(),
        "beside the row, not over it: {tip:?} / {row:?}"
    );
    // The other rows stay uncovered: the tip does not overlap any row's box.
    for ix in [1, 2, 3, 5, 6, 7] {
        let other = bounds(cx, w.window, &format!("tb-pull-row-{ix}")).expect("a row");
        let apart = tip.left() >= other.right()
            || tip.right() <= other.left()
            || tip.bottom() <= other.top()
            || tip.top() >= other.bottom();
        assert!(apart, "the tip covers row {ix}: {tip:?} / {other:?}");
    }
    // The pointer leaves the row: the tip goes.
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    v.simulate_mouse_move(
        gpui_kit::point(px(2.0), px(2.0)),
        None,
        gpui_kit::Modifiers::default(),
    );
    draw(cx, w.window);
    draw(cx, w.window);
    assert!(bounds(cx, w.window, "tb-pull-tip-0").is_none());
}

/// The tip's box is as wide as its text is set in the font (plus its padding and border), measured, not a
/// width guessed from the number of characters. A short text stays under the 360 px cap, so the width is the
/// font's: two texts of the same length differ, and the old estimate (7 px a character plus 24) is not it.
#[gpui_kit::test]
fn a_dropdown_tip_is_as_wide_as_its_text_measured_in_the_font(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    draw(cx, w.window);
    let (copy, set) = cx
        .update_window(w.window, |_, window, _| {
            let font = window.text_style().font();
            let run = gpui_kit::TextRun {
                len: 4,
                font,
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let set = window
                .text_system()
                .shape_line("Copy".into(), window.rem_size() * 0.75, &[run], None)
                .width;
            (gitpoulpi_desktop::app::tip_box_width(window, "Copy"), set)
        })
        .unwrap();
    // Under the 360 px cap, the box is the text as the font sets it plus 8 px of padding and a pixel of
    // border on each side, whatever the number of characters.
    assert!(
        (copy - (set + px(18.0))).abs() <= px(1.5),
        "{copy:?} for a text set {set:?} wide"
    );
    let guessed = px(4.0 * 7.0 + 24.0);
    assert!(
        (copy - guessed).abs() > px(1.0),
        "not the character count's guess: {copy:?}"
    );
    // And the real tip of a dropdown row is that width when it is under the cap.
    click(cx, w.window, "tb-pull-arrow");
    draw(cx, w.window);
    let row = bounds(cx, w.window, "tb-pull-row-0").expect("the row");
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    v.simulate_mouse_move(row.center(), None, gpui_kit::Modifiers::default());
    draw(cx, w.window);
    draw(cx, w.window);
    let tip = bounds(cx, w.window, "tb-pull-tip-0").expect("the tip is drawn on hover");
    assert!(tip.size.width <= px(360.0) + px(1.0));
}

#[gpui_kit::test]
fn the_push_arrow_with_no_remote_says_why_in_its_menu(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    draw(cx, w.window);
    click(cx, w.window, "tb-push-arrow");
    draw(cx, w.window);
    assert!(!dialog_open(cx, w.window), "a menu, not a question");
    assert!(
        bounds(cx, w.window, "tb-push-row-0").is_none(),
        "no remote: no row to run, only the reason"
    );
}
