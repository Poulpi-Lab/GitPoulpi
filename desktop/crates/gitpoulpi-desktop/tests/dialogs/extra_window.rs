//! Headless tests of the palette commands of `commands::extra_ops` on the real main window: Sparse Checkout,
//! Change Profile, Licenses and Credits, Review security check. Nothing here opens a socket: the profiles
//! and the trust queue are files and process state of a temporary config folder.

use crate::commit_ops_common;

use std::sync::{Mutex, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_desktop::{dialogs, trust_review};
use gitpoulpi_hosting::{TrustProblem, TrustSubject};
use gitpoulpi_i18n::msg::{profile_bar as pb, trust_dialog as td};
use gpui_kit::TestAppContext;

/// The trust queue and the process-wide author are shared by the whole test process.
static LOCK: Mutex<()> = Mutex::new(());

fn guard() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn dialog_lines(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| dialogs::current(cx))
        .map(|d| d.read_with(cx, |d, _| d.spec().lines.clone()))
        .unwrap_or_default()
}

fn dialog_choices(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| dialogs::current(cx))
        .map(|d| {
            d.read_with(cx, |d, _| {
                d.spec().choices.iter().map(|c| c.label.clone()).collect()
            })
        })
        .unwrap_or_default()
}

#[gpui_kit::test]
fn sparse_checkout_opens_the_terminal_uis_dialog(cx: &mut TestAppContext) {
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.sparse_checkout");
    wait_until(cx, "the dialog", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let form = cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .expect("the Sparse checkout dialog is open");
    let (title, intro, hint) = form.read_with(cx, |f, _| {
        (
            f.spec().title.clone(),
            f.spec().intro.clone(),
            f.hint_line(),
        )
    });
    assert_eq!(title, "Sparse checkout");
    assert_eq!(
        intro,
        ["Sparse checkout is off: every file is checked out."]
    );
    assert_eq!(
        hint,
        "Tab next \u{00b7} Enter apply \u{00b7} Ctrl+U clear field"
    );
    // Nothing typed: Apply is refused with the terminal UI's reason.
    press(cx, window, "enter");
    let why = form.read_with(cx, |f, _| f.error().map(str::to_string));
    assert_eq!(why.as_deref(), Some("enter at least one directory"));
}

#[gpui_kit::test]
fn the_licenses_window_scrolls_and_closes_from_the_keyboard(cx: &mut TestAppContext) {
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.about_licenses");
    assert!(dialog_open(cx, window));
    let view = cx
        .update(|cx| gitpoulpi_desktop::info::current(cx))
        .expect("the window is open");
    assert_eq!(
        view.read_with(cx, |v, _| v.mode()),
        gitpoulpi_desktop::info::Mode::Licenses
    );
    let len = gitpoulpi_desktop::info::notice_lines().len();
    assert!(len > 1000, "{len} lines");
    // The shared notices first, the desktop's own after.
    assert!(gitpoulpi_desktop::info::notice_lines()
        .iter()
        .any(|l| l.contains("Adwaita Sans")));
    press(cx, window, "pagedown");
    assert_eq!(view.read_with(cx, |v, _| v.licenses_top()), 22);
    press(cx, window, "end");
    assert_eq!(view.read_with(cx, |v, _| v.licenses_top()), len - 1);
    press(cx, window, "home");
    assert_eq!(view.read_with(cx, |v, _| v.licenses_top()), 0);
    // `t` goes back to the facts, `q` closes.
    press(cx, window, "t");
    assert_eq!(
        view.read_with(cx, |v, _| v.mode()),
        gitpoulpi_desktop::info::Mode::Facts
    );
    press(cx, window, "q");
    assert!(!dialog_open(cx, window));
}

/// The profile list's labels and which one is checked (it hangs above the toolbar's profile field).
fn profile_rows(cx: &mut TestAppContext) -> Vec<(String, bool)> {
    let combo = cx
        .update(|cx| gitpoulpi_desktop::combo_popup::current(cx))
        .expect("the profile list is open");
    combo.read_with(cx, |c, _| {
        c.rows()
            .iter()
            .map(|r| (r.label.clone(), r.current))
            .collect()
    })
}

/// Clicks row `ix` of the open profile list.
fn pick_profile(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, ix: usize) {
    let combo = cx
        .update(|cx| gitpoulpi_desktop::combo_popup::current(cx))
        .expect("the profile list is open");
    let sel: &'static str =
        Box::leak(format!("{}-row-{ix}", combo.read_with(cx, |c, _| c.prefix())).into_boxed_str());
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let row = v.debug_bounds(sel).expect("the row is drawn");
    v.simulate_click(row.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
}

fn two_profiles(prefs: &std::path::Path) {
    std::fs::write(
        prefs.join("config.toml"),
        "[general]\nactive_profile = \"home\"\n\n\
[[profiles]]\nid = \"home\"\nname = \"Home\"\nauthor_name = \"Hana Home\"\nauthor_email = \"hana@home.example\"\n\n\
[[profiles]]\nid = \"work\"\nname = \"Work\"\nauthor_name = \"Wes Work\"\nauthor_email = \"wes@work.example\"\n",
    )
    .unwrap();
}

#[gpui_kit::test]
fn change_profile_stores_the_choice_and_writes_the_identity_only_when_asked(
    cx: &mut TestAppContext,
) {
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    two_profiles(prefs.path());
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    // The terminal UI's list at the profile field, the choice in force checked.
    run(cx, window, "palette.change_profile");
    assert!(!dialog_open(cx, window), "a list, not a dialog");
    assert_eq!(
        profile_rows(cx),
        vec![
            (pb::default_named("Home"), true),
            ("Home".to_string(), false),
            ("Work".to_string(), false)
        ]
    );
    // "Work": stored in the repository's own state, the identity is offered, nothing written yet.
    pick_profile(cx, window, 2);
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap();
    assert_eq!(state.preferences.profile.as_deref(), Some("work"));
    assert!(dialog_open(cx, window), "the identity question follows");
    assert!(dialog_lines(cx)[0].contains("wes@work.example"));
    let author = gitpoulpi_link::live_settings::active_profile_author().unwrap();
    assert_eq!(author.email, "wes@work.example");
    // "GitPoulpi only": the git config is left alone.
    answer(cx, window, 1);
    assert!(!repo
        .git(&["config", "--local", "--get-all", "user.email"])
        .contains("wes@work.example"));
    // Again, and this time write it.
    run(cx, window, "palette.change_profile");
    pick_profile(cx, window, 2);
    answer(cx, window, 0);
    wait_until(cx, "the git config", |_| {
        repo.git(&["config", "--local", "--get-all", "user.email"])
            .contains("wes@work.example")
    });
    assert!(repo
        .git(&["config", "--local", "--get-all", "user.name"])
        .contains("Wes Work"));
    // The default row clears the choice again.
    run(cx, window, "palette.change_profile");
    pick_profile(cx, window, 0);
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap();
    assert_eq!(state.preferences.profile, None);
    assert_eq!(notice(cx, &ws), pb::CLEARED.get());
}

#[gpui_kit::test]
fn change_profile_needs_two_profiles(cx: &mut TestAppContext) {
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.change_profile");
    assert!(!dialog_open(cx, window));
    assert_eq!(notice(cx, &ws), pb::NOT_ENOUGH.get());
}

fn ai_origin(profile: &str) -> TrustProblem {
    TrustProblem::OriginChanged {
        subject: TrustSubject::Ai(profile.into()),
        old: "https://old.example.com".into(),
        new: "https://new.example.com".into(),
    }
}

#[gpui_kit::test]
fn the_security_check_asks_cancel_keeps_it_and_trust_writes_it(cx: &mut TestAppContext) {
    let _lock = guard();
    trust_review::reset();
    let _ = gitpoulpi_hosting::trust::take_pending();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });

    // Nothing waits: the status line says so.
    run(cx, window, "palette.trust_review");
    assert!(!dialog_open(cx, window));
    assert_eq!(notice(cx, &ws), td::NONE_WAITING.get());

    // A refusal was queued: the question names it, and no answer is highlighted before a key.
    gitpoulpi_hosting::trust::report(&ai_origin("p1"));
    run(cx, window, "palette.trust_review");
    assert!(dialog_open(cx, window));
    assert!(dialog_lines(cx)[0].contains("https://new.example.com"));
    assert_eq!(
        dialog_choices(cx),
        vec![td::ANSWER_TRUST_ORIGIN.get(), td::ANSWER_CANCEL.get()]
    );
    // Cancel: nothing changes and the check is remembered.
    answer(cx, window, 1);
    assert_eq!(trust_review::snoozed_count(), 1);
    // Escape does the same.
    run(cx, window, "palette.trust_review");
    assert!(dialog_open(cx, window));
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    assert_eq!(trust_review::snoozed_count(), 1);
    // Trust: written to the gate of the config folder, and said.
    run(cx, window, "palette.trust_review");
    answer(cx, window, 0);
    assert_eq!(notice(cx, &ws), td::trusted_origin("p1"));
    assert_eq!(trust_review::snoozed_count(), 0);
    let gate =
        gitpoulpi_hosting::TrustGate::load(&gitpoulpi_config::ConfigPaths::for_dir(prefs.path()));
    assert_eq!(
        gate.ai_record_of("p1").map(|r| r.origin),
        Some("https://new.example.com".to_string())
    );
}

#[gpui_kit::test]
fn several_checks_are_asked_one_after_the_other(cx: &mut TestAppContext) {
    let _lock = guard();
    trust_review::reset();
    let _ = gitpoulpi_hosting::trust::take_pending();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    gitpoulpi_hosting::trust::report(&ai_origin("a"));
    gitpoulpi_hosting::trust::report(&ai_origin("b"));
    run(cx, window, "palette.trust_review");
    assert!(dialog_lines(cx).iter().any(|l| *l == td::more_waiting(1)));
    answer(cx, window, 1);
    // The second one follows at once, without the "more" note.
    assert!(dialog_open(cx, window));
    assert!(!dialog_lines(cx).iter().any(|l| l.contains("More checks")));
    answer(cx, window, 1);
    assert!(!dialog_open(cx, window));
    assert_eq!(trust_review::snoozed_count(), 2);
    trust_review::reset();
}
