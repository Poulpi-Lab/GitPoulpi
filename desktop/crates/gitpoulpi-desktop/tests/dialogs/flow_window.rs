//! Headless tests of the Flow dialogs on the real main window: a repository with a git-flow workflow
//! (main, develop), the daemon's own plan and run behind the dialog. Start makes a feature branch from
//! its form and is ONE undo entry; Finish, Sync, Promote and Set parent go through the same preview;
//! committed hooks ask before they run (Run without hooks, Trust and run); a conflict stops a run and
//! Continue or Abort answers; the palette says why a command cannot run.

use crate::refs_ops_common;

use gitpoulpi_core::domain::Direction;
use gitpoulpi_core::workflow::{Hooks, Workflow, WorkflowTemplate};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::flow::dialog::{self, FlowDialog, Pick};
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use refs_ops_common::{dialog_open, head, notice, run, wait_until};

type Opened = (AnyWindowHandle, Entity<Workspace>);

fn git_flow() -> Workflow {
    WorkflowTemplate::GitFlow.workflow()
}

/// main <- develop, HEAD on develop.
fn flow_repo(workflow: Option<&Workflow>) -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "base\n", "init")
        .unwrap()
        .branch("develop")
        .unwrap()
        .checkout("develop")
        .unwrap()
        .build();
    if let Some(workflow) = workflow {
        write_workflow(&repo, workflow);
    }
    repo
}

fn write_workflow(repo: &FixtureRepo, workflow: &Workflow) {
    // The state directory is ignored, so the file survives every checkout and never makes the tree dirty.
    let exclude = repo.root().join(".git").join("info").join("exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(&exclude, "/.gitpoulpi/\n").unwrap();
    let path = gitpoulpi_session::workflow_path_for(
        repo.root(),
        gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION,
    );
    gitpoulpi_session::save_shared(&path, workflow, true).unwrap();
}

fn open(cx: &mut TestAppContext, repo: &FixtureRepo, configured: bool) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs.path())),
            &Overrides::default(),
        )
        .unwrap()
    });
    std::mem::forget(prefs);
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let ws = opened.1.clone();
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.flow_view().is_some_and(|v| v.configured() == configured)
        })
    });
    opened
}

fn dialog_of(cx: &mut TestAppContext) -> Entity<FlowDialog> {
    cx.update(|cx| dialog::current(cx))
        .expect("a Flow dialog is open")
}

fn on_dialog<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut FlowDialog, &mut gpui_kit::Window, &mut gpui_kit::Context<FlowDialog>) -> R,
) -> R {
    let d = dialog_of(cx);
    let out = cx
        .update_window(window, |_, w, cx| d.update(cx, |d, cx| f(d, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn phase(cx: &mut TestAppContext) -> &'static str {
    let d = dialog_of(cx);
    d.read_with(cx, |d, _| d.phase_name())
}

fn wait_phase(cx: &mut TestAppContext, what: &'static str) {
    wait_until(cx, what, |cx| phase(cx) == what);
}

fn primary(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
}

fn has_branch(repo: &FixtureRepo, name: &str) -> bool {
    !repo.git(&["branch", "--list", name]).trim().is_empty()
}

/// Starts `feature/<slug>` through the dialog and waits until it is done.
fn start_feature(cx: &mut TestAppContext, window: AnyWindowHandle, slug: &str) {
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window), "the Start dialog opens");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, slug, w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    wait_phase(cx, "done");
}

#[gpui_kit::test]
fn start_makes_the_branch_from_its_form_and_is_one_undo_entry(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window));
    assert_eq!(dialog_of(cx).read_with(cx, |d, _| d.title()), {
        let topics = ws.read_with(cx, |ws, _| ws.flow_view().unwrap().topics().to_vec());
        msg::flow::start_type(topics[0].display_label())
    });
    // The form shows the name the fields render to, or why they do not.
    assert!(dialog_of(cx).read_with(cx, |d, _| d.name()).is_err());
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "login page", w, cx));
    assert_eq!(
        dialog_of(cx).read_with(cx, |d, _| d.name()).unwrap(),
        "feature/login-page"
    );
    primary(cx, window);
    wait_phase(cx, "preview");
    let lines = dialog_of(cx).read_with(cx, |d, _| d.step_lines());
    assert!(lines.len() >= 2, "{lines:?}");
    assert!(
        !has_branch(&repo, "feature/login-page"),
        "a preview changes nothing"
    );
    primary(cx, window);
    wait_phase(cx, "done");
    assert!(has_branch(&repo, "feature/login-page"));
    assert_eq!(head(&repo), "feature/login-page");
    // One action, one undo entry: a single Undo takes the branch and the checkout back.
    run(cx, window, "global.undo");
    wait_until(cx, "the branch gone", |_| {
        !has_branch(&repo, "feature/login-page")
    });
    assert_eq!(head(&repo), "develop");
    assert!(
        ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Redo)),
        "the undo went to the redo stack"
    );
}

#[gpui_kit::test]
fn a_refused_form_says_why_and_the_commands_say_why_they_cannot_run(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    // Finish needs a topic branch; develop is a base.
    run(cx, window, "palette.flow_finish");
    assert_eq!(notice(cx, &ws), msg::flow::WHY_NOT_A_TOPIC.get());
    assert!(!dialog_open(cx, window));
    run(cx, window, "palette.flow_resume");
    assert_eq!(notice(cx, &ws), msg::flow::WHY_NOTHING_STOPPED.get());
    // An empty form is refused on Preview, with the reason, and stays a form.
    run(cx, window, "palette.flow_start_any");
    primary(cx, window);
    assert_eq!(phase(cx), "form");
    assert!(dialog_of(cx).read_with(cx, |d, _| d.message().is_some()));
}

#[gpui_kit::test]
fn finish_merges_the_topic_branch_back_through_its_preview(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, _ws) = open(cx, &repo, true);
    start_feature(cx, window, "done");
    answer_close(cx, window);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "work"]);
    run(cx, window, "palette.flow_finish");
    // Finish has no form: it goes straight to the preview.
    wait_until(cx, "the preview", |cx| phase(cx) == "preview");
    let lines = dialog_of(cx).read_with(cx, |d, _| d.step_lines());
    assert!(!lines.is_empty(), "{lines:?}");
    primary(cx, window);
    wait_phase(cx, "done");
    assert_eq!(head(&repo), "develop");
    assert!(
        !has_branch(&repo, "feature/done"),
        "the finished branch is deleted"
    );
}

/// Closes a finished dialog (its main button is Close).
fn answer_close(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    assert!(!dialog_open(cx, window), "Close closes the dialog");
}

fn hooked(hook: &str) -> Workflow {
    let mut w = git_flow();
    w.hooks = Hooks {
        after_start: vec![hook.to_string()],
        before_finish: Vec::new(),
    };
    w
}

fn hook_command() -> String {
    if cfg!(windows) {
        "echo hello> hook-ran.txt".into()
    } else {
        "echo hello > hook-ran.txt".into()
    }
}

#[gpui_kit::test]
fn untrusted_hooks_ask_before_anything_runs_and_skipping_runs_without_them(
    cx: &mut TestAppContext,
) {
    let repo = flow_repo(Some(&hooked(&hook_command())));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "hooked", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    assert!(dialog_of(cx).read_with(cx, |d, _| !d.trust_open()));
    // Primary on an untrusted preview opens the question; nothing ran, nothing was made.
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    let lines = dialog_of(cx).read_with(cx, |d, _| d.trust_lines());
    assert!(
        lines.iter().any(|l| l.contains(&hook_command())),
        "the commands are shown verbatim: {lines:?}"
    );
    assert!(!has_branch(&repo, "feature/hooked"));
    // Enter answers nothing until an answer was chosen.
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    assert_eq!(phase(cx), "preview");
    on_dialog(cx, window, |d, w, cx| d.hook_trust_pick(Pick::Skip, w, cx));
    wait_phase(cx, "done");
    assert!(has_branch(&repo, "feature/hooked"));
    assert!(
        !repo.root().join("hook-ran.txt").exists(),
        "Run without hooks never runs a hook"
    );
}

#[gpui_kit::test]
fn trusting_the_hooks_remembers_the_answer_and_runs_them(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&hooked(&hook_command())));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "trusted", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    on_dialog(cx, window, |d, w, cx| d.hook_trust_pick(Pick::Trust, w, cx));
    wait_phase(cx, "done");
    assert!(
        repo.root().join("hook-ran.txt").exists(),
        "the trusted hook ran"
    );
    // Remembered: the next preview does not ask again.
    answer_close(cx, window);
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "again", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    assert!(
        dialog_of(cx).read_with(cx, |d, _| !d.trust_open()),
        "a trusted file asks no more"
    );
}

#[gpui_kit::test]
fn sync_brings_the_parent_into_the_branch_through_its_preview(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, _ws) = open(cx, &repo, true);
    start_feature(cx, window, "sy");
    answer_close(cx, window);
    repo.git(&["checkout", "-q", "develop"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "develop moved"]);
    repo.git(&["checkout", "-q", "feature/sy"]);
    run(cx, window, "palette.flow_sync");
    assert!(dialog_open(cx, window));
    assert_eq!(phase(cx), "form", "Sync asks about the stack first");
    primary(cx, window);
    wait_phase(cx, "preview");
    assert!(!dialog_of(cx).read_with(cx, |d, _| d.step_lines().is_empty()));
    primary(cx, window);
    wait_phase(cx, "done");
    repo.git(&["merge-base", "--is-ancestor", "develop", "feature/sy"]);
}

#[gpui_kit::test]
fn promote_brings_a_branch_into_its_environment_branch(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "base\n", "init")
        .unwrap()
        .branch("pre-production")
        .unwrap()
        .branch("production")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("b.txt", "b\n", "ready for the environments")
        .unwrap()
        .build();
    write_workflow(&repo, &WorkflowTemplate::GitlabFlow.workflow());
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_promote");
    assert!(dialog_open(cx, window));
    let targets = dialog_of(cx).read_with(cx, |d, _| d.target_labels());
    assert_eq!(targets.len(), 2, "{targets:?}");
    // The first environment branch is chosen: pre-production takes main.
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    wait_phase(cx, "done");
    repo.git(&["merge-base", "--is-ancestor", "main", "pre-production"]);
    assert!(
        repo.try_git(&["merge-base", "--is-ancestor", "main", "production"])
            .is_none(),
        "one step at a time"
    );
}

#[gpui_kit::test]
fn set_parent_records_the_new_parent(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    start_feature(cx, window, "sp");
    answer_close(cx, window);
    run(cx, window, "palette.flow_set_parent");
    assert!(dialog_open(cx, window));
    on_dialog(cx, window, |d, w, cx| d.set_point("main", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    wait_phase(cx, "done");
    wait_until(cx, "the report shows the parent", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.flow_view()
                .and_then(|v| v.branch("feature/sp").and_then(|b| b.parent.clone()))
                .is_some_and(|p| p.name == "main")
        })
    });
}

#[gpui_kit::test]
fn the_flow_menu_lists_the_rows_and_the_palette_rows_follow_the_workflow(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    let labels: Vec<String> = gitpoulpi_desktop::flow::cmd::menu_rows()
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    let topics = ws.read_with(cx, |ws, _| ws.flow_view().unwrap().topics().to_vec());
    assert!(labels.contains(&msg::flow::start_type(topics[0].display_label())));
    assert!(labels.contains(&msg::flow::MENU_FINISH.get().to_string()));
    assert!(labels.contains(&msg::flow::MENU_SETTINGS.get().to_string()));
    // The generated palette rows: one Start and one New issue per type.
    let entries = gitpoulpi_desktop::flow::cmd::entries();
    assert_eq!(entries.len(), topics.len() * 2);
    // The menu command opens those rows as a menu at the toolbar's Flow button, not a dialog.
    run(cx, window, "git_prefix.flow_menu");
    assert!(!dialog_open(cx, window));
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the Flow menu is open");
    let shown = menu.read_with(cx, |m, _| m.labels());
    assert!(
        labels
            .iter()
            .all(|l| shown.iter().any(|s| s.contains(l.as_str()))),
        "{labels:?} in {shown:?}"
    );
}

#[gpui_kit::test]
fn without_a_workflow_every_command_says_so(cx: &mut TestAppContext) {
    let repo = flow_repo(None);
    let (window, ws) = open(cx, &repo, false);
    for id in [
        "palette.flow_start_any",
        "palette.flow_sync",
        "git_prefix.flow_menu",
    ] {
        run(cx, window, id);
        assert_eq!(notice(cx, &ws), msg::flow::WHY_NOT_CONFIGURED.get(), "{id}");
        assert!(!dialog_open(cx, window), "{id}");
    }
    assert!(gitpoulpi_desktop::flow::cmd::entries().is_empty());
}

#[gpui_kit::test]
fn a_saved_workflow_file_is_read_again_without_a_ref_moving(cx: &mut TestAppContext) {
    let repo = flow_repo(None);
    let (window, ws) = open(cx, &repo, false);
    run(cx, window, "palette.flow_start_any");
    assert!(!dialog_open(cx, window));
    // The Settings page writes the file and asks every tab to read it again.
    write_workflow(&repo, &git_flow());
    cx.update(gitpoulpi_desktop::flow::reload);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    run(cx, window, "palette.flow_start_any");
    assert!(
        dialog_open(cx, window),
        "the commands follow the new workflow"
    );
}

#[gpui_kit::test]
fn the_grouping_toggle_switches_the_sidebar_between_types_and_plain_lists(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::refs::SectionKind;
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    start_feature(cx, window, "g");
    answer_close(cx, window);
    let labels = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(SectionKind::Local))
    };
    wait_until(cx, "the grouped rows", |cx| labels(cx).len() > 3);
    let grouped = labels(cx);
    run(cx, window, "palette.flow_toggle_grouping");
    let plain = labels(cx);
    assert_ne!(grouped, plain, "grouped {grouped:?} vs plain {plain:?}");
    assert!(plain.iter().any(|l| l == "develop"));
    assert_eq!(
        notice(cx, &ws),
        msg::flow::MENU_GROUP_ON.get(),
        "the status line says which lists are shown"
    );
    run(cx, window, "palette.flow_toggle_grouping");
    assert_eq!(labels(cx), grouped);
}

/// `Ctrl+N` over a Flow dialog badges its fields and buttons and not the close cross, as the terminal's
/// `FlowDialog::nav_targets` does.
#[gpui_kit::test]
fn ctrl_n_badges_the_flow_dialogs_controls_but_not_its_cross(cx: &mut TestAppContext) {
    use crate::badges_common::{badge_at, cross_badged, keys_in};
    let repo = flow_repo(Some(&git_flow()));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window));
    keys_in(cx, window, "ctrl-n");
    assert!(badge_at(cx, window, "flow-primary").is_some());
    assert!(!cross_badged(cx, window), "the close cross wears no badge");
}

/// The hook trust answers are the terminal UI's numbered rows: "1. Trust..." above "2. Run without...",
/// one per row on the same left edge (not side-by-side buttons), and a click on a row answers it.
#[gpui_kit::test]
fn the_hook_trust_answers_are_numbered_rows_one_under_the_other(cx: &mut TestAppContext) {
    let repo = flow_repo(Some(&hooked(&hook_command())));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "rows", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let trust = v.debug_bounds("flow-trust").expect("the Trust row");
    let skip = v.debug_bounds("flow-skip").expect("the Run without row");
    assert!(
        skip.top() >= trust.bottom() && (skip.left() - trust.left()).abs() < gpui_kit::px(1.0),
        "one answer per row: {trust:?} / {skip:?}"
    );
    v.simulate_click(skip.center(), Default::default());
    v.run_until_parked();
    wait_phase(cx, "done");
    assert!(
        !repo.root().join("hook-ran.txt").exists(),
        "the clicked row ran without the hooks"
    );
}

/// Type is the terminal UI's dropdown: a click on its band lists the topic types (the chosen one marked),
/// a click on a row picks it and closes the list. The buttons go as the terminal UI's, left to right:
/// the main one, then Back.
///
/// Falsified: with the old check boxes there is no `flow-type-box`; with the old button order Back is
/// left of Start.
#[gpui_kit::test]
fn the_type_is_a_dropdown_and_the_main_button_comes_first(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, centre, click_at, drawn};
    let repo = flow_repo(Some(&git_flow()));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window));
    let labels = dialog_of(cx).read_with(cx, |d, _| d.topic_labels());
    assert!(labels.len() > 1, "{labels:?}");
    assert!(!drawn(cx, window, "flow-type-1"), "the list starts closed");
    let at = centre(cx, window, "flow-type-box");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(drawn(cx, window, "flow-type-1"), "the band opens the list");
    let at = centre(cx, window, "flow-type-1");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(!drawn(cx, window, "flow-type-1"), "a pick closes the list");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "x", w, cx));
    let name = dialog_of(cx).read_with(cx, |d, _| d.name()).unwrap();
    assert!(!name.starts_with("feature/"), "the second type: {name}");
    primary(cx, window);
    wait_phase(cx, "preview");
    let (main, back) = (
        bounds(cx, window, "flow-primary"),
        bounds(cx, window, "flow-secondary"),
    );
    assert!(main.left() < back.left(), "{main:?} then {back:?}");
}

/// The Start form puts its labels beside the fields, in the terminal UI's 16-cell column: the Type band
/// and the branch name start at the same x, right of the label column.
///
/// Falsified: with the labels above (a column instead of a row) the name starts at its row's left.
#[gpui_kit::test]
fn the_start_form_puts_its_labels_beside_the_fields(cx: &mut TestAppContext) {
    use crate::gesture_common::bounds;
    let repo = flow_repo(Some(&git_flow()));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window));
    let row = bounds(cx, window, "flow-name-row");
    let name = bounds(cx, window, "flow-name");
    let band = bounds(cx, window, "flow-type-box");
    let column = gpui_kit::px(dialog::LABEL_COLUMN);
    assert!(name.left() - row.left() >= column, "{name:?} in {row:?}");
    assert!(
        name.top() < row.bottom(),
        "on the label's line: {name:?} {row:?}"
    );
    assert!(
        (band.left() - name.left()).abs() < gpui_kit::px(1.0),
        "the fields share their column: {band:?} {name:?}"
    );
}

/// A branch row of the Refs pane under a workflow says, on hover, its kind, its parent and how far behind
/// it the branch is (the terminal UI's `flow::view::hover_tooltip`): the pointer rests on the row's label.
///
/// Falsified: dropping the flow tooltip from the ref rows (red).
#[gpui_kit::test]
fn a_branch_row_under_a_workflow_says_its_type_and_parent_on_hover(cx: &mut TestAppContext) {
    use crate::gesture_common::{refs_row_centre, settle};
    use gitpoulpi_desktop::panels::log::tips;
    use gitpoulpi_desktop::panels::refs::SectionKind;
    let repo = flow_repo(Some(&git_flow()));
    let (window, ws) = open(cx, &repo, true);
    let view = ws.read_with(cx, |ws, _| ws.flow_view()).unwrap();
    let want = gitpoulpi_app::flow::view::branch_tooltip(&view, "develop")
        .expect("develop is in the report")
        .join("\n");
    assert!(want.lines().count() >= 2, "{want}");
    // The row's label carries the workflow's words (`develop  [base]`).
    let label = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(SectionKind::Local)
                .into_iter()
                .find(|l| l.starts_with("develop"))
        })
    };
    wait_until(cx, "the develop row", |cx| label(cx).is_some());
    let shown = label(cx).unwrap();
    tips::forget_last();
    let at = refs_row_centre(cx, window, &ws, SectionKind::Local, &shown);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Default::default());
    for _ in 0..3 {
        v.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        v.run_until_parked();
    }
    settle(cx, window);
    assert_eq!(tips::last_shown().as_deref(), Some(want.as_str()));
}

/// Start from is the terminal UI's combo that takes a typed value: it starts on the type's parent, a
/// click on its band opens the list (the parent then every local branch, with the search line), a click
/// on a row puts it in the band. The preview's steps sit one terminal cell right of their heading.
///
/// Falsified: with the old plain text box there is no `flow-point-arrow`; with the steps flush with the
/// heading the gap is 0.
#[gpui_kit::test]
fn start_from_is_a_dropdown_and_the_preview_steps_sit_one_cell_in(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, centre, click_at};
    let repo = flow_repo(Some(&git_flow()));
    repo.git(&["branch", "release-candidate"]);
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    assert!(dialog_open(cx, window));
    let point = |cx: &mut TestAppContext| {
        dialog_of(cx).read_with(cx, |d, cx| d.point_text(cx).unwrap_or_default())
    };
    assert_eq!(point(cx), "develop");
    let options = dialog_of(cx).read_with(cx, |d, _| d.point_options().to_vec());
    assert_eq!(
        options.first().map(String::as_str),
        Some("develop"),
        "{options:?}"
    );
    assert!(
        options.iter().any(|o| o == "release-candidate"),
        "{options:?}"
    );
    let at = centre(cx, window, "flow-point-arrow");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    let popup = cx
        .update(|cx| gitpoulpi_desktop::combo_popup::current(cx))
        .expect("the band opens the list");
    let (searchable, rows) = popup.read_with(cx, |p, _| {
        (
            p.searchable(),
            p.rows().iter().map(|r| r.value.clone()).collect::<Vec<_>>(),
        )
    });
    assert!(searchable, "it has the search line that takes a typed name");
    assert_eq!(rows, options);
    let main = rows
        .iter()
        .position(|r| r == "main")
        .expect("main is listed");
    let at = centre(cx, window, &format!("flow-point-row-{main}"));
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert_eq!(point(cx), "main", "a click on a row puts it in the band");
    assert!(
        !dialog_of(cx).read_with(cx, |d, _| d.point_list_open()),
        "and closes the list"
    );
    // Typed text no row holds is taken as it is (the terminal UI's `with_custom`).
    let at = centre(cx, window, "flow-point-box");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(dialog_of(cx).read_with(cx, |d, _| d.point_list_open()));
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("b a s e - x enter");
    v.run_until_parked();
    assert_eq!(point(cx), "base-x", "a typed name is taken");
    on_dialog(cx, window, |d, w, cx| d.set_point("develop", w, cx));
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "login", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    let heading = bounds(cx, window, "flow-steps-heading");
    let step = bounds(cx, window, "flow-step-0");
    let gap = step.left() - heading.left();
    assert!(
        gap > gpui_kit::px(6.0) && gap < gpui_kit::px(10.0),
        "one cell in: {heading:?} {step:?}"
    );
}

/// The hook question as the terminal UI words it (`hook_trust.rs`): the plain question alone the first
/// time; once trusted hooks changed, a heading on its own line above it, bold in the warning colour.
///
/// Falsified: with the old single bold line (the heading in place of the question), the question is
/// not drawn under the changed heading.
#[gpui_kit::test]
fn a_changed_hook_gets_a_warning_heading_above_the_plain_question(cx: &mut TestAppContext) {
    use crate::gesture_common::{drawn, settle};
    let repo = flow_repo(Some(&hooked(&hook_command())));
    let (window, _ws) = open(cx, &repo, true);
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "first", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    settle(cx, window);
    assert!(drawn(cx, window, "flow-trust-question"), "the question");
    assert!(
        !drawn(cx, window, "flow-trust-changed"),
        "nothing changed yet"
    );
    on_dialog(cx, window, |d, w, cx| d.hook_trust_pick(Pick::Trust, w, cx));
    wait_phase(cx, "done");
    answer_close(cx, window);
    // The hook changes: the next start asks again, under the heading.
    write_workflow(&repo, &hooked("echo changed > other.txt"));
    run(cx, window, "palette.flow_start_any");
    on_dialog(cx, window, |d, w, cx| d.set_field(0, "second", w, cx));
    primary(cx, window);
    wait_phase(cx, "preview");
    primary(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.trust_open()));
    settle(cx, window);
    assert!(drawn(cx, window, "flow-trust-changed"), "the heading");
    assert!(crate::gesture_common::is_bold(
        cx,
        window,
        "flow-trust-changed"
    ));
    assert!(!crate::gesture_common::is_bold(
        cx,
        window,
        "flow-trust-question"
    ));
    let heading = crate::gesture_common::bounds(cx, window, "flow-trust-changed");
    let question = crate::gesture_common::bounds(cx, window, "flow-trust-question");
    assert!(
        question.top() >= heading.bottom(),
        "{heading:?} above {question:?}"
    );
}
