//! Palette commands run the way a person runs them (Ctrl+P, the label typed, Enter) on the real main window,
//! checked against what the terminal UI does with the same command: the trace a focus command leaves, the
//! status line's "ran: ..." echo and "<command>: <reason>" answer, the LFS rows with the default
//! configuration, and the rows an off feature leaves out.

use std::path::Path;

use gitpoulpi_app::keymap::Ctx;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::context::window_state;
use gitpoulpi_desktop::commands::status;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn fixture() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a", "second")
        .unwrap()
        .build()
}

fn open(
    cx: &mut TestAppContext,
    repo: &Path,
    config_dir: &Path,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let backend = Backend::start(repo).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(config_dir)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    opened
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Ctrl+P, the label typed into the palette's field, Enter: what a person does.
fn run_palette(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) {
    press(cx, window, "ctrl-p");
    assert!(
        cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
            .unwrap(),
        "Ctrl+P opens the palette"
    );
    cx.simulate_input(window, label);
    cx.run_until_parked();
    press(cx, window, "enter");
    // Past the dialog's exit transition: whatever it does when it is gone has happened too.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        cx.update_window(window, |_, w, _| w.refresh()).unwrap();
        cx.run_until_parked();
    }
}

fn status_text(cx: &mut TestAppContext) -> String {
    cx.update(|cx| status::current(cx).map(|s| s.to_string()))
        .unwrap_or_default()
}

fn pane(cx: &mut TestAppContext, window: AnyWindowHandle) -> Ctx {
    cx.update_window(window, |_, w, cx| window_state(w, cx).pane)
        .unwrap()
}

#[gpui_kit::test]
fn focus_refs_pane_moves_the_keyboard_to_the_refs_and_says_so(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    run_palette(cx, window, "Navigation: Focus Refs Pane");
    assert_eq!(
        pane(cx, window),
        Ctx::Refs,
        "the Refs pane has the keyboard"
    );
    // The terminal UI's focused Refs pane always shows a selected row: the first one at first.
    let section = cx.update(|cx| ws.read(cx).refs.read(cx).selected_section());
    assert!(section.is_some(), "a row of the Refs is selected");
    assert_eq!(status_text(cx), "ran: Navigation: Focus Refs Pane");
    run_palette(cx, window, "Navigation: Focus Status Pane");
    // The fixture has no local change: the right pane shows the commit's files (its key context).
    assert!(
        matches!(pane(cx, window), Ctx::Status | Ctx::LogFiles),
        "the right pane has the keyboard"
    );
    run_palette(cx, window, "Navigation: Focus Log Pane");
    assert_eq!(pane(cx, window), Ctx::Log);
}

#[gpui_kit::test]
fn focus_refs_filter_puts_the_caret_in_the_filter(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    run_palette(cx, window, "Navigation: Focus Refs Filter");
    let editing = cx
        .update_window(window, |_, w, cx| {
            ws.read(cx).refs.read(cx).filter_focused(w, cx)
        })
        .unwrap();
    assert!(editing, "the Refs filter has the caret");
}

/// A focused text field (here the Refs filter) has a thin focus line: the kit's thick band around fields is
/// off, so the field's own 1 px border takes the focus colour. It stays off when another theme is put on.
#[gpui_kit::test]
fn a_focused_text_field_has_a_thin_focus_line(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    run_palette(cx, window, "Navigation: Focus Refs Filter");
    assert!(cx
        .update_window(window, |_, w, cx| ws
            .read(cx)
            .refs
            .read(cx)
            .filter_focused(w, cx))
        .unwrap());
    let band =
        |cx: &mut TestAppContext| cx.update(|cx| gpui_kit::component::Theme::global(cx).focus_ring);
    assert!(
        !band(cx),
        "no 3 px focus band: the 1 px border is the focus line"
    );
    cx.update(|cx| gitpoulpi_desktop::app::preview_theme("light", cx));
    cx.update(gitpoulpi_desktop::app::restore_theme);
    assert!(!band(cx), "a theme change keeps the thin line");
}

#[gpui_kit::test]
fn the_lfs_rows_run_with_the_default_configuration(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    // `git.lfs_enabled` is on by default: the row is not refused for it (the terminal UI runs it).
    run_palette(cx, window, "LFS: Fetch Objects");
    let text = status_text(cx);
    assert!(!text.contains("turned off"), "{text}");
}

#[gpui_kit::test]
fn an_ai_command_is_not_listed_while_ai_is_off(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    let labels: Vec<String> = cx
        .update_window(window, |_, w, cx| {
            let ctx = window_state(w, cx).palette_context();
            gitpoulpi_desktop::commands::palette::rows("AI: Split Selected Commit...", ctx)
                .iter()
                .map(|r| r.label.to_string())
                .collect()
        })
        .unwrap();
    assert!(
        labels
            .iter()
            .all(|l| !l.starts_with("AI:") && !l.contains("\u{2726}")),
        "{labels:?}"
    );
    // The terminal UI: nothing matches, the palette closes and says so.
    run_palette(cx, window, "AI: Split Selected Commit...");
    assert_eq!(status_text(cx), "no matching command", "{labels:?}");
}

#[gpui_kit::test]
fn a_blocked_row_names_the_command_and_its_reason(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    run_palette(cx, window, "Refs: Rename Selected Branch...");
    assert_eq!(
        status_text(cx),
        "Refs: Rename Selected Branch...: select a local branch in the Refs pane first"
    );
}

fn wait_for_status(cx: &mut TestAppContext, what: &str, done: impl Fn(&str) -> bool) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        cx.run_until_parked();
        let text = status_text(cx);
        if done(&text) {
            return text;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for {what}: {text}"
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[gpui_kit::test]
fn rebase_commands_with_no_rebase_get_git_s_answer(cx: &mut TestAppContext) {
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    // The terminal UI sends them whatever the state: git says no rebase is in progress (not "no merge,
    // cherry-pick or revert").
    for label in ["Rebase: Continue", "Rebase: Skip", "Rebase: Abort"] {
        run_palette(cx, window, label);
        let text = wait_for_status(cx, "git's refusal", |t| t.contains("rebase is in progress"));
        assert!(!text.contains("cherry-pick"), "{label}: {text}");
    }
}

#[gpui_kit::test]
fn a_remote_command_asks_which_remote_first(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .with_remote("origin")
        .unwrap()
        .push("main")
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    // The terminal UI's chooser, even with one remote: the question as caption, the default one marked.
    run_palette(cx, window, "Remote: Copy Remote Name");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the remote chooser is open");
    let (title, labels) = menu.read_with(cx, |m, _| (m.title().map(str::to_string), m.labels()));
    assert_eq!(title.as_deref(), Some("Copy the name of which remote?"));
    assert_eq!(labels, vec!["origin  (default)".to_string()]);
    // At the Push button (the terminal UI's `push_anchor`): above it, its left edge on the button's.
    draw(cx, window);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let push = v.debug_bounds("tb-push").expect("the Push button");
    let row = v.debug_bounds("ref-menu-row-0").expect("the chooser's row");
    assert!(
        row.bottom() <= push.top() && (row.left() - push.left()).abs() < gpui_kit::px(16.0),
        "the chooser opens at the Push button: {row:?} / {push:?}"
    );
    press(cx, window, "enter");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    assert_eq!(status_text(cx), "copied remote name (origin)");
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

fn drawn(cx: &mut TestAppContext, window: AnyWindowHandle, selector: &'static str) -> bool {
    draw(cx, window);
    gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds(selector)
        .is_some()
}

#[gpui_kit::test]
fn create_file_names_the_file_inline_in_the_unstaged_list(cx: &mut TestAppContext) {
    let repo = fixture();
    std::fs::write(repo.root().join("b.txt"), "b").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !ws.read_with(cx, |ws, cx| ws.right.read(cx).is_wip()) {
        assert!(std::time::Instant::now() < deadline, "the WIP lists");
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    // The terminal UI: no dialog, a name field over the Unstaged list's first row, with the keyboard.
    run_palette(cx, window, "Working Changes: Create File");
    assert!(
        !cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
            .unwrap(),
        "no modal"
    );
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).new_file_open()));
    assert!(
        drawn(cx, window, "status-new-file"),
        "the box is drawn in the list"
    );
    assert!(cx
        .update_window(window, |_, w, cx| ws
            .read(cx)
            .right
            .read(cx)
            .new_file_focused(w, cx))
        .unwrap());
    // A name that is taken: refused below the box, which stays.
    cx.simulate_input(window, "a.txt");
    press(cx, window, "enter");
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).new_file_error().is_some()));
    assert!(drawn(cx, window, "status-new-file-error"));
    for _ in 0..5 {
        press(cx, window, "backspace");
    }
    cx.simulate_input(window, "sketch.md");
    press(cx, window, "enter");
    assert!(
        repo.root().join("sketch.md").exists(),
        "h and k are typed, not list keys"
    );
    assert!(ws.read_with(cx, |ws, cx| !ws.right.read(cx).new_file_open()));
    assert_eq!(status_text(cx), "created sketch.md");
    // Esc leaves without creating anything.
    run_palette(cx, window, "Working Changes: Create File");
    cx.simulate_input(window, "never.md");
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, cx| !ws.right.read(cx).new_file_open()));
    assert!(!repo.root().join("never.md").exists());
}

#[gpui_kit::test]
fn the_commit_column_commands_give_the_terminal_ui_s_reasons(cx: &mut TestAppContext) {
    let repo = fixture();
    std::fs::write(repo.root().join("b.txt"), "b").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !ws.read_with(cx, |ws, cx| ws.right.read(cx).is_wip()) {
        assert!(std::time::Instant::now() < deadline, "the WIP row");
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    // Nothing on show to list the history of.
    run_palette(cx, window, "View: Commit Column: File History");
    assert_eq!(status_text(cx), "no file to show the history of");
    // The WIP row is not a commit: no commit menu.
    run_palette(cx, window, "View: Commit Column: Menu of the Selected Row");
    assert_eq!(
        status_text(cx),
        "select a commit first (the WIP row isn't one)"
    );
}

#[gpui_kit::test]
fn the_file_selection_commands_say_what_they_did_or_what_to_do_first(cx: &mut TestAppContext) {
    let repo = fixture();
    std::fs::write(repo.root().join("b.txt"), "b").unwrap();
    std::fs::write(repo.root().join("c.txt"), "c").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
    }) < 2
    {
        assert!(std::time::Instant::now() < deadline, "the WIP lists");
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    // From the Log: no file list has the keyboard.
    run_palette(cx, window, "Files: Select All");
    assert_eq!(
        status_text(cx),
        "select files first (Ctrl+click, Shift+click or Insert)"
    );
    run_palette(cx, window, "Files: Toggle Selection of the Current Row");
    assert_eq!(
        status_text(cx),
        "select files first (Ctrl+click, Shift+click or Insert)"
    );
    run_palette(cx, window, "Files: Clear Selection");
    assert_eq!(status_text(cx), "selection cleared");
    // From the Unstaged list: every file, counted.
    run_palette(cx, window, "Navigation: Focus Status Pane");
    run_palette(cx, window, "Files: Select All");
    assert_eq!(status_text(cx), "2 files selected (Esc clears)");
}

fn reason(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    c: gitpoulpi_app::palette::PaletteCommand,
) -> Option<&'static str> {
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_app::palette::availability::unavailable_reason(
            c,
            window_state(w, cx).palette_context(),
        )
    })
    .unwrap()
}

/// `Stop Soloing` and `Show All Hidden Refs` light up once a ref is soloed or hidden, as in the terminal UI
/// (the desktop never told the palette, so both stayed greyed).
#[gpui_kit::test]
fn stop_soloing_and_show_hidden_follow_the_refs(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::PaletteCommand as P;
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), dir.path());
    assert!(reason(cx, window, P::StopSoloing).is_some());
    assert!(reason(cx, window, P::ShowAllHiddenRefs).is_some());
    let main = repo
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let full = format!("refs/heads/{main}");
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| r.toggle_solo(&full, cx))
    });
    cx.run_until_parked();
    assert_eq!(reason(cx, window, P::StopSoloing), None);
    run_palette(cx, window, "Refs: Stop Soloing (clear every soloed ref)");
    assert!(
        reason(cx, window, P::StopSoloing).is_some(),
        "the solo ended"
    );
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| r.toggle_hidden(&full, cx))
    });
    cx.run_until_parked();
    assert_eq!(reason(cx, window, P::ShowAllHiddenRefs), None);
}

/// With Settings open, the palette greys what would act behind it and keeps the app-wide rows, as the
/// terminal UI's (the desktop never said Settings was open).
#[gpui_kit::test]
fn settings_greys_the_rows_that_act_behind_it(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::PaletteCommand as P;
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    assert_eq!(reason(cx, window, P::Refresh), None);
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::settings::open(None, w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        reason(cx, window, P::Refresh),
        Some(gitpoulpi_i18n::msg::palette::WHY_CLOSE_SETTINGS_FIRST.get())
    );
    assert_eq!(reason(cx, window, P::ChangeTheme), None);
    // Ctrl+P opens the palette over Settings, as in the terminal UI.
    press(cx, window, "ctrl-p");
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
}
