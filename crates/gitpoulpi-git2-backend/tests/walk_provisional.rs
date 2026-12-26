//! The provisional Log page (`LogOptions::provisional`) must cost a streaming walk, not the whole
//! history: it runs none of the full walks the kept order is built from (`reads/walk_cache.rs`) and
//! keeps nothing, so the exact page asked beside it still walks once and a page asked after it comes
//! from that walk alone. A binary of its own: the walk counter is process-wide.

use gitpoulpi_core::domain::{LogOptions, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{log_full_walks, Git2Backend};
use gitpoulpi_testkit::{isolate_process_env, BigHistory};

fn opts(skip: u32, limit: u32, provisional: bool) -> LogOptions {
    LogOptions {
        all_refs: true,
        skip,
        limit: Some(limit),
        provisional,
        ..LogOptions::default()
    }
}

#[test]
fn a_provisional_page_walks_no_full_history_and_keeps_none() {
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    BigHistory {
        files: 30,
        commits: 3000,
        open_every: 500,
    }
    .build_in(dir.path())
    .unwrap();
    let repo = RepoRef::from_root(dir.path());
    let backend = Git2Backend::new();

    let walks = log_full_walks();
    let quick = backend.log(&repo, &opts(0, 500, true)).unwrap();
    assert_eq!(quick.nodes.len(), 500);
    assert_eq!(log_full_walks(), walks, "a provisional page walked it all");

    // Nothing was kept as the exact order: the exact page walks (once) and a later page does not.
    let exact = backend.log(&repo, &opts(0, 500, false)).unwrap();
    assert_eq!(log_full_walks(), walks + 1);
    let later = backend.log(&repo, &opts(500, 500, false)).unwrap();
    assert_eq!(log_full_walks(), walks + 1);
    assert_eq!(exact.nodes.len(), 500);
    assert_eq!(later.nodes.len(), 500);

    // A later page asked as provisional is the exact one: the same commits as without the flag.
    let later_quick = backend.log(&repo, &opts(500, 500, true)).unwrap();
    let ids =
        |g: &gitpoulpi_core::domain::CommitGraph| g.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(ids(&later_quick), ids(&later));
}
