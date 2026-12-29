//! Helpers shared by the branch, tag, stash and ref-menu window tests (`refs_branches_window`,
//! `refs_tags_stashes_window`, `refs_menu_window`): a fixture repository with a local bare repository as its
//! remote, the window, commands, questions and forms.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use gitpoulpi_core::domain::Direction;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gitpoulpi_desktop::commands::{self};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog::{self, FormView};
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_desktop::{dialogs, panels::refs::SectionKind};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

pub fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("t.txt", "t\n", "topic work")
        .unwrap()
        .push("topic")
        .unwrap()
        .branch("remote-only")
        .unwrap()
        .push("remote-only")
        .unwrap()
        .checkout("main")
        .unwrap()
        .tag("v1")
        .unwrap()
        .build();
    repo.git(&["branch", "-D", "remote-only"]);
    repo
}

pub type Opened = (AnyWindowHandle, Entity<Workspace>);

pub fn wait_until(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Opens the window and waits until the Refs sidebar lists the fixture's branches.
pub fn open(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    open_waiting(cx, repo, "topic")
}

/// Like [`open`] for a fixture whose local branch to wait for is `branch`.
pub fn open_waiting(cx: &mut TestAppContext, repo: &FixtureRepo, branch: &str) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    // No fetch when the tab opens (`fetch_on_open_window.rs` tests it): its outcome would race the status
    // lines and the journal these tests read.
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    let opened = open_with(cx, repo, branch, prefs.path());
    std::mem::forget(prefs);
    opened
}

/// Like [`open`] with the settings in `prefs` (a `config.toml` written there beforehand is read).
pub fn open_in(cx: &mut TestAppContext, repo: &FixtureRepo, prefs: &std::path::Path) -> Opened {
    open_with(cx, repo, "topic", prefs)
}

fn open_with(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    branch: &str,
    prefs: &std::path::Path,
) -> Opened {
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let ws = opened.1.clone();
    wait_until(cx, "the branches", |cx| {
        ws.read_with(cx, |ws, cx| {
            let labels = ws.refs.read(cx).row_labels(SectionKind::Local);
            labels.iter().any(|l| l == branch)
                && !ws.refs.read(cx).row_labels(SectionKind::Remote).is_empty()
        })
    });
    opened
}

pub fn run(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, w, cx| commands::run_id(id, w, cx))
        .unwrap();
    cx.run_until_parked();
}

/// Runs a palette command (one with no id of its own, such as a commit menu's row).
pub fn run_palette(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    command: gitpoulpi_app::palette::PaletteCommand,
) {
    cx.update_window(window, |_, w, cx| {
        commands::run(commands::Command::Palette(command), w, cx)
    })
    .unwrap();
    cx.run_until_parked();
}

/// An annotated tag at the selected commit, from the name box (the Ref column hidden): the name, then
/// the message dialog opens (the terminal UI's two steps).
pub fn annotated_tag_message_dialog(cx: &mut TestAppContext, window: AnyWindowHandle, name: &str) {
    run_palette(
        cx,
        window,
        gitpoulpi_app::palette::PaletteCommand::CreateAnnotatedTagAtSelectedCommit,
    );
    wait_until(cx, "the name box", |cx| dialog_open(cx, window));
    type_into(cx, window, 0, name);
    submit(cx, window);
    wait_until(cx, "the message dialog", |cx| dialog_open(cx, window));
}

pub fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

pub fn run_op(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    op: RefOp,
    target: Option<RefTarget>,
) {
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.run_ref_op(op, target, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

pub fn select(cx: &mut TestAppContext, ws: &Entity<Workspace>, target: RefTarget) {
    let found = ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| r.select_target(&target, cx))
    });
    assert!(found, "{target:?} is listed");
}

pub fn undo(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    wait_until(cx, "an entry to undo", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Undo))
    });
    run(cx, window, "global.undo");
}

/// [`undo`] of the operation that just ran. The window learns about a new journal entry a moment after
/// the operation, and an Undo pressed in between names the entry before it, which the daemon refuses
/// ("no longer the latest"): press again until the window has caught up (a slower machine sees the gap).
pub fn undo_latest(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let stale = |text: &str| text.contains("is no longer the latest");
    for _ in 0..40 {
        // What the status line says from the press on (read from what it said: the answer may be gone by
        // the time a loaded machine looks, or read the same as the previous undo's).
        let before = cx.update(|cx| gitpoulpi_desktop::commands::status::serial(cx));
        undo(cx, window, ws);
        let mut said = String::new();
        wait_until(cx, "the undo's answer", |cx| {
            let since = cx.update(|cx| gitpoulpi_desktop::commands::status::said_since(cx, before));
            match since
                .into_iter()
                .find(|n| n.text.starts_with("undid") || stale(&n.text))
            {
                Some(n) => {
                    said = n.text;
                    true
                }
                None => false,
            }
        });
        if !stale(&said) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the window never caught up with the journal");
}

pub fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

pub fn answer(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    let done = cx
        .update_window(window, |_, w, cx| dialogs::answer_open(ix, w, cx))
        .unwrap();
    assert!(done, "a question is open");
    cx.run_until_parked();
}

/// What the open question asks: its title, or for the terminal UI's "Confirm" box its prompt.
pub fn question_title(cx: &mut TestAppContext) -> String {
    cx.update(|cx| dialogs::current(cx))
        .expect("a question")
        .read_with(cx, |q, _| {
            let spec = q.spec();
            if spec.title == gitpoulpi_i18n::msg::overlays::CONFIRM_TITLE.get() {
                spec.lines.join("\n")
            } else {
                spec.title.clone()
            }
        })
}

pub fn form(cx: &mut TestAppContext) -> Entity<FormView> {
    cx.update(|cx| form_dialog::current(cx)).expect("a form")
}

pub fn type_into(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize, text: &str) {
    let f = form(cx);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.set_text(ix, text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

pub fn submit(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let f = form(cx);
    cx.update_window(window, |_, w, cx| f.update(cx, |f, cx| f.submit(w, cx)))
        .unwrap();
    cx.run_until_parked();
}

/// Draws the window a few times: what was just opened is on screen (and its field can take the keyboard).
pub fn draw_frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// Types `text` into the Log's inline name box (a new branch or tag) and presses Enter.
pub fn name_inline(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    draw_frames(cx, window);
    cx.simulate_input(window, text);
    draw_frames(cx, window);
    press(cx, window, "enter");
    draw_frames(cx, window);
}

/// The inline name box is open in the Log.
pub fn inline_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_name_open())
}

/// What the inline name box refused, if it did.
pub fn inline_error(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).inline_name_error().map(str::to_string)
    })
}

pub fn form_error(cx: &mut TestAppContext) -> Option<String> {
    form(cx).read_with(cx, |f, _| f.error().map(str::to_string))
}

pub fn notice(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| {
        ws.notice(cx).map(|n| n.text).unwrap_or_default()
    })
}

/// Whether the status line has said a message matching `want`, even one a refresh has ended since (a
/// message lasts three seconds once a refresh lands: a loaded machine can read it late).
pub fn said(cx: &mut TestAppContext, want: impl Fn(&str) -> bool) -> bool {
    cx.update(|cx| gitpoulpi_desktop::commands::status::said(cx))
        .iter()
        .any(|n| want(&n.text))
}

pub fn head(repo: &FixtureRepo) -> String {
    repo.git(&["branch", "--show-current"]).trim().to_string()
}

/// The checked-out branch as the Refs sidebar knows it. It follows the repository a moment later: a
/// command that reads the sidebar right after git moved HEAD would act on the old state.
pub fn shown_head(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .snapshot()
            .head()
            .map(|(name, _)| name.to_string())
    })
}

pub fn branches(repo: &FixtureRepo) -> Vec<String> {
    repo.git(&["branch", "--format=%(refname:short)"])
        .lines()
        .map(str::to_string)
        .collect()
}

pub fn has_branch(repo: &FixtureRepo, name: &str) -> bool {
    branches(repo).iter().any(|b| b == name)
}

pub fn remote_has(repo: &FixtureRepo, refname: &str) -> bool {
    !repo
        .git(&["ls-remote", "origin", refname])
        .trim()
        .is_empty()
}

pub fn is_ancestor(repo: &FixtureRepo, ancestor: &str, of: &str) -> bool {
    repo.try_git(&["merge-base", "--is-ancestor", ancestor, of])
        .is_some()
}

pub fn local(name: &str) -> RefTarget {
    RefTarget::Local(name.into())
}

// -- the mouse --------------------------------------------------------------------------------------

pub fn frames(cx: &mut TestAppContext, window: AnyWindowHandle, n: usize) {
    for _ in 0..n {
        cx.update_window(window, |_, window, _| window.refresh())
            .ok();
        cx.run_until_parked();
    }
}

pub fn sim<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, window: AnyWindowHandle, event: E) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_event(event);
    v.run_until_parked();
}

/// A point inside the selected Refs row, from where it was last drawn.
pub fn row_point(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    target: RefTarget,
) -> gpui_kit::Point<gpui_kit::Pixels> {
    select(cx, ws, target);
    frames(cx, window, 3);
    let p = ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).selected_row_origin())
        .expect("the selected row was drawn");
    gpui_kit::Point::new(p.x, p.y - gpui_kit::px(10.0))
}

pub fn dirty(repo: &FixtureRepo) {
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
}

/// How many stashes `repo` has. Read from the reflog file: `git stash list` looks at the ref, then at its
/// log, and fails ("bad revision 'refs/stash'") when the last stash goes between the two.
pub fn stashes(repo: &FixtureRepo) -> usize {
    std::fs::read_to_string(repo.root().join(".git/logs/refs/stash"))
        .map(|log| log.lines().count())
        .unwrap_or(0)
}

/// The open question menu of the link (the auto-stash or the diverged push): its caption and its rows.
pub fn question_menu(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Option<(String, Vec<String>)> {
    ws.read_with(cx, |ws, cx| {
        ws.ref_menu().map(|m| {
            let m = m.read(cx);
            (m.title().unwrap_or("").to_string(), m.labels())
        })
    })
}

/// Clicks the row of the open question menu whose label ends with `label`, where it was drawn.
pub fn click_question_row(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    label: &str,
) {
    let (_, rows) = question_menu(cx, ws).expect("the question menu is open");
    let ix = rows
        .iter()
        .position(|l| l.ends_with(label))
        .unwrap_or_else(|| panic!("no row {label:?} in {rows:?}"));
    frames(cx, window, 3);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(format!("question-row-{ix}").into_boxed_str());
    let at = v.debug_bounds(sel).expect("the row was drawn").center();
    v.simulate_click(at, gpui_kit::Modifiers::default());
    v.run_until_parked();
}
