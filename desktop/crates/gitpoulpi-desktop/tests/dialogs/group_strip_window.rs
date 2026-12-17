//! A grouped push stopped on the conflicts of one remote shows the terminal UI's strip over the Log
//! (`push_group_ui::strip`): its words, Continue greyed until the resolution is concluded, Abort group; once
//! the merge is committed Continue lights, and a press sends the run on to push everywhere.

use crate::refs_ops_common;

use gitpoulpi_core::domain::{
    GroupMode, OperationKind, RemoteGroupPlan, RemoteGroupRunRequest, RunTarget,
};
use gitpoulpi_i18n::msg::push_group as msg;
use gitpoulpi_link::Action;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{TestAppContext, VisualTestContext};
use refs_ops_common::*;
use std::cell::RefCell;
use std::rc::Rc;

/// `main` with `shared.txt` committed locally as "mine", tracked on origin and pushed to gitlab, where
/// someone else changed the same line: the grouped push stops on gitlab's merge.
fn conflicting() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .commit_file("shared.txt", "base\n", "add shared")
        .unwrap()
        .with_origin()
        .unwrap()
        .with_remote("gitlab")
        .unwrap()
        .push("main")
        .unwrap()
        .push_to("gitlab", "main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .push_targets("main", &["gitlab"])
        .unwrap()
        .write_worktree("shared.txt", b"mine\n")
        .unwrap()
        .stage("shared.txt")
        .unwrap()
        .commit("mine")
        .unwrap()
        .build();
    let bare = repo.git_in_named_remote("gitlab", &["rev-parse", "--absolute-git-dir"]);
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("w");
    let run = |cwd: &std::path::Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=Else", "-c", "user.email=else@example.com"])
            .args(args)
            .current_dir(cwd)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(
        scratch.path(),
        &[
            "clone",
            "--branch",
            "main",
            bare.trim(),
            dir.to_str().unwrap(),
        ],
    );
    std::fs::write(dir.join("shared.txt"), "theirs\n").unwrap();
    run(&dir, &["commit", "-am", "theirs"]);
    run(&dir, &["push", "origin", "main"]);
    repo
}

fn drawn(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, id: &'static str) -> bool {
    draw_frames(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .is_some()
}

#[gpui_kit::test]
fn a_paused_grouped_push_shows_its_strip_and_continue_lights_once_resolved(
    cx: &mut TestAppContext,
) {
    let repo = conflicting();
    let (window, ws) = open_waiting(cx, &repo, "main");
    // The plan the daemon suggests (gitlab: merge from it), run as the plan step's Run does.
    let plan = ws.read_with(cx, |ws, _| {
        ws.backend().call_typed::<RemoteGroupPlan>(
            OperationKind::RemoteGroupPlan,
            serde_json::json!({ "branch": "main" }),
        )
    });
    let got: Rc<RefCell<Option<RemoteGroupPlan>>> = Rc::default();
    let into = got.clone();
    cx.foreground_executor()
        .spawn(async move {
            *into.borrow_mut() = plan.await.ok();
        })
        .detach();
    wait_until(cx, "the plan", |_| got.borrow().is_some());
    let plan = got.borrow_mut().take().unwrap();
    let request = RemoteGroupRunRequest {
        branch: "main".into(),
        mode: GroupMode::Push,
        targets: plan
            .targets
            .iter()
            .map(|t| RunTarget::from_planned(t, t.suggested))
            .collect(),
        ..Default::default()
    };
    ws.read_with(cx, |ws, _| {
        ws.backend()
            .submit(Action::RemoteGroupRun(Box::new(request)))
    });
    wait_until(cx, "the paused group", |cx| {
        ws.read_with(cx, |ws, _| ws.paused_group().is_some())
    });
    let paused = ws.read_with(cx, |ws, _| ws.paused_group()).unwrap();
    assert_eq!(paused.remote, "gitlab");
    assert!(!paused.ready, "the merge is not concluded yet");
    assert!(drawn(cx, window, "group-strip"), "the strip is drawn");
    assert!(drawn(cx, window, "group-continue") && drawn(cx, window, "group-abort"));
    assert!(drawn(cx, window, "group-strip-text-0"));
    assert_eq!(
        gitpoulpi_desktop::app::group_strip::strip_text(&paused),
        msg::strip_waiting("gitlab")
    );
    // Greyed: a press leaves the run where it is.
    let at = VisualTestContext::from_window(window, cx)
        .debug_bounds("group-continue")
        .unwrap()
        .center();
    VisualTestContext::from_window(window, cx).simulate_click(at, gpui_kit::Modifiers::default());
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.paused_group().is_some()));

    // The conflict resolved and the merge committed: Continue lights.
    std::fs::write(repo.root().join("shared.txt"), "both\n").unwrap();
    repo.git(&["add", "shared.txt"]);
    repo.git(&["commit", "--no-edit"]);
    wait_until(cx, "the group ready", |cx| {
        ws.read_with(cx, |ws, _| ws.paused_group().is_some_and(|p| p.ready))
    });
    let at = VisualTestContext::from_window(window, cx)
        .debug_bounds("group-continue")
        .unwrap()
        .center();
    VisualTestContext::from_window(window, cx).simulate_click(at, gpui_kit::Modifiers::default());
    wait_until(cx, "the run sent on", |cx| {
        ws.read_with(cx, |ws, _| ws.paused_group().is_none())
    });
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    wait_until(cx, "gitlab has the merge", |_| {
        repo.git_in_named_remote("gitlab", &["rev-parse", "main"])
            .trim()
            == head
    });
    assert!(!drawn(cx, window, "group-strip"));
}
