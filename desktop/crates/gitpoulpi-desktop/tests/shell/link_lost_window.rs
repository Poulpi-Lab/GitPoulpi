//! The daemon link stopping under the window, as the terminal UI has it: the status line says the link
//! was lost and why, the Log says so in place of its rows with the key that retries, and that key (`r`,
//! Refresh) starts a fresh link (and daemon), after which the Log is back.

use crate::commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_lost_link_is_said_and_r_reconnects(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    let backend = ws.read_with(cx, |ws, _| ws.backend().clone());
    // The session's daemon goes away (as `gitpoulpi daemon stop` would do it).
    drop(backend.call_typed::<serde_json::Value>(
        gitpoulpi_core::domain::OperationKind::Shutdown,
        serde_json::json!({}),
    ));
    wait_until(cx, "the link to say it stopped", |cx| {
        ws.read_with(cx, |ws, _| ws.link_failure().is_some())
    });
    assert!(
        crate::gesture_common::drawn(cx, window, "log-link-lost"),
        "the Log says the link stopped in place of its rows"
    );
    let reason = ws
        .read_with(cx, |ws, _| ws.link_failure().map(str::to_string))
        .unwrap();
    let line = cx.update(|cx| gitpoulpi_desktop::commands::status::current(cx));
    assert_eq!(
        line.as_deref(),
        Some(gitpoulpi_i18n::msg::window::link_lost(&reason).as_str()),
        "the status line says the link was lost, as the terminal UI's footer"
    );
    press(cx, window, "r");
    let line = cx.update(|cx| gitpoulpi_desktop::commands::status::current(cx));
    assert!(
        line.as_deref() == Some(gitpoulpi_i18n::msg::window::RECONNECTING.get())
            || ws.read_with(cx, |ws, _| ws.link_failure().is_some()),
        "r retries: {line:?}"
    );
    // The old daemon may still be on its way out when the first retry reaches it: the retry then fails
    // as it does in the terminal UI, and `r` again gets through once a fresh daemon runs.
    wait_until(cx, "the Log back from a fresh link", |cx| {
        if ws.read_with(cx, |ws, _| ws.link_failure().is_some()) {
            std::thread::sleep(std::time::Duration::from_millis(200));
            press(cx, window, "r");
            return false;
        }
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
            && !crate::gesture_common::drawn(cx, window, "log-link-lost")
    });
}
