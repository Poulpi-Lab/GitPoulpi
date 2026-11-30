//! The folder picker of the terminal UI on the desktop: "Open a repository" behind Browse. Real gestures:
//! clicks and double clicks at the drawn rows, typing into its fields, key chords.

mod gesture_common;
mod tabs_common;

use std::path::PathBuf;

use gesture_common::*;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::folder_picker::{self, FolderPicker};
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
fn the_path_field_goes_to_a_typed_folder_and_refuses_a_missing_one(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let t = tree();
    let p = browse(cx, &w, t.path());
    let at = bounds(cx, w.window, "picker-path").center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/nothing-here", t.path().display()));
    press(cx, w.window, "enter");
    assert_eq!(
        p.read_with(cx, |p, _| p.message().map(str::to_string)),
        Some("no such folder".into())
    );
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, &format!("{}/alpha", t.path().display()));
    press(cx, w.window, "enter");
    wait_until(cx, "alpha", |cx| {
        p.read_with(cx, |p, _| p.loaded() && p.dir().ends_with("alpha"))
    });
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
