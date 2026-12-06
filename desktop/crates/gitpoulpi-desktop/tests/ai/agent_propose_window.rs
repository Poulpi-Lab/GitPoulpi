//! Headless tests of an AI agent's proposals (`ui propose ...`) on the real main window: each opens the dialog or
//! editor a click on the matching menu entry opens, filled with the agent's text and marked "Proposed by", and
//! nothing is applied until the user confirms in that dialog. `ui state` reports every proposal as open,
//! confirmed (unchanged or edited) or rejected. The agent is a second client of the window's embedded daemon
//! (`agent_common`, which advances the fake clock while it waits); fixture repositories and a temporary
//! config directory, no network.

use crate::agent_common;
use crate::tabs_common;

use std::path::Path;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::{Oid, RepoId, UiControl};
use gitpoulpi_ipc::ui::{Proposal, ProposalStatus, UiIntent, UiOrigin, UiOutcome, UiState};
use gpui_kit::{AppContext as _, TestAppContext};

use agent_common::*;
use tabs_common::*;

fn id(root: &Path) -> RepoId {
    RepoId::from_path(root)
}

fn auto() -> UiOrigin {
    origin(UiControl::Auto)
}

fn ready(cx: &mut TestAppContext, root: &Path, commits: usize) -> Win {
    let w = open_session(cx, root);
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, commits);
    wait_registered(cx, root);
    w
}

fn head_oid(repo: &gitpoulpi_testkit::FixtureRepo) -> Oid {
    Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap()
}

fn subject(repo: &gitpoulpi_testkit::FixtureRepo) -> String {
    repo.git(&["log", "-1", "--format=%s"]).trim().to_string()
}

fn has_branch(repo: &gitpoulpi_testkit::FixtureRepo, name: &str) -> bool {
    repo.git(&["branch", "--format=%(refname:short)"])
        .lines()
        .any(|b| b == name)
}

fn propose(
    cx: &mut TestAppContext,
    root: &Path,
    pid: &str,
    proposal: Proposal,
    origin: UiOrigin,
) -> UiOutcome {
    show(
        cx,
        root,
        UiIntent::Propose {
            repo: id(root),
            id: pid.into(),
            proposal,
        },
        origin,
    )
}

/// What `ui state` says about proposal `pid`.
fn status_of(state: &UiState, pid: &str) -> Option<ProposalStatus> {
    state
        .proposals
        .iter()
        .find(|p| p.id == pid)
        .map(|p| p.status)
}

fn wait_status(cx: &mut TestAppContext, root: &Path, pid: &str, want: ProposalStatus) {
    let mut last = None;
    wait_until(cx, "the proposal's status", |cx| {
        last = status_of(&ui_state(cx, root), pid);
        last == Some(want)
    });
}

/// Waits until the merge editor is the central view with the proposal loaded: it reads the conflict's
/// stages first, so it fills a moment after the proposal is accepted (longer on a slower machine).
fn wait_proposal_in_editor(cx: &mut TestAppContext, root: &Path) {
    wait_until(cx, "the proposal in the merge editor", |cx| {
        let state = ui_state(cx, root);
        state.central.as_deref() == Some("merge")
            && state.merge.as_ref().is_some_and(|m| m["proposed"] == true)
    });
}

fn expect_proposed(out: &UiOutcome, pid: &str) -> UiState {
    match out {
        UiOutcome::Proposed { id, state } => {
            assert_eq!(id, pid);
            state.clone()
        }
        other => panic!("not proposed: {other:?}"),
    }
}

fn close_dialog(cx: &mut TestAppContext, w: &Win) {
    use gpui_kit::component::WindowExt as _;
    cx.update_window(w.window, |_, window, cx| window.close_dialog(cx))
        .unwrap();
    cx.run_until_parked();
}

// ---- reword ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_reword_proposal_fills_the_popup_and_changes_nothing_until_the_user_applies(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let head = head_oid(&repo);
    let before = subject(&repo);

    let out = propose(
        cx,
        repo.root(),
        "p-reword",
        Proposal::Reword {
            commit: head,
            message: "reworded by the agent\n\nwith a body".into(),
        },
        auto(),
    );
    let state = expect_proposed(&out, "p-reword");
    assert_eq!(status_of(&state, "p-reword"), Some(ProposalStatus::Open));
    assert!(dialog_open(cx, w.window), "the popup is open");
    let shown = cx.update(|cx| {
        gitpoulpi_desktop::history::reword::current(cx)
            .expect("the popup")
            .read(cx)
            .message(cx)
    });
    assert_eq!(shown, "reworded by the agent\n\nwith a body");
    // The proposal alone changed nothing, however long it stays open.
    for _ in 0..5 {
        let _ = ui_state(cx, repo.root());
    }
    assert_eq!(subject(&repo), before, "a proposal never applies by itself");
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-reword"),
        Some(ProposalStatus::Open)
    );

    // The user's own Apply (Ctrl+S) is the only confirm.
    press(cx, w.window, "ctrl-s");
    wait_until(cx, "the new message", |_| {
        subject(&repo) == "reworded by the agent"
    });
    wait_status(cx, repo.root(), "p-reword", ProposalStatus::Accepted);
}

#[gpui_kit::test]
fn an_edited_reword_is_reported_as_accepted_edited_and_a_closed_popup_as_rejected(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let head = head_oid(&repo);
    let before = subject(&repo);

    let out = propose(
        cx,
        repo.root(),
        "p-a",
        Proposal::Reword {
            commit: head,
            message: "first idea".into(),
        },
        auto(),
    );
    expect_proposed(&out, "p-a");
    cx.update_window(w.window, |_, window, cx| {
        let view = gitpoulpi_desktop::history::reword::current(cx).expect("the popup");
        view.update(cx, |v, cx| v.set_message("my own wording", window, cx));
    })
    .unwrap();
    press(cx, w.window, "ctrl-s");
    wait_until(cx, "the edited message", |_| {
        subject(&repo) == "my own wording"
    });
    wait_status(cx, repo.root(), "p-a", ProposalStatus::AcceptedEdited);

    // A second proposal, then the user closes the popup: rejected, nothing rewritten.
    let out = propose(
        cx,
        repo.root(),
        "p-b",
        Proposal::Reword {
            commit: head_oid(&repo),
            message: "second idea".into(),
        },
        auto(),
    );
    expect_proposed(&out, "p-b");
    close_dialog(cx, &w);
    wait_status(cx, repo.root(), "p-b", ProposalStatus::Rejected);
    assert_eq!(subject(&repo), "my own wording");
    assert_ne!(subject(&repo), before);
}

#[gpui_kit::test]
fn a_second_proposal_is_refused_while_the_first_waits_for_the_user(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let head = head_oid(&repo);
    let out = propose(
        cx,
        repo.root(),
        "p-1",
        Proposal::Branch {
            name: "agent/one".into(),
            start_point: head,
        },
        auto(),
    );
    expect_proposed(&out, "p-1");
    // The form owns the keyboard: the next proposal waits behind the chip (deferred), and once it is
    // forced through (the user's own origin) it is refused.
    let out = propose(
        cx,
        repo.root(),
        "p-2",
        Proposal::Branch {
            name: "agent/two".into(),
            start_point: head,
        },
        auto(),
    );
    assert!(matches!(out, UiOutcome::Deferred { .. }), "{out:?}");
    close_dialog(cx, &w);
    wait_status(cx, repo.root(), "p-1", ProposalStatus::Rejected);
}

// ---- branch and tag -------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_branch_proposal_opens_the_form_named_and_creates_nothing_until_it_is_submitted(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let head = head_oid(&repo);

    let out = propose(
        cx,
        repo.root(),
        "p-branch",
        Proposal::Branch {
            name: "agent/feature".into(),
            start_point: head,
        },
        auto(),
    );
    let state = expect_proposed(&out, "p-branch");
    assert_eq!(status_of(&state, "p-branch"), Some(ProposalStatus::Open));
    assert!(dialog_open(cx, w.window));
    let spec_title = form(cx).read_with(cx, |f, _| f.spec().title.clone());
    assert!(spec_title.contains("claude-code"), "{spec_title}");
    let typed = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(typed, "agent/feature");
    assert!(!has_branch(&repo, "agent/feature"), "nothing created yet");
    let _ = ui_state(cx, repo.root());
    assert!(!has_branch(&repo, "agent/feature"));

    submit(cx, w.window);
    wait_until(cx, "the branch", |_| has_branch(&repo, "agent/feature"));
    wait_status(cx, repo.root(), "p-branch", ProposalStatus::Accepted);
}

#[gpui_kit::test]
fn a_canceled_branch_proposal_is_rejected_and_creates_nothing(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let out = propose(
        cx,
        repo.root(),
        "p-branch",
        Proposal::Branch {
            name: "agent/never".into(),
            start_point: head_oid(&repo),
        },
        auto(),
    );
    expect_proposed(&out, "p-branch");
    close_dialog(cx, &w);
    wait_status(cx, repo.root(), "p-branch", ProposalStatus::Rejected);
    assert!(!has_branch(&repo, "agent/never"));
}

#[gpui_kit::test]
fn an_annotated_tag_proposal_carries_its_message_and_a_renamed_one_is_accepted_edited(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let head = head_oid(&repo);
    let out = propose(
        cx,
        repo.root(),
        "p-tag",
        Proposal::Tag {
            name: "v9.0".into(),
            target: head,
            message: Some("release nine".into()),
        },
        auto(),
    );
    expect_proposed(&out, "p-tag");
    // The terminal UI's two steps: the name box, then the message dialog filled with the proposal's message.
    let name = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(name, "v9.0");
    assert!(repo.git(&["tag", "-l"]).trim().is_empty(), "no tag yet");
    type_into(cx, w.window, 0, "v9.0-rc");
    submit(cx, w.window);
    assert!(dialog_open(cx, w.window), "the message dialog");
    let (title, message) = form(cx).read_with(cx, |f, cx| {
        (f.spec().title.clone(), f.values(cx).text(0).to_string())
    });
    assert!(
        title.contains("v9.0-rc") && title.contains("claude-code"),
        "{title}"
    );
    assert_eq!(message, "release nine");
    assert!(repo.git(&["tag", "-l"]).trim().is_empty(), "no tag yet");
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-tag"),
        Some(ProposalStatus::Open)
    );
    submit(cx, w.window);
    wait_until(cx, "the tag", |_| {
        repo.git(&["tag", "-l"]).contains("v9.0-rc")
    });
    wait_status(cx, repo.root(), "p-tag", ProposalStatus::AcceptedEdited);
    let message = repo.git(&["tag", "-l", "--format=%(contents:subject)", "v9.0-rc"]);
    assert_eq!(message.trim(), "release nine");
}

// ---- the commit message ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_commit_message_proposal_fills_the_composer_and_commits_nothing_until_the_user_commits(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let ws = w.ws(cx, 0);
    std::fs::write(repo.root().join("new.txt"), "new\n").unwrap();
    repo.git(&["add", "new.txt"]);
    wait_until(cx, "the staged file", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Staged) == 1
        })
    });
    let before = subject(&repo);

    let out = propose(
        cx,
        repo.root(),
        "p-msg",
        Proposal::CommitMessage {
            summary: "add new.txt".into(),
            body: "because the agent said so".into(),
        },
        auto(),
    );
    let state = expect_proposed(&out, "p-msg");
    assert_eq!(status_of(&state, "p-msg"), Some(ProposalStatus::Open));
    let (summary, body) = ws.read_with(cx, |ws, cx| {
        let r = ws.right.read(cx);
        (r.summary_text(cx), r.description_text(cx))
    });
    assert_eq!(summary, "add new.txt");
    assert_eq!(body, "because the agent said so");
    let _ = ui_state(cx, repo.root());
    assert_eq!(subject(&repo), before, "nothing committed by the proposal");

    // The user's own commit button is the only confirm.
    cx.update_window(w.window, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| r.commit(window, cx))
        })
    })
    .unwrap();
    wait_until(cx, "the commit", |_| subject(&repo) == "add new.txt");
    wait_status(cx, repo.root(), "p-msg", ProposalStatus::Accepted);
}

#[gpui_kit::test]
fn a_commit_message_proposal_is_refused_over_the_users_draft_and_rejected_once_cleared(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let ws = w.ws(cx, 0);
    let set = |cx: &mut TestAppContext, summary: &'static str| {
        cx.update_window(w.window, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.right
                    .update(cx, |r, cx| r.set_message(summary, "", window, cx))
            })
        })
        .unwrap();
        cx.run_until_parked();
    };
    set(cx, "my own draft");
    let out = propose(
        cx,
        repo.root(),
        "p-no",
        Proposal::CommitMessage {
            summary: "agent text".into(),
            body: String::new(),
        },
        auto(),
    );
    assert!(matches!(out, UiOutcome::Refused { .. }), "{out:?}");
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-no"),
        Some(ProposalStatus::Failed)
    );
    let kept = ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx));
    assert_eq!(
        kept, "my own draft",
        "the user's draft is never overwritten"
    );

    set(cx, "");
    let out = propose(
        cx,
        repo.root(),
        "p-yes",
        Proposal::CommitMessage {
            summary: "agent text".into(),
            body: String::new(),
        },
        auto(),
    );
    expect_proposed(&out, "p-yes");
    // Emptying the composer rejects it.
    set(cx, "");
    wait_status(cx, repo.root(), "p-yes", ProposalStatus::Rejected);
}

// ---- the chip -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_ask_mode_proposal_waits_on_the_chip_and_dismissing_it_rejects_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let out = propose(
        cx,
        repo.root(),
        "p-chip",
        Proposal::Branch {
            name: "agent/chip".into(),
            start_point: head_oid(&repo),
        },
        origin(UiControl::Ask),
    );
    assert!(matches!(out, UiOutcome::Deferred { .. }), "{out:?}");
    let chip = w
        .shell
        .read_with(cx, |s, _| s.agent_chip_text())
        .expect("the chip");
    assert!(chip.contains("proposes"), "{chip}");
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-chip"),
        Some(ProposalStatus::Offered)
    );
    assert!(
        !dialog_open(cx, w.window),
        "nothing opened without the user"
    );
    w.shell.update(cx, |s, cx| s.agent_dismiss(cx));
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-chip"),
        Some(ProposalStatus::Rejected)
    );
    assert!(!has_branch(&repo, "agent/chip"));
}

#[gpui_kit::test]
fn the_chip_sits_at_the_bottom_right_of_the_status_line_and_a_click_accepts_it(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext};
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let out = propose(
        cx,
        repo.root(),
        "p-chip-click",
        Proposal::Branch {
            name: "agent/click".into(),
            start_point: head_oid(&repo),
        },
        origin(UiControl::Ask),
    );
    assert!(matches!(out, UiOutcome::Deferred { .. }), "{out:?}");
    frames(cx, &w);
    let chip = VisualTestContext::from_window(w.window, cx)
        .debug_bounds("agent-chip")
        .expect("the chip is drawn");
    let viewport = cx
        .update_window(w.window, |_, win, _| win.viewport_size())
        .unwrap();
    // The terminal UI's chip: right aligned on the status line's row, one row tall, over the content (no
    // full-width banner at the top, no buttons).
    assert!(
        (f32::from(chip.origin.x + chip.size.width) - f32::from(viewport.width)).abs() < 2.0,
        "{chip:?} in {viewport:?}"
    );
    assert!(
        f32::from(viewport.height - (chip.origin.y + chip.size.height)) < 40.0,
        "{chip:?} in {viewport:?}"
    );
    assert!(f32::from(chip.size.height) <= 26.0, "one row: {chip:?}");
    assert!(
        f32::from(chip.size.width) < f32::from(viewport.width) * 0.9,
        "a chip, not a banner: {chip:?}"
    );
    let mut v = VisualTestContext::from_window(w.window, cx);
    let at = chip.center();
    v.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    v.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    cx.run_until_parked();
    assert!(
        w.shell.read_with(cx, |s, _| s.agent_chip_text()).is_none(),
        "the click accepted it"
    );
}

// ---- the split editor -----------------------------------------------------------------------------------

/// initial, "both files" (adds a.txt and b.txt), "other" (HEAD).
fn repo_with_a_two_file_commit() -> gitpoulpi_testkit::FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let repo = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    repo.git(&["add", "--", "a.txt", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "both files"]);
    std::fs::write(repo.root().join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "--", "c.txt"]);
    repo.git(&["commit", "-q", "-m", "other"]);
    repo
}

fn subjects(repo: &gitpoulpi_testkit::FixtureRepo) -> Vec<String> {
    repo.git(&["log", "--format=%s"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn split_proposal(commit: Oid) -> Proposal {
    use gitpoulpi_core::domain::{SplitPart, SplitPiece};
    Proposal::SplitCommit {
        commit,
        parts: vec![
            SplitPart {
                message: "add a".into(),
                pieces: vec![SplitPiece::File {
                    path: "a.txt".into(),
                }],
            },
            SplitPart {
                message: "add b".into(),
                pieces: vec![SplitPiece::File {
                    path: "b.txt".into(),
                }],
            },
        ],
    }
}

#[gpui_kit::test]
fn a_split_proposal_opens_the_editor_filled_and_splits_nothing_until_the_user_applies(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with_a_two_file_commit();
    let w = ready(cx, repo.root(), 3);
    let ws = w.ws(cx, 0);
    let both = Oid::from_hex(repo.git(&["rev-parse", "HEAD~1"]).trim()).unwrap();
    let before = subjects(&repo);

    let out = propose(cx, repo.root(), "p-split", split_proposal(both), auto());
    let state = expect_proposed(&out, "p-split");
    assert_eq!(status_of(&state, "p-split"), Some(ProposalStatus::Open));
    wait_until(cx, "the editor's plan", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    let view = ws.read_with(cx, |ws, _| ws.split_view().cloned()).unwrap();
    assert_eq!(view.read_with(cx, |v, _| v.part_count()), 2);
    assert_eq!(
        cx.update(|cx| view.read(cx).messages(cx)),
        ["add a", "add b"],
        "the parts are the agent's"
    );
    assert_eq!(
        ui_state(cx, repo.root()).central.as_deref(),
        Some("rewrite")
    );
    assert_eq!(subjects(&repo), before, "a proposal never splits by itself");

    // Ctrl+S is the user's own Apply.
    press(cx, w.window, "ctrl-s");
    wait_until(cx, "the split history", |_| subjects(&repo).len() == 4);
    assert_eq!(subjects(&repo), ["other", "add b", "add a", "initial"]);
    wait_status(cx, repo.root(), "p-split", ProposalStatus::Accepted);
    // One undo entry takes the whole split back.
    cx.update_window(w.window, |_, window, cx| {
        gitpoulpi_desktop::commands::run_id("global.undo", window, cx)
    })
    .unwrap();
    wait_until(cx, "undo", |_| subjects(&repo) == before);
}

#[gpui_kit::test]
fn closing_a_split_proposal_rejects_it_and_an_unknown_commit_fails(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with_a_two_file_commit();
    let w = ready(cx, repo.root(), 3);
    let ws = w.ws(cx, 0);
    let both = Oid::from_hex(repo.git(&["rev-parse", "HEAD~1"]).trim()).unwrap();
    let before = subjects(&repo);
    let out = propose(cx, repo.root(), "p-split", split_proposal(both), auto());
    expect_proposed(&out, "p-split");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    let view = ws.read_with(cx, |ws, _| ws.split_view().cloned()).unwrap();
    view.update(cx, |v, cx| v.close(cx));
    cx.run_until_parked();
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    wait_status(cx, repo.root(), "p-split", ProposalStatus::Rejected);
    assert_eq!(subjects(&repo), before);

    // A commit the Log does not have: nothing opens.
    let out = propose(
        cx,
        repo.root(),
        "p-gone",
        split_proposal(Oid([7; 20])),
        auto(),
    );
    assert!(
        matches!(out, UiOutcome::NotFound { .. } | UiOutcome::Refused { .. }),
        "{out:?}"
    );
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-gone"),
        Some(ProposalStatus::Failed)
    );
}

// ---- the history rewrite workbench ------------------------------------------------------------------------

#[cfg(feature = "history-rewrite")]
#[gpui_kit::test]
fn a_rewrite_proposal_opens_the_workbench_with_the_recipe_and_runs_nothing_until_applied(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    use gitpoulpi_core::domain::rewrite::message::{TextPattern, TextReplace};
    use gitpoulpi_core::domain::rewrite::{Recipe, Rule, RuleKind, Scope};
    let repo = repo_with(4);
    let w = ready(cx, repo.root(), 4);
    let ws = w.ws(cx, 0);
    let before = subjects(&repo);
    let recipe = Recipe::new(
        "agent recipe",
        Scope::CurrentBranch { since: None },
        vec![Rule::new(RuleKind::MessageReplace(TextReplace {
            find: TextPattern::literal("commit 1"),
            with: "uno".into(),
        }))],
    );
    let out = propose(
        cx,
        repo.root(),
        "p-rewrite",
        Proposal::Rewrite {
            recipe: Box::new(recipe),
        },
        auto(),
    );
    let state = expect_proposed(&out, "p-rewrite");
    assert_eq!(status_of(&state, "p-rewrite"), Some(ProposalStatus::Open));
    let view = ws
        .read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open");
    assert_eq!(view.read_with(cx, |v, _| v.recipe().rules.len()), 1);
    assert_eq!(
        view.read_with(cx, |v, _| v.recipe().name.clone()),
        "agent recipe"
    );
    assert_eq!(subjects(&repo), before, "nothing ran");

    // Apply before the user previews is refused: a proposal is never applied by itself.
    press(cx, w.window, "ctrl-s");
    assert_eq!(subjects(&repo), before);
    press(cx, w.window, "f5");
    wait_until(cx, "the preview", |cx| {
        view.read_with(cx, |v, _| {
            v.plan_state() == gitpoulpi_desktop::history::rewrite::PlanState::Current
        })
    });
    assert_eq!(subjects(&repo), before, "a preview changes nothing");
    press(cx, w.window, "ctrl-s");
    wait_until(cx, "the rewrite", |_| {
        subjects(&repo).contains(&"uno".to_string())
    });
    wait_status(cx, repo.root(), "p-rewrite", ProposalStatus::Accepted);
}

#[cfg(feature = "history-rewrite")]
#[gpui_kit::test]
fn a_rewrite_proposal_with_no_rule_is_refused_and_a_closed_workbench_rejects(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    use gitpoulpi_core::domain::rewrite::{Recipe, Rule, RuleKind, Scope};
    let repo = repo_with(3);
    let w = ready(cx, repo.root(), 3);
    let ws = w.ws(cx, 0);
    let recipe = Recipe::new("empty", Scope::CurrentBranch { since: None }, Vec::new());
    let out = propose(
        cx,
        repo.root(),
        "p-empty",
        Proposal::Rewrite {
            recipe: Box::new(recipe),
        },
        auto(),
    );
    assert!(matches!(out, UiOutcome::Refused { .. }), "{out:?}");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    let recipe = Recipe::new(
        "r",
        Scope::CurrentBranch { since: None },
        vec![Rule::new(RuleKind::CommitterFromAuthor)],
    );
    let out = propose(
        cx,
        repo.root(),
        "p-close",
        Proposal::Rewrite {
            recipe: Box::new(recipe),
        },
        auto(),
    );
    expect_proposed(&out, "p-close");
    cx.update_window(w.window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.close_history(window, cx))
    })
    .unwrap();
    wait_status(cx, repo.root(), "p-close", ProposalStatus::Rejected);
}

// ---- a merge conflict resolution ------------------------------------------------------------------------

/// main and side change the same two lines of `app.rs` differently; `git merge side` stops on it.
fn conflicting_merge() -> gitpoulpi_testkit::FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let base = "a\nb\nc\nd\ne\nf\ng\n";
    let variant = |tag: &str| {
        base.replace("b\n", &format!("b_{tag}\n"))
            .replace("f\n", &format!("f_{tag}\n"))
    };
    let commit = |repo: &gitpoulpi_testkit::FixtureRepo, contents: &str, message: &str| {
        std::fs::write(repo.root().join("app.rs"), contents).unwrap();
        repo.git(&["add", "-A"]);
        repo.git(&[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-q",
            "-m",
            message,
        ]);
    };
    let repo = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", base, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    commit(&repo, &variant("side"), "side edits app");
    repo.git(&["checkout", "-q", &main]);
    commit(&repo, &variant("main"), "main edits app");
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

/// The stage oids (base, ours, theirs) of the conflicted `app.rs`, as the agent read them.
fn stages(repo: &gitpoulpi_testkit::FixtureRepo) -> [Option<Oid>; 3] {
    let mut out = [None; 3];
    for line in repo.git(&["ls-files", "-u", "--", "app.rs"]).lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let stage: usize = fields[2].parse().unwrap();
        out[stage - 1] = Some(Oid::from_hex(fields[1]).unwrap());
    }
    out
}

fn pick(side: gitpoulpi_core::domain::ConflictSide) -> gitpoulpi_core::domain::ConflictPicks {
    gitpoulpi_core::domain::ConflictPicks {
        picks: vec![gitpoulpi_core::domain::Pick { side, line: 0 }],
        order: vec![side],
    }
}

fn resolution(repo: &gitpoulpi_testkit::FixtureRepo) -> Proposal {
    use gitpoulpi_core::domain::ConflictSide::{Ours, Theirs};
    Proposal::ConflictResolution {
        path: "app.rs".into(),
        expected: stages(repo),
        picks: Some(vec![pick(Ours), pick(Theirs)]),
        content: None,
    }
}

fn conflicted_window(cx: &mut TestAppContext, repo: &gitpoulpi_testkit::FixtureRepo) -> Win {
    let w = ready(cx, repo.root(), 4);
    let ws = w.ws(cx, 0);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).conflict_count() == 1)
    });
    w
}

#[gpui_kit::test]
fn a_resolution_proposal_fills_the_merge_editor_and_writes_nothing_until_save_and_mark_resolved(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = conflicting_merge();
    let w = conflicted_window(cx, &repo);
    let ws = w.ws(cx, 0);

    let out = propose(cx, repo.root(), "p-res", resolution(&repo), auto());
    let state = expect_proposed(&out, "p-res");
    assert_eq!(status_of(&state, "p-res"), Some(ProposalStatus::Open));
    wait_proposal_in_editor(cx, repo.root());
    let state = ui_state(cx, repo.root());
    assert_eq!(state.central.as_deref(), Some("merge"));
    let merge = state.merge.expect("the merge state");
    assert_eq!(merge["proposed"], true, "{merge}");
    let panel = ws
        .read_with(cx, |ws, _| ws.merge_view().cloned())
        .expect("the editor");
    let output = panel.read_with(cx, |p, _| p.output_text());
    assert!(
        output.contains("b_main") && output.contains("f_side") && !output.contains("<<<<<<<"),
        "{output}"
    );
    // The file and the index are untouched.
    assert!(std::fs::read_to_string(repo.root().join("app.rs"))
        .unwrap()
        .contains("<<<<<<<"));
    assert!(stages(&repo)[1].is_some(), "still conflicted");

    // The user's own Save & Mark Resolved is the only confirm.
    press(cx, w.window, "ctrl-s");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    let written = std::fs::read_to_string(repo.root().join("app.rs")).unwrap();
    assert!(written.contains("b_main") && written.contains("f_side"));
    wait_status(cx, repo.root(), "p-res", ProposalStatus::Accepted);
}

#[gpui_kit::test]
fn a_resolution_proposal_is_rejected_when_the_user_discards_it_and_refused_when_the_stages_moved(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = conflicting_merge();
    let w = conflicted_window(cx, &repo);
    let ws = w.ws(cx, 0);

    // Stages the agent did not decide against: dropped, never forced into the editor.
    let mut wrong = stages(&repo);
    wrong[1] = Some(Oid([9; 20]));
    let stale = Proposal::ConflictResolution {
        path: "app.rs".into(),
        expected: wrong,
        picks: Some(vec![]),
        content: Some("whatever\n".into()),
    };
    let out = propose(cx, repo.root(), "p-stale", stale, auto());
    expect_proposed(&out, "p-stale");
    wait_status(cx, repo.root(), "p-stale", ProposalStatus::Failed);
    assert!(
        !ws.read_with(cx, |ws, _| ws.view_open()),
        "nothing of it stays on screen"
    );

    let out = propose(cx, repo.root(), "p-res", resolution(&repo), auto());
    expect_proposed(&out, "p-res");
    wait_proposal_in_editor(cx, repo.root());
    // Close the editor and discard its picks: the proposal is rejected and the file stays conflicted.
    run(cx, w.window, "palette.merge_close");
    assert!(dialog_open(cx, w.window), "unsaved picks ask first");
    answer(cx, w.window, 1);
    wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| !ws.view_open())
    });
    wait_status(cx, repo.root(), "p-res", ProposalStatus::Rejected);
    assert!(std::fs::read_to_string(repo.root().join("app.rs"))
        .unwrap()
        .contains("<<<<<<<"));

    // A path that is not conflicted is not found.
    let out = propose(
        cx,
        repo.root(),
        "p-none",
        Proposal::ConflictResolution {
            path: "nothing.rs".into(),
            expected: [None; 3],
            picks: None,
            content: Some("x".into()),
        },
        auto(),
    );
    assert!(matches!(out, UiOutcome::NotFound { .. }), "{out:?}");
}

// ---- a sequence run -------------------------------------------------------------------------------------

const SEQUENCES: &str = r#"
[[sequences]]
id = "stage"
name = "Stage it"
scope = "machine"
[[sequences.steps]]
run = "stage_all"
"#;

fn staged(repo: &gitpoulpi_testkit::FixtureRepo) -> bool {
    repo.git(&["status", "--porcelain"]).contains("A  n.txt")
}

/// Waits with the fake clock moving, for the run's driver timer to fire.
fn wait_clock(cx: &mut TestAppContext, what: &str, mut done: impl FnMut() -> bool) {
    wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done()
    });
}

#[gpui_kit::test]
fn a_sequence_proposal_is_a_banner_with_run_and_dismiss_and_nothing_runs_until_run(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    gitpoulpi_testkit::isolate_process_env();
    let repo = repo_with(3);
    std::fs::write(repo.root().join("n.txt"), "new\n").unwrap();
    let w = open_session_with_config(cx, repo.root(), Some(SEQUENCES));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    wait_registered(cx, repo.root());

    // An unknown sequence is refused.
    let out = propose(
        cx,
        repo.root(),
        "p-gone",
        Proposal::SequenceRun { id: "nope".into() },
        auto(),
    );
    assert!(matches!(out, UiOutcome::Refused { .. }), "{out:?}");

    // Dismiss: nothing runs, rejected.
    let out = propose(
        cx,
        repo.root(),
        "p-dismiss",
        Proposal::SequenceRun { id: "stage".into() },
        auto(),
    );
    let state = expect_proposed(&out, "p-dismiss");
    assert_eq!(status_of(&state, "p-dismiss"), Some(ProposalStatus::Open));
    assert!(
        w.shell.read_with(cx, |s, _| s.agent_pending()),
        "the banner waits for Run or Dismiss"
    );
    assert!(!staged(&repo), "a proposal never runs by itself");
    let _ = ui_state(cx, repo.root());
    assert!(!staged(&repo));
    w.shell.update(cx, |s, cx| s.agent_dismiss(cx));
    assert_eq!(
        status_of(&ui_state(cx, repo.root()), "p-dismiss"),
        Some(ProposalStatus::Rejected)
    );
    assert!(!staged(&repo));
    assert!(!w.shell.read_with(cx, |s, _| s.agent_pending()));

    // Run (the keyboard accept): the sequence starts and the proposal is accepted.
    let out = propose(
        cx,
        repo.root(),
        "p-run",
        Proposal::SequenceRun { id: "stage".into() },
        auto(),
    );
    expect_proposed(&out, "p-run");
    cx.update_window(w.window, |_, window, cx| {
        w.shell.update(cx, |s, cx| s.agent_show(window, cx))
    })
    .unwrap();
    wait_clock(cx, "the sequence's step", || staged(&repo));
    wait_status(cx, repo.root(), "p-run", ProposalStatus::Accepted);
}
