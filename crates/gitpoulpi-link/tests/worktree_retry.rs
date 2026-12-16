//! A worktree removal refused because its folder is in use leaves a Retry offer
//! for the window that sent it, and the offered action removes it once the
//! folder is free.

use std::time::{Duration, Instant};

use gitpoulpi_core::domain::WorktreeRemoveOptions;
use gitpoulpi_link::{worktree_retry, Action, DaemonLink, LinkEvent};
use gitpoulpi_testkit::contract::Held;

fn wait_for<T>(link: &DaemonLink, what: &str, mut pick: impl FnMut(LinkEvent) -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(60), "no {what}");
        if let Some(found) = link.drain().into_iter().find_map(&mut pick) {
            return found;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_worktree_folder_in_use_is_offered_again_and_then_removed() {
    let (builder, wt) = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .worktree("busy", "busy-b")
        .unwrap();
    let repo = builder.build();
    let config = tempfile::tempdir().unwrap();
    let link = gitpoulpi_link::start_at(
        "wt-retry".into(),
        repo.repo_ref(),
        Some(config.path().join("sessions").join("wt-retry.port")),
        gitpoulpi_link::test_host::host(),
    );
    wait_for(&link, "first refresh", |e| {
        matches!(e, LinkEvent::Refreshed(_)).then_some(())
    });
    std::fs::write(wt.join("a.txt"), "edited\n").unwrap();
    let removal = Action::WorktreeRemove {
        path: wt.clone(),
        opts: Box::new(WorktreeRemoveOptions {
            stash: Some("save".into()),
            ..Default::default()
        }),
        delete_branch: Some("busy-b".into()),
        force_branch: false,
    };

    let held = Held::dir(&wt);
    link.submit_action(removal.clone());
    let error = wait_for(&link, "the refusal", |e| match e {
        LinkEvent::ActionError(text) => Some(text),
        _ => None,
    });
    drop(held);
    assert!(error.contains("a program is using"), "{error}");
    let offer = worktree_retry::take(&repo.repo_ref().root).expect("a Retry is offered");
    assert_eq!(
        offer.action, removal,
        "the same removal, stash and branch included"
    );
    assert_eq!(offer.prompt, error);
    assert!(wt.join("a.txt").exists(), "nothing was removed");

    link.submit_action(offer.action);
    let done = wait_for(&link, "the removal", |e| match e {
        LinkEvent::ActionMessage(text) => Some(text),
        LinkEvent::ActionError(text) => panic!("{text}"),
        _ => None,
    });
    assert!(done.contains("stashed"), "{done}");
    assert!(!wt.exists());
    assert_eq!(worktree_retry::take(&repo.repo_ref().root), None);
}
