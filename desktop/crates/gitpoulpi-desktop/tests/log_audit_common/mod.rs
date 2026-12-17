//! Helpers of the Log audit tests: a window opened on a fixture repository, drawn, and driven with real
//! mouse events (down / move / up) and key presses; never a call into the panel.
#![allow(dead_code)]

use std::path::PathBuf;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::log::menu_items::Kind;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AnyWindowHandle, AppContext as _, Bounds, Entity, Modifiers, MouseButton, Pixels,
    Point, TestAppContext, VisualTestContext,
};

use crate::commit_ops_common::{open, run, wait_until};

pub const NO_MODS: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};
pub const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NO_MODS
};
pub const CTRL: Modifiers = Modifiers {
    control: true,
    ..NO_MODS
};

/// main: initial, add a, add b (v1 on "add a"); `side` at "add b".
pub fn small_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["tag", "v1", "HEAD~1"]);
    repo.git(&["branch", "side"]);
    repo
}

/// `n` commits on main, one file each.
pub fn long_repo(n: usize) -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 0..n {
        b = b
            .commit_file(
                &format!("f{i}.txt"),
                &format!("{i}\n"),
                &format!("commit {i}"),
            )
            .unwrap();
    }
    b.build()
}

pub struct Win {
    pub window: AnyWindowHandle,
    pub ws: Entity<Workspace>,
    pub v: VisualTestContext,
    pub prefs: PathBuf,
    pub repo: FixtureRepo,
}

pub fn open_drawn(cx: &mut TestAppContext, repo: FixtureRepo, rows: usize) -> Win {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    open_drawn_in(cx, repo, rows, path)
}

pub fn open_drawn_in(
    cx: &mut TestAppContext,
    repo: FixtureRepo,
    rows: usize,
    prefs: PathBuf,
) -> Win {
    let (window, ws) = open(cx, repo.root(), &prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= rows
    });
    run(cx, window, "palette.focus_log");
    let v = VisualTestContext::from_window(window, cx);
    let mut win = Win {
        window,
        ws,
        v,
        prefs,
        repo,
    };
    redraw(cx, &mut win);
    win
}

pub fn redraw(cx: &mut TestAppContext, win: &mut Win) {
    for _ in 0..3 {
        cx.update_window(win.window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

pub fn bounds(win: &mut Win, sel: &str) -> Bounds<Pixels> {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    win.v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} is not on screen"))
}

pub fn on_screen(win: &mut Win, sel: &str) -> bool {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    win.v.debug_bounds(sel).is_some()
}

pub fn row_center(win: &mut Win, ix: usize) -> Point<Pixels> {
    bounds(win, &format!("log-row-{ix}")).center()
}

/// A click in the Message column of row `ix` (a point inside the row that no pill or handle covers).
pub fn message_point(win: &mut Win, ix: usize) -> Point<Pixels> {
    let b = bounds(win, &format!("log-row-{ix}"));
    point(b.origin.x + b.size.width * 0.5, b.center().y)
}

pub fn click_at(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>, mods: Modifiers) {
    win.v.simulate_click(at, mods);
    redraw(cx, win);
}

pub fn right_click_at(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_down(at, MouseButton::Right, NO_MODS);
    win.v.simulate_mouse_up(at, MouseButton::Right, NO_MODS);
    redraw(cx, win);
}

pub fn selected(cx: &mut TestAppContext, win: &Win) -> usize {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).selected_row())
}

pub fn marked(cx: &mut TestAppContext, win: &Win) -> usize {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).marked_count())
}

/// The open commit menu's rows, `"-"` for a rule, `"label >"` for a submenu.
pub fn menu_rows(cx: &mut TestAppContext, win: &Win) -> Option<Vec<String>> {
    win.ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).menu().map(|m| {
            m.read(cx)
                .items()
                .iter()
                .map(|i| match &i.kind {
                    Kind::Rule => "-".to_string(),
                    Kind::Sub(_) => format!("{} >", i.label),
                    Kind::Run(_) | Kind::Ref(..) => i.label.clone(),
                })
                .collect()
        })
    })
}

/// The index (in the open menu's list) of the row named `label`.
pub fn menu_ix(rows: &[String], label: &str) -> usize {
    rows.iter()
        .position(|l| l == label || l == &format!("{label} >"))
        .unwrap_or_else(|| panic!("no menu row {label:?} in {rows:?}"))
}

pub fn click_menu_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) {
    // The deepest level's row: a submenu opens beside its parent.
    let sel = win
        .ws
        .read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| m.read(cx).row_selector(ix))
        })
        .unwrap_or_else(|| format!("log-menu-row-{ix}"));
    let at = bounds(win, &sel).center();
    click_at(cx, win, at, NO_MODS);
}

pub fn chooser_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_open())
}

pub fn press_key(cx: &mut TestAppContext, win: &mut Win, keys: &'static str) {
    crate::commit_ops_common::press(cx, win.window, keys);
    redraw(cx, win);
}

pub fn px_(v: f32) -> Pixels {
    px(v)
}
