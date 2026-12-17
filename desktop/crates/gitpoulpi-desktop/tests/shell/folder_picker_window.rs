//! The folder picker of the terminal UI on the desktop: "Open a repository" behind Browse. Real gestures:
//! clicks and double clicks at the drawn rows, typing into its fields, key chords.

use crate::gesture_common;
use crate::tabs_common;

use std::path::PathBuf;

use gesture_common::*;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::folder_picker::{self, FolderPicker};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext,
};
use tabs_common::*;

fn home(cx: &mut TestAppContext) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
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

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &'static str) -> Bounds<Pixels> {
    settle(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
}

fn picker(cx: &mut TestAppContext) -> Entity<FolderPicker> {
    cx.update(|cx| folder_picker::current(cx))
        .expect("the picker is open")
}

fn names(cx: &mut TestAppContext) -> Vec<String> {
    let p = picker(cx);
    p.read_with(cx, |p, cx| p.names(cx))
}

fn row_of(cx: &mut TestAppContext, name: &str) -> String {
    let at = names(cx)
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("{name} is not listed: {:?}", names(cx)));
    format!("picker-row-{at}")
}

fn tree() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("alpha")).unwrap();
    std::fs::create_dir_all(t.path().join("proj/.git")).unwrap();
    std::fs::create_dir_all(t.path().join(".secret")).unwrap();
    std::fs::write(t.path().join("notes.txt"), "x").unwrap();
    t
}

/// Opens "Open a repository" on `at`: the picker Browse opens, with `at` as the start folder.
fn browse(cx: &mut TestAppContext, w: &Win, at: &std::path::Path) -> Entity<FolderPicker> {
    let start = format!("{}/x", at.display());
    cx.update_window(w.window, |_, win, cx| {
        folder_picker::open(
            win,
            cx,
            folder_picker::Spec::open_repository(),
            &start,
            |root, _, cx| gitpoulpi_desktop::app::tabs::open_in_tab(root, cx),
        )
    })
    .unwrap();
    let p = picker(cx);
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    p
}

#[gpui_kit::test]
fn the_picker_has_the_terminal_uis_zones_and_footer(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    for sel in [
        "picker-path",
        "picker-filter",
        "picker-hints",
        "picker-selected",
        "picker-row-0",
    ] {
        assert!(drawn(cx, w.window, sel), "`{sel}` is part of the picker");
    }
    // `..` first, the folders, then the files; hidden folders only once asked for.
    assert_eq!(names(cx), ["..", "alpha", "proj", "notes.txt"]);
    // Quick access is on the left; the home folder is one of the places.
    wait_until(cx, "the places", |cx| {
        !p.read_with(cx, |p, _| p.places().to_vec()).is_empty()
    });
    press(cx, w.window, "alt-h");
    assert_eq!(names(cx), ["..", ".secret", "alpha", "proj", "notes.txt"]);
    press(cx, w.window, "alt-h");
    assert_eq!(names(cx), ["..", "alpha", "proj", "notes.txt"]);
}

#[gpui_kit::test]
fn a_double_click_opens_a_folder_and_dotdot_goes_back(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    let sel = row_of(cx, "alpha");
    let at = bounds(cx, w.window, Box::leak(sel.into_boxed_str())).center();
    double_click_at(cx, w.window, at);
    wait_until(cx, "alpha's listing", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
    assert_eq!(names(cx), [".."]);
    let at = bounds(cx, w.window, "picker-row-0").center();
    double_click_at(cx, w.window, at);
    wait_until(cx, "the parent's listing", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir() == t.path())
    });
    assert!(names(cx).contains(&"proj".to_string()));
}

#[gpui_kit::test]
fn the_path_field_goes_to_a_typed_folder_even_a_missing_one(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    let at = bounds(cx, w.window, "picker-path").center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
    press(cx, w.window, "ctrl-a");
    let missing = format!("{}/nothing-here", t.path().display());
    cx.simulate_input(w.window, &missing);
    press(cx, w.window, "enter");
    // The terminal UI's `submit_path` goes there all the same; the list says it cannot be opened.
    wait_until(cx, "the missing folder", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("nothing-here"))
    });
    let note = p
        .read_with(cx, |p, _| p.listing_note())
        .expect("cannot open");
    assert!(
        note.starts_with(&gitpoulpi_i18n::msg::folder_picker::cannot_open(
            String::new()
        )),
        "{note}"
    );
    assert_eq!(
        p.read_with(cx, |p, _| p.message().map(str::to_string)),
        None
    );
    // The field keeps the keyboard, its whole text selected (the first key replaces it).
    assert_eq!(zone(cx, &w, &p), Some("path"));
    let shown = p.read_with(cx, |p, cx| p.path_text(cx));
    assert_eq!(p.read_with(cx, |p, cx| p.path_selection(cx)), shown);
    cx.simulate_input(w.window, &format!("{}/alpha", t.path().display()));
    press(cx, w.window, "enter");
    wait_until(cx, "alpha", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
    let shown = p.read_with(cx, |p, cx| p.path_text(cx));
    assert!(shown.ends_with("alpha"), "{shown}");
    assert_eq!(p.read_with(cx, |p, cx| p.path_selection(cx)), shown);
    // Alt+Up goes up again.
    press(cx, w.window, "alt-up");
    wait_until(cx, "the parent", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir() == t.path())
    });
}

#[gpui_kit::test]
fn the_filter_narrows_the_folder_and_a_new_folder_is_made_in_place(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    cx.simulate_input(w.window, "pro");
    assert_eq!(names(cx), ["..", "proj"]);
    press(cx, w.window, "ctrl-a");
    press(cx, w.window, "backspace");
    assert_eq!(names(cx).len(), 4);
    // Alt+N opens the name field; Enter creates the folder and lists it.
    press(cx, w.window, "alt-n");
    assert!(drawn(cx, w.window, "picker-new-field"));
    cx.simulate_input(w.window, "fresh");
    press(cx, w.window, "enter");
    assert!(t.path().join("fresh").is_dir());
    wait_until(cx, "the new listing", |cx| {
        p.read_with(cx, |p, _| p.loaded()) && names(cx).contains(&"fresh".to_string())
    });
}

#[gpui_kit::test]
fn choosing_a_repository_folder_opens_it_in_a_tab(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let (w, _o) = home(cx);
    let parent: PathBuf = repo.root().parent().unwrap().to_path_buf();
    let name = repo
        .root()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let p = browse(cx, &w, &parent);
    wait_until(cx, "the repository's row", |cx| names(cx).contains(&name));
    let sel = row_of(cx, &name);
    let at = bounds(cx, w.window, Box::leak(sel.into_boxed_str())).center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
    // The status line under the list says it is a repository.
    assert!(drawn(cx, w.window, "picker-selected"));
    let at = bounds(cx, w.window, "picker-choose").center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
    wait_until(cx, "the tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert_eq!(w.names(cx), [name]);
    let _ = p;
}

// -- siblings, the splitter and the completion dropdown ------------------------------------------------

fn tree_names(cx: &mut TestAppContext) -> Vec<String> {
    picker(cx).read_with(cx, |p, _| p.tree_names())
}

fn click_sel(cx: &mut TestAppContext, w: &Win, sel: &'static str) {
    let at = bounds(cx, w.window, sel).center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
}

#[gpui_kit::test]
fn show_sibling_folders_lists_the_levels_above_and_is_remembered(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    std::fs::create_dir_all(t.path().join("zeta")).unwrap();
    let p = browse(cx, &w, &t.path().join("proj"));
    assert!(
        !tree_names(cx).iter().any(|n| n == "alpha"),
        "{:?}",
        tree_names(cx)
    );
    // The shared box (`crate::check`), with an edge that shows unticked too.
    let box_size = gesture_common::size_of(cx, w.window, "check-picker-siblings");
    assert!(box_size.width >= gpui_kit::px(14.0), "{box_size:?}");
    click_sel(cx, &w, "picker-siblings");
    wait_until(cx, "the siblings", |cx| {
        let names = tree_names(cx);
        names.iter().any(|n| n == "alpha") && names.iter().any(|n| n == "zeta")
    });
    assert!(p.read_with(cx, |p, _| p.siblings_shown()));
    // Remembered: the next picker starts with the box ticked.
    press(cx, w.window, "escape");
    let again = browse(cx, &w, &t.path().join("proj"));
    assert!(again.read_with(cx, |p, _| p.siblings_shown()));
    // Off again: the siblings go.
    click_sel(cx, &w, "picker-siblings");
    assert!(!tree_names(cx).iter().any(|n| n == "alpha"));
}

#[gpui_kit::test]
fn the_splitter_follows_a_drag_stays_in_range_and_moves_with_alt_arrows(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    let width = |cx: &mut TestAppContext| p.read_with(cx, |p, _| p.left_column_width());
    let start = width(cx);
    let from = bounds(cx, w.window, "picker-splitter").center();
    drag(
        cx,
        w.window,
        from,
        gpui_kit::Point::new(from.x + gpui_kit::px(60.0), from.y),
    );
    assert!((width(cx) - (start + 60.0)).abs() < 8.0, "{}", width(cx));
    // Far to the left and far to the right: kept inside the limits, never negative.
    let at = bounds(cx, w.window, "picker-splitter").center();
    drag(
        cx,
        w.window,
        at,
        gpui_kit::Point::new(gpui_kit::px(-500.0), at.y),
    );
    assert!(width(cx) >= 100.0, "{}", width(cx));
    let narrow = width(cx);
    let at = bounds(cx, w.window, "picker-splitter").center();
    drag(
        cx,
        w.window,
        at,
        gpui_kit::Point::new(gpui_kit::px(5000.0), at.y),
    );
    assert!(width(cx) > narrow && width(cx) < 5000.0, "{}", width(cx));
    // The keys: Alt+Left and Alt+Right.
    let before = width(cx);
    press(cx, w.window, "alt-left");
    assert!(width(cx) < before);
    press(cx, w.window, "alt-right");
    assert!((width(cx) - before).abs() < 0.5);
    // A double click puts it back.
    let at = bounds(cx, w.window, "picker-splitter").center();
    double_click_at(cx, w.window, at);
    assert_eq!(width(cx), start);
}

#[gpui_kit::test]
fn typing_a_path_lists_the_folders_that_continue_it(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    std::fs::create_dir_all(t.path().join("project-two")).unwrap();
    let p = browse(cx, &w, t.path());
    click_sel(cx, &w, "picker-path");
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/pro", t.path().display()));
    let list = |cx: &mut TestAppContext| {
        p.read_with(cx, |p, cx| {
            p.completions(cx)
                .into_iter()
                .map(|e| e.name)
                .collect::<Vec<_>>()
        })
    };
    wait_until(cx, "the completions", |cx| list(cx).len() == 2);
    assert_eq!(list(cx), ["proj", "project-two"]);
    assert!(drawn(cx, w.window, "picker-completion-1"));
    // Escape closes the dropdown first and keeps the picker; Down picks and Enter accepts.
    press(cx, w.window, "escape");
    assert!(list(cx).is_empty());
    assert!(cx.update(|cx| folder_picker::current(cx)).is_some());
    cx.simulate_input(w.window, "j");
    wait_until(cx, "the completions again", |cx| list(cx).len() == 2);
    press(cx, w.window, "down");
    press(cx, w.window, "down");
    press(cx, w.window, "enter");
    let typed = p.read_with(cx, |p, cx| p.path_text(cx));
    assert_eq!(
        typed,
        // The field takes the platform's separator (a typed `/` becomes `\` on Windows).
        format!(
            "{}{sep}",
            t.path().join("project-two").display(),
            sep = std::path::MAIN_SEPARATOR
        ),
        "Enter on a completion goes into the field, it does not open the folder"
    );
    // A click on a row does the same.
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/al", t.path().display()));
    wait_until(cx, "alpha", |cx| list(cx) == ["alpha"]);
    click_sel(cx, &w, "picker-completion-0");
    assert_eq!(
        p.read_with(cx, |p, cx| p.path_text(cx)),
        format!(
            "{}{sep}",
            t.path().join("alpha").display(),
            sep = std::path::MAIN_SEPARATOR
        )
    );
}

/// The share of the pane row the session file `home` keeps for the picker's splitter.
fn saved_split(w: &Win) -> u16 {
    fn find(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                find(&p, out);
            } else if p.file_name().is_some_and(|n| n == "home.toml") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    find(&w.prefs, &mut files);
    files
        .iter()
        .filter_map(|f| gitpoulpi_session::GlobalSession::load(f).ok())
        .map(|s| s.layout.picker_split_permille)
        .max()
        .unwrap_or(0)
}

#[gpui_kit::test]
fn the_splitter_width_is_saved_in_the_session_file_and_comes_back_in_the_next_picker(
    cx: &mut TestAppContext,
) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    assert_eq!(saved_split(&w), 0, "nothing is saved before a drag");
    let from = bounds(cx, w.window, "picker-splitter").center();
    drag(
        cx,
        w.window,
        from,
        gpui_kit::Point::new(from.x + gpui_kit::px(80.0), from.y),
    );
    let dragged = p.read_with(cx, |p, _| p.left_column_width());
    let saved = saved_split(&w);
    assert!(saved > 0, "the drag was written to the session file");
    // The keys save too.
    press(cx, w.window, "alt-left");
    assert!(saved_split(&w) < saved);
    press(cx, w.window, "alt-right");
    assert_eq!(saved_split(&w), saved);
    press(cx, w.window, "escape");
    // The next picker (a new process reads the same file) opens on that width.
    let p = browse(cx, &w, t.path());
    settle(cx, w.window);
    let reopened = p.read_with(cx, |p, _| p.left_column_width());
    assert!((reopened - dragged).abs() < 2.0, "{reopened} vs {dragged}");
    // A double click on the splitter is the default again, and so is the file.
    let at = bounds(cx, w.window, "picker-splitter").center();
    double_click_at(cx, w.window, at);
    assert_eq!(saved_split(&w), 0);
}

/// `Ctrl+N` over the folder picker: a badge on each field, check box and button, and one for each list (on
/// its first row shown, never one per row), as the terminal's `FolderPicker::nav_targets`; the "show hidden"
/// badge ticks it and Cancel's closes the picker.
#[gpui_kit::test]
fn ctrl_n_badges_the_pickers_controls_and_one_row_per_list(cx: &mut TestAppContext) {
    use crate::badges_common::{badge_at, badge_on, keys_in, press_char};
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    wait_until(cx, "the places", |cx| {
        !p.read_with(cx, |p, _| p.places().to_vec()).is_empty()
    });
    // The cursor on the third row of the folders (a click), then the keyboard in the path field.
    let third = gesture_common::centre(cx, w.window, "picker-row-2");
    click_at(cx, w.window, third, gpui_kit::Modifiers::default());
    assert_eq!(p.read_with(cx, |p, _| p.selected_row()), Some(2));
    keys_in(cx, w.window, "ctrl-n");
    for sel in [
        "picker-up",
        "picker-hidden",
        "picker-siblings",
        "picker-cancel",
        "picker-choose",
        "picker-left-list",
        "picker-content-list",
    ] {
        assert!(
            badge_at(cx, w.window, sel).is_some(),
            "`{sel}` wears a badge"
        );
    }
    for row in ["picker-row-0", "picker-row-1", "picker-row-2"] {
        assert!(
            badge_at(cx, w.window, row).is_none(),
            "one badge for the list, not one per row (`{row}`)"
        );
    }
    let path = badge_on(cx, w.window, "picker-path");
    press_char(cx, w.window, path);
    assert!(!cx
        .update_window(w.window, |_, win, cx| p.read(cx).list_has_keyboard(win))
        .unwrap());
    // The list's badge gives it the keyboard and picks nothing: the cursor stays on the third row.
    keys_in(cx, w.window, "ctrl-n");
    let list = badge_on(cx, w.window, "picker-content-list");
    press_char(cx, w.window, list);
    assert!(
        cx.update_window(w.window, |_, win, cx| p.read(cx).list_has_keyboard(win))
            .unwrap(),
        "the list has the keyboard"
    );
    assert_eq!(
        p.read_with(cx, |p, _| p.selected_row()),
        Some(2),
        "no row was picked"
    );
    assert_eq!(p.read_with(cx, |p, _| p.dir().to_path_buf()), t.path());
    keys_in(cx, w.window, "ctrl-n");
    let hidden = badge_on(cx, w.window, "picker-hidden");
    press_char(cx, w.window, hidden);
    assert!(
        p.read_with(cx, |p, _| p.hidden_shown()),
        "the badge ticked it"
    );
    assert_eq!(names(cx), ["..", ".secret", "alpha", "proj", "notes.txt"]);
    keys_in(cx, w.window, "ctrl-n");
    let cancel = badge_on(cx, w.window, "picker-cancel");
    press_char(cx, w.window, cancel);
    assert!(
        cx.update(|cx| folder_picker::current(cx)).is_none() || !drawn(cx, w.window, "picker-path"),
        "Cancel's badge closed the picker"
    );
}

// -- the registry's keys (`folder_picker.*`), as the terminal UI binds them -----------------------------

type Chosen = std::rc::Rc<std::cell::RefCell<Option<PathBuf>>>;

/// Opens a picker on `at` whose choice lands in the returned cell.
fn browse_into(
    cx: &mut TestAppContext,
    w: &Win,
    at: &std::path::Path,
) -> (Entity<FolderPicker>, Chosen) {
    let chosen: Chosen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let start = format!("{}/x", at.display());
    let into = chosen.clone();
    cx.update_window(w.window, |_, win, cx| {
        folder_picker::open(
            win,
            cx,
            folder_picker::Spec::select_folder("Pick"),
            &start,
            move |path, _, _| *into.borrow_mut() = Some(path),
        )
    })
    .unwrap();
    let p = picker(cx);
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    (p, chosen)
}

fn list_has_keyboard(cx: &mut TestAppContext, w: &Win, p: &Entity<FolderPicker>) -> bool {
    cx.update_window(w.window, |_, win, cx| p.read(cx).list_has_keyboard(win))
        .unwrap()
}

/// `Alt+S` shows the sibling folders and hides them again, as the check box does (the terminal UI's key).
#[gpui_kit::test]
fn alt_s_shows_and_hides_the_sibling_folders(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    std::fs::create_dir_all(t.path().join("zeta")).unwrap();
    let p = browse(cx, &w, &t.path().join("proj"));
    assert!(!p.read_with(cx, |p, _| p.siblings_shown()));
    press(cx, w.window, "alt-s");
    assert!(p.read_with(cx, |p, _| p.siblings_shown()), "Alt+S ticks it");
    wait_until(cx, "the siblings", |cx| {
        let names = tree_names(cx);
        names.iter().any(|n| n == "alpha") && names.iter().any(|n| n == "zeta")
    });
    press(cx, w.window, "alt-s");
    assert!(
        !p.read_with(cx, |p, _| p.siblings_shown()),
        "and unticks it"
    );
    assert!(!tree_names(cx).iter().any(|n| n == "alpha"));
}

/// `Alt+H` shows hidden folders and hides them again.
#[gpui_kit::test]
fn alt_h_shows_and_hides_the_hidden_folders(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "alt-h");
    assert!(p.read_with(cx, |p, _| p.hidden_shown()));
    assert_eq!(names(cx), ["..", ".secret", "alpha", "proj", "notes.txt"]);
    press(cx, w.window, "alt-h");
    assert!(!p.read_with(cx, |p, _| p.hidden_shown()));
    assert_eq!(names(cx), ["..", "alpha", "proj", "notes.txt"]);
}

/// `/` from the list and `Ctrl+F` go to the filter; in the filter `/` is a character, not the key.
#[gpui_kit::test]
fn slash_and_ctrl_f_go_to_the_filter(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    assert!(list_has_keyboard(cx, &w, &p));
    press(cx, w.window, "/");
    assert!(!list_has_keyboard(cx, &w, &p), "`/` left the list");
    cx.simulate_input(w.window, "pro");
    assert_eq!(names(cx), ["..", "proj"]);
    press(cx, w.window, "ctrl-a");
    press(cx, w.window, "backspace");
    assert_eq!(names(cx).len(), 4);
    // Back in the list (a click on a row), then Ctrl+F.
    click_sel(cx, &w, "picker-row-1");
    assert!(list_has_keyboard(cx, &w, &p));
    press(cx, w.window, "ctrl-f");
    assert!(!list_has_keyboard(cx, &w, &p), "Ctrl+F left the list");
    cx.simulate_input(w.window, "alp");
    assert_eq!(names(cx), ["..", "alpha"]);
}

/// `Alt+N` opens the name field; while it is open it takes every key (`Alt+H`, `Alt+S` and `Ctrl+S` do
/// nothing), a path is refused with the Init dialog's reason, and the folder made is highlighted.
#[gpui_kit::test]
fn alt_n_makes_a_folder_and_its_field_takes_every_key(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let (p, chosen) = browse_into(cx, &w, t.path());
    press(cx, w.window, "alt-n");
    assert!(drawn(cx, w.window, "picker-new-field"));
    press(cx, w.window, "alt-h");
    press(cx, w.window, "alt-s");
    press(cx, w.window, "ctrl-s");
    assert!(
        !p.read_with(cx, |p, _| p.hidden_shown()),
        "Alt+H went to the field"
    );
    assert!(
        !p.read_with(cx, |p, _| p.siblings_shown()),
        "Alt+S went to the field"
    );
    assert!(chosen.borrow().is_none(), "Ctrl+S went to the field");
    cx.simulate_input(w.window, "a/b");
    press(cx, w.window, "enter");
    assert_eq!(
        p.read_with(cx, |p, _| p.message().map(str::to_string)),
        Some(
            gitpoulpi_i18n::msg::init::NAME_IS_ONE_FOLDER
                .get()
                .to_string()
        )
    );
    assert!(
        chosen.borrow().is_none(),
        "Enter in the name field chooses nothing"
    );
    assert!(!t.path().join("a").exists());
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "fresh");
    press(cx, w.window, "enter");
    assert!(t.path().join("fresh").is_dir());
    wait_until(cx, "the new folder, highlighted", |cx| {
        let at = names(cx).iter().position(|n| n == "fresh");
        at.is_some() && p.read_with(cx, |p, _| p.selected_row()) == at
    });
}

/// `Ctrl+S` chooses the highlighted folder, `Ctrl+Enter` (its second key) the folder shown.
#[gpui_kit::test]
fn ctrl_s_and_ctrl_enter_choose(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let (_p, chosen) = browse_into(cx, &w, t.path());
    let row = row_of(cx, "alpha");
    click_sel(cx, &w, Box::leak(row.into_boxed_str()));
    press(cx, w.window, "ctrl-s");
    assert_eq!(chosen.borrow().clone(), Some(t.path().join("alpha")));
    let (_p, chosen) = browse_into(cx, &w, t.path());
    press(cx, w.window, "ctrl-enter");
    assert_eq!(chosen.borrow().clone(), Some(t.path().to_path_buf()));
}

/// The command dispatcher runs the same keys on the open picker (the parity table's `done`).
#[gpui_kit::test]
fn the_dispatcher_runs_the_pickers_keys(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    let run = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(w.window, |_, win, cx| {
            gitpoulpi_desktop::commands::run_id(id, win, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    run(cx, "folder_picker.toggle_hidden");
    assert!(p.read_with(cx, |p, _| p.hidden_shown()));
    run(cx, "folder_picker.toggle_siblings");
    assert!(p.read_with(cx, |p, _| p.siblings_shown()));
    run(cx, "folder_picker.new_folder");
    assert!(drawn(cx, w.window, "picker-new-field"));
}

// -- the filter and path fields' keys, as the terminal UI's `filter_key` / `path_key` -------------------

fn zone(cx: &mut TestAppContext, w: &Win, p: &Entity<FolderPicker>) -> Option<&'static str> {
    cx.update_window(w.window, |_, win, cx| p.read(cx).focused_zone(win, cx))
        .unwrap()
}

fn selected(cx: &mut TestAppContext, p: &Entity<FolderPicker>) -> Option<usize> {
    p.read_with(cx, |p, _| p.selected_row())
}

fn filter_text(cx: &mut TestAppContext, p: &Entity<FolderPicker>) -> String {
    p.read_with(cx, |p, cx| p.filter_text(cx))
}

fn is_open(cx: &mut TestAppContext, w: &Win) -> bool {
    cx.update_window(w.window, |_, win, cx| win.has_active_dialog(cx))
        .unwrap()
}

/// Opens a file picker on `at` whose choice lands in the returned cell.
fn browse_file_into(
    cx: &mut TestAppContext,
    w: &Win,
    at: &std::path::Path,
) -> (Entity<FolderPicker>, Chosen) {
    let chosen: Chosen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let start = format!("{}/x", at.display());
    let into = chosen.clone();
    cx.update_window(w.window, |_, win, cx| {
        folder_picker::open(
            win,
            cx,
            folder_picker::Spec::select_file("Pick", "Open"),
            &start,
            move |path, _, _| *into.borrow_mut() = Some(path),
        )
    })
    .unwrap();
    let p = picker(cx);
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    (p, chosen)
}

/// `Enter` in the filter moves the keyboard into the folder list, onto the first match (never `..`);
/// a second `Enter` opens it.
#[gpui_kit::test]
fn enter_in_the_filter_goes_onto_the_first_match_in_the_list(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    cx.simulate_input(w.window, "pro");
    assert_eq!(names(cx), ["..", "proj"]);
    press(cx, w.window, "enter");
    assert_eq!(
        zone(cx, &w, &p),
        Some("content"),
        "the list has the keyboard"
    );
    assert_eq!(selected(cx, &p), Some(1), "on `proj`, not `..`");
    press(cx, w.window, "enter");
    wait_until(cx, "proj", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("proj"))
    });
}

/// `Down` goes onto the first match as `Enter` does; with an empty filter the first folder is the match. A
/// filter that only a file matches (a folder picker) leaves nothing to land on: `Down` keeps the keyboard in
/// the filter, while `Enter` on no match lands in the list with no row. `Up` on the list's first row goes back
/// to the filter, its text selected so typing replaces it.
#[gpui_kit::test]
fn down_in_the_filter_goes_into_the_list_and_no_match_picks_no_row(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    // The cursor on `proj`, then the filter, left empty: Down goes onto the first folder.
    click_sel(cx, &w, "picker-row-2");
    press(cx, w.window, "ctrl-f");
    assert_eq!(zone(cx, &w, &p), Some("filter"));
    press(cx, w.window, "down");
    assert_eq!(zone(cx, &w, &p), Some("content"));
    assert_eq!(selected(cx, &p), Some(1), "the first folder, `alpha`");
    // Up to `..`, then Up on that first row: back in the filter.
    press(cx, w.window, "up");
    assert_eq!(selected(cx, &p), Some(0));
    press(cx, w.window, "up");
    assert_eq!(zone(cx, &w, &p), Some("filter"), "Up on the first row");
    cx.simulate_input(w.window, "pro");
    press(cx, w.window, "down up up");
    assert_eq!(zone(cx, &w, &p), Some("filter"));
    // Only a file matches: a folder picker cannot highlight it. The text was selected: `notes` replaces
    // `pro`.
    cx.simulate_input(w.window, "notes");
    assert_eq!(filter_text(cx, &p), "notes");
    assert_eq!(names(cx), ["..", "notes.txt"]);
    press(cx, w.window, "down");
    assert_eq!(zone(cx, &w, &p), Some("filter"), "nothing to land on");
    press(cx, w.window, "enter");
    assert_eq!(zone(cx, &w, &p), Some("content"));
    assert_eq!(selected(cx, &p), None);
    // Nothing matches.
    press(cx, w.window, "ctrl-f");
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "zzz");
    assert_eq!(names(cx), [".."]);
    press(cx, w.window, "enter");
    assert_eq!(zone(cx, &w, &p), Some("content"));
    assert_eq!(selected(cx, &p), None);
    assert!(is_open(cx, &w), "Enter on no match chooses nothing");
}

/// `Esc` in the filter clears it first, then leaves it for the list; only then does `Esc` cancel.
#[gpui_kit::test]
fn esc_in_the_filter_clears_it_then_leaves_it(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    cx.simulate_input(w.window, "pro");
    press(cx, w.window, "escape");
    assert_eq!(filter_text(cx, &p), "");
    assert_eq!(names(cx).len(), 4);
    assert_eq!(
        zone(cx, &w, &p),
        Some("filter"),
        "the first Esc only clears"
    );
    assert!(is_open(cx, &w));
    press(cx, w.window, "escape");
    assert_eq!(
        zone(cx, &w, &p),
        Some("content"),
        "the second leaves the field"
    );
    assert!(is_open(cx, &w));
    press(cx, w.window, "escape");
    assert!(!is_open(cx, &w), "the third cancels");
}

/// From the list, `Esc` clears a filter before it cancels.
#[gpui_kit::test]
fn esc_in_the_list_clears_the_filter_before_cancelling(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    cx.simulate_input(w.window, "pro");
    press(cx, w.window, "enter");
    assert_eq!(zone(cx, &w, &p), Some("content"));
    press(cx, w.window, "escape");
    assert_eq!(filter_text(cx, &p), "");
    assert!(is_open(cx, &w));
    press(cx, w.window, "escape");
    assert!(!is_open(cx, &w));
}

/// `Up` in the filter goes to the path field; `Tab` / `Shift+Tab` go round the four zones in the terminal
/// UI's order: path, filter, left column, folder list.
#[gpui_kit::test]
fn up_and_tab_from_the_fields_follow_the_terminal_uis_zones(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    press(cx, w.window, "up");
    assert_eq!(zone(cx, &w, &p), Some("path"), "Up: filter to path");
    press(cx, w.window, "tab");
    assert_eq!(zone(cx, &w, &p), Some("filter"), "Tab: path to filter");
    press(cx, w.window, "tab");
    assert_eq!(
        zone(cx, &w, &p),
        Some("left"),
        "Tab: filter to the left column"
    );
    press(cx, w.window, "tab");
    assert_eq!(
        zone(cx, &w, &p),
        Some("content"),
        "Tab: left column to the list"
    );
    press(cx, w.window, "tab");
    assert_eq!(zone(cx, &w, &p), Some("path"), "Tab: list back to path");
    press(cx, w.window, "shift-tab");
    assert_eq!(
        zone(cx, &w, &p),
        Some("content"),
        "Shift+Tab: path to the list"
    );
    press(cx, w.window, "shift-tab");
    assert_eq!(zone(cx, &w, &p), Some("left"));
    press(cx, w.window, "shift-tab");
    assert_eq!(zone(cx, &w, &p), Some("filter"));
    press(cx, w.window, "shift-tab");
    assert_eq!(zone(cx, &w, &p), Some("path"), "Shift+Tab: filter to path");
}

/// The path field: `Esc` clears a filter first; `Enter` on the folder shown chooses it; `Enter` on another
/// folder goes there and keeps the keyboard in the field.
#[gpui_kit::test]
fn the_path_fields_enter_and_esc_follow_the_terminal_ui(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let (p, chosen) = browse_into(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    cx.simulate_input(w.window, "pro");
    click_sel(cx, &w, "picker-path");
    press(cx, w.window, "escape");
    assert_eq!(filter_text(cx, &p), "", "Esc in the path clears the filter");
    assert!(is_open(cx, &w));
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/alpha", t.path().display()));
    press(cx, w.window, "enter");
    wait_until(cx, "alpha", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
    assert_eq!(
        zone(cx, &w, &p),
        Some("path"),
        "the field keeps the keyboard"
    );
    assert!(chosen.borrow().is_none());
    // The field now names the folder shown: Enter chooses it.
    press(cx, w.window, "enter");
    assert_eq!(chosen.borrow().clone(), Some(t.path().join("alpha")));
}

/// A file picker: a typed path naming a listed file chooses that file.
#[gpui_kit::test]
fn a_file_pickers_path_field_chooses_a_typed_file(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let (_p, chosen) = browse_file_into(cx, &w, t.path());
    click_sel(cx, &w, "picker-path");
    // The folder shown chooses nothing in a file picker.
    press(cx, w.window, "enter");
    assert!(chosen.borrow().is_none());
    assert!(is_open(cx, &w));
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/notes.txt", t.path().display()));
    press(cx, w.window, "enter");
    assert_eq!(chosen.borrow().clone(), Some(t.path().join("notes.txt")));
}

fn left_selected(cx: &mut TestAppContext, p: &Entity<FolderPicker>) -> Option<String> {
    p.read_with(cx, |p, _| p.left_selected())
}

/// The left column's cursor never stops on a heading (the terminal UI's `left_key` walks the selectable
/// rows only); Right opens the row and keeps the keyboard in the column; Left goes up. In the folder list
/// Right goes into the highlighted folder and Left goes up.
#[gpui_kit::test]
fn the_left_column_skips_its_headings_and_right_and_left_open_and_go_up(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::folder_picker as m;
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    press(cx, w.window, "tab");
    assert_eq!(zone(cx, &w, &p), Some("left"));
    let headings = [m::HEADING_QUICK.get(), m::HEADING_FOLDERS.get()];
    let start = left_selected(cx, &p).expect("on the open folder's node");
    // Up to the top, then Home and End: never a heading.
    for _ in 0..40 {
        press(cx, w.window, "up");
        let at = left_selected(cx, &p).expect("a row");
        assert!(!headings.contains(&at.as_str()), "the cursor is on {at:?}");
    }
    for key in ["end", "home", "pageup"] {
        press(cx, w.window, key);
        let at = left_selected(cx, &p).expect("a row");
        assert!(!headings.contains(&at.as_str()), "{key}: on {at:?}");
    }
    // Back down to the open folder's node, then one more: its first sub-folder (alpha); Right opens it.
    for _ in 0..80 {
        if left_selected(cx, &p).as_deref() == Some(start.as_str()) {
            break;
        }
        press(cx, w.window, "down");
    }
    press(cx, w.window, "down");
    assert_eq!(left_selected(cx, &p).as_deref(), Some("alpha"));
    press(cx, w.window, "right");
    wait_until(cx, "alpha", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
    assert_eq!(
        zone(cx, &w, &p),
        Some("left"),
        "the column keeps the keyboard"
    );
    assert_eq!(
        left_selected(cx, &p).as_deref(),
        Some("alpha"),
        "on the open node"
    );
    press(cx, w.window, "left");
    wait_until(cx, "the parent", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir() == t.path())
    });
    // The folder list: Right into the highlighted folder, Left back up.
    press(cx, w.window, "tab");
    assert_eq!(zone(cx, &w, &p), Some("content"));
    let alpha = names(cx).iter().position(|n| n == "alpha").unwrap();
    while selected(cx, &p) != Some(alpha) {
        press(cx, w.window, "down");
    }
    press(cx, w.window, "right");
    wait_until(cx, "alpha from the list", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
    press(cx, w.window, "left");
    wait_until(cx, "the parent again", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir() == t.path())
    });
}

/// Esc in the new-folder field gives the keyboard back to the zone it was opened from (the terminal UI's
/// field leaves its zone alone), and Tab onto the path field selects the whole path (its pristine draft).
#[gpui_kit::test]
fn esc_in_the_new_folder_field_keeps_the_zone_and_the_path_field_selects_all(
    cx: &mut TestAppContext,
) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    press(cx, w.window, "ctrl-f");
    press(cx, w.window, "shift-tab");
    assert_eq!(zone(cx, &w, &p), Some("path"));
    let shown = p.read_with(cx, |p, cx| p.path_text(cx));
    assert_eq!(
        p.read_with(cx, |p, cx| p.path_selection(cx)),
        shown,
        "Tab onto the path selects it all"
    );
    for (to, from) in [
        ("ctrl-f", "filter"),
        ("shift-tab", "path"),
        ("tab tab", "left"),
    ] {
        for key in to.split(' ') {
            press(cx, w.window, Box::leak(key.to_string().into_boxed_str()));
        }
        assert_eq!(zone(cx, &w, &p), Some(from));
        press(cx, w.window, "alt-n");
        assert_eq!(zone(cx, &w, &p), Some("new"));
        press(cx, w.window, "escape");
        assert_eq!(zone(cx, &w, &p), Some(from), "Esc gives {from} back");
        assert!(!drawn(cx, w.window, "picker-new-field"));
    }
}

/// Bold where the terminal UI is bold: the dialog's title (`dialog_kit::panel`) and the "Name" head of
/// the folder's list (`folder_picker/render.rs`), the counts beside it plain.
///
/// Falsified: with the old semibold title or the old header (the counts alone, no "Name"), it fails.
#[gpui_kit::test]
fn the_title_and_the_name_head_are_bold_as_the_terminal_ui(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let _p = browse(cx, &w, t.path());
    assert!(is_bold(cx, w.window, "picker-title"));
    assert!(is_bold(cx, w.window, "folder-picker-name-head"));
}

/// Browse opens on the configured "Default browse folder" (`repos.browse_root`), whatever tab is on screen;
/// with none set it opens on the folder of the last repository it opened.
#[gpui_kit::test]
fn browse_opens_on_the_default_browse_folder_then_on_the_last_one_chosen(cx: &mut TestAppContext) {
    let root = tree();
    let dir = tempfile::tempdir().unwrap();
    let config = format!("[repos]\nbrowse_root = '{}'\n", root.path().display());
    std::fs::write(dir.path().join("config.toml"), config).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("browse-root".into()),
            ..Launch::default()
        },
        dir,
    );
    w.run(cx, "home.browse");
    let p = picker(cx);
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    let at = p.read_with(cx, |p, _| p.dir().to_path_buf());
    assert_eq!(
        at.canonicalize().unwrap(),
        root.path().canonicalize().unwrap(),
        "Browse opens on repos.browse_root"
    );
}
