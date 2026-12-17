//! Ctrl+V and Shift+Insert into the search line of a list that filters (the About colour list), with the
//! terminal UI's rules (`about::paste`, `Combo::paste`: one line, control characters dropped).

use crate::gesture_common::{bounds, click_at};
use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::info;
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::{AppContext as _, ClipboardItem, Modifiers, TestAppContext};

#[gpui_kit::test]
fn the_about_colour_list_has_a_search_line_that_takes_a_paste(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let at = bounds(cx, window, "title-about").center();
    click_at(cx, window, at, Modifiers::default());
    let view = cx.update(|cx| info::current(cx)).expect("About is open");
    assert!(
        colors::ways().len() > 7,
        "the build has a long colour list, as the terminal UI's combobox searches it"
    );
    press(cx, window, "c");
    assert!(view.read_with(cx, |v, _| v.picker().is_some()));
    assert!(view.read_with(cx, |v, _| v.picker_searchable()));
    let all = view.read_with(cx, |v, _| v.shown_ways().len());
    assert_eq!(all, colors::ways().len(), "nothing typed: every colour");

    // A name with a line break and a bell around it, from the clipboard: one clean line.
    let target = 5;
    let name = colors::name(&colors::ways()[target].slug).to_string();
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(format!("\n{name}\u{7}"))));
    press(cx, window, "ctrl-v");
    assert_eq!(
        view.read_with(cx, |v, _| v.picker_filter().to_string()),
        name
    );
    let shown = view.read_with(cx, |v, _| v.shown_ways());
    assert!(shown.contains(&target) && shown.len() < all, "{shown:?}");
    assert_eq!(
        view.read_with(cx, |v, _| v.picker()),
        shown.first().copied(),
        "the highlight is on the first match"
    );
    // The list draws its search line with the text.
    assert!(
        crate::gesture_common::drawn(cx, window, "about-picker-search"),
        "the search line is drawn"
    );
    // Shift+Insert appends the same way.
    press(cx, window, "shift-insert");
    assert_eq!(
        view.read_with(cx, |v, _| v.picker_filter().to_string()),
        format!("{name}{name}")
    );
    // Typing narrows too, Backspace takes a letter back, and Esc closes the list and forgets the search.
    press(cx, window, "backspace");
    assert_eq!(
        view.read_with(cx, |v, _| v.picker_filter().chars().count()),
        2 * name.chars().count() - 1
    );
    press(cx, window, "escape");
    assert!(view.read_with(cx, |v, _| v.picker().is_none()));
    press(cx, window, "c");
    assert_eq!(view.read_with(cx, |v, _| v.picker_filter().to_string()), "");
}

/// The Home tab's repository search (`RepoManager::paste`: one line, control characters dropped).
#[gpui_kit::test]
fn the_home_search_takes_a_paste_on_one_line(cx: &mut TestAppContext) {
    use crate::tabs_common::{launch_in, Win};
    use gitpoulpi_desktop::app::tabs::store::SessionStore;
    use gitpoulpi_desktop::app::Launch;

    let work = tempfile::tempdir().unwrap();
    for name in ["alpha", "gamma"] {
        std::fs::create_dir_all(work.path().join(name).join(".git")).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    store.open(&work.path().join("alpha"), false);
    store.open(&work.path().join("gamma"), false);
    let outside = tempfile::tempdir().unwrap();
    let w: Win = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    cx.update_window(w.window, |_, win, cx| {
        home.update(cx, |h, cx| h.focus_search(win, cx))
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("ga\r\nmma\u{7}".into())));
    press(cx, w.window, "ctrl-v");
    assert_eq!(home.read_with(cx, |h, _| h.model.query.clone()), "gamma");
    assert_eq!(
        home.read_with(cx, |h, _| h.model.selected_repo().unwrap().name.clone()),
        "gamma",
        "the list follows the pasted text"
    );
    press(cx, w.window, "ctrl-a");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("alpha".into())));
    press(cx, w.window, "shift-insert");
    assert_eq!(home.read_with(cx, |h, _| h.model.query.clone()), "alpha");
}
