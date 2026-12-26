use super::*;
use crate::dispatch::dispatch_cached;
use gitpoulpi_core::domain::{LogOptions, OperationKind};
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_ipc::Request;
use gitpoulpi_testkit::FixtureRepoBuilder;

fn summaries(log: &Value) -> Vec<String> {
    log["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["summary"].as_str().unwrap().to_string())
        .collect()
}

/// A provisional first page (`LogOptions::provisional`) is a quick look: it never enters the read cache
/// (no entry, no hit, no miss), so the exact read asked beside it computes its own answer and a repeat of
/// the quick one walks again.
#[test]
fn a_provisional_log_page_is_never_cached() {
    let fixture = FixtureRepoBuilder::new()
        .unwrap()
        .commit("first")
        .unwrap()
        .commit("second")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    std::thread::sleep(Duration::from_millis(60));
    let log = |provisional: bool| {
        let opts = LogOptions {
            all_refs: true,
            limit: Some(10),
            provisional,
            ..Default::default()
        };
        let request = Request {
            id: 1,
            session: "cache-test".into(),
            repo: Some(repo.id.clone()),
            command: OperationKind::Log,
            args: serde_json::json!({ "opts": opts }),
        };
        dispatch_cached(&cache, &backend, &request)
            .response
            .result
            .expect("log succeeded")
    };

    let quick = log(true);
    assert_eq!(summaries(&quick), ["second", "first"]);
    assert_eq!((cache.hits(), cache.misses()), (0, 0), "nothing cached");
    assert_eq!(summaries(&log(true)), ["second", "first"]);
    assert_eq!((cache.hits(), cache.misses()), (0, 0), "walked again");

    // The exact read computes its own answer and is cached as usual.
    let exact = log(false);
    assert_eq!((cache.hits(), cache.misses()), (0, 1));
    assert_eq!(log(false), exact);
    assert_eq!((cache.hits(), cache.misses()), (1, 1));
}
