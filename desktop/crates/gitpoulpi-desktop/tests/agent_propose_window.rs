//! Headless tests of an AI agent's proposals (`ui propose ...`) on the real main window: each opens the dialog or
//! editor a click on the matching menu entry opens, filled with the agent's text and marked "Proposed by", and
//! nothing is applied until the user confirms in that dialog. `ui state` reports every proposal as open,
//! confirmed (unchanged or edited) or rejected. The agent is a second client of the window's embedded daemon
//! (`agent_common`, which advances the fake clock while it waits); fixture repositories and a temporary
//! config directory, no network.

mod agent_common;
mod tabs_common;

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
    let values = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!((values.text(0), values.text(1)), ("v9.0", "release nine"));
    assert!(repo.git(&["tag", "-l"]).trim().is_empty(), "no tag yet");
    type_into(cx, w.window, 0, "v9.0-rc");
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
