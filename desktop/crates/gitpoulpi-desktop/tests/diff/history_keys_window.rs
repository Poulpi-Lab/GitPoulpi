//! The File History's keys pressed one by one, as the terminal UI's (`history` context): each key and what
//! it leaves behind, on a file changed by three commits.

use crate::commit_ops_common::*;
use gitpoulpi_core::domain::short;
use gitpoulpi_desktop::panels::file_views::history::HistoryPanel;
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::history_model::{Pane, ViewMode};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\n", "add f")
        .unwrap()
        .commit_file("f.txt", "one\ntwo\n", "grow f")
        .unwrap()
        .commit_file("f.txt", "one\ntwo\nthree\n", "grow f again")
        .unwrap()
        .build()
}

type Check = Box<dyn Fn(&mut TestAppContext) -> Result<(), String>>;

fn ok() -> Check {
    Box::new(|_| Ok(()))
}

#[gpui_kit::test]
fn every_history_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid_of_head(&repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("f.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 3)
        })
    });
    let history: Entity<HistoryPanel> = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    let middle = oid(&repo, "HEAD~1");
    let oldest = oid(&repo, "HEAD~2");
    let said = |want: String| -> Check {
        let ws = ws.clone();
        Box::new(move |cx| {
            let got = notice(cx, &ws);
            (got == want)
                .then_some(())
                .ok_or(format!("said {got:?}, want {want:?}"))
        })
    };
    let mode = |want: ViewMode| -> Check {
        let h = history.clone();
        Box::new(move |cx| {
            let got = h.read_with(cx, |h, _| h.mode());
            (got == want)
                .then_some(())
                .ok_or(format!("mode {got:?}, want {want:?}"))
        })
    };
    let pane = |want: Pane| -> Check {
        let h = history.clone();
        Box::new(move |cx| {
            let got = h.read_with(cx, |h, _| h.model().pane);
            (got == want)
                .then_some(())
                .ok_or(format!("pane {got:?}, want {want:?}"))
        })
    };
    // The list's title takes the border's colour, as the terminal UI's border title: dim while the keyboard
    // is on the diff.
    let dimmed = |want: bool| -> Check {
        let h = history.clone();
        Box::new(move |cx| {
            cx.update_window(window, |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })
            .ok();
            cx.run_until_parked();
            let got = h.read_with(cx, |h, _| h.title_dimmed());
            (got == want)
                .then_some(())
                .ok_or(format!("title dimmed {got}, want {want}"))
        })
    };
    let width = |pct: u64| said(msg::history_view::split_width(pct));
    let steps: Vec<(&'static str, Check)> = vec![
        ("down", ok()),
        // The whole SHA, as the terminal UI's line shows it.
        (
            "y",
            said(msg::input::copied(
                msg::history_view::WHAT_SHA.get(),
                middle.to_hex(),
            )),
        ),
        (
            "shift-y",
            said(msg::input::copied(
                msg::history_view::WHAT_SUMMARY.get(),
                "grow f",
            )),
        ),
        ("shift-up", {
            let h = history.clone();
            Box::new(move |cx| {
                let range = h.read_with(cx, |h, _| h.model().range());
                (range == (0, 1))
                    .then_some(())
                    .ok_or(format!("range {range:?}"))
            })
        }),
        ("down down", ok()),
        ("o", mode(ViewMode::File)),
        ("b", mode(ViewMode::Blame)),
        ("d", mode(ViewMode::Diff)),
        (
            "c",
            said(msg::history_view::comparing_worktree(short(oldest))),
        ),
        ("c", said(msg::history_view::compare_off(short(oldest)))),
        ("shift-r", {
            Box::new(move |cx| {
                dialog_open(cx, window)
                    .then_some(())
                    .ok_or("no confirm dialog".into())
            })
        }),
        // Cancelled, the terminal UI says so.
        ("escape", said(msg::input::CANCELED.get().into())),
        ("tab", pane(Pane::Diff)),
        ("", dimmed(true)),
        ("tab", pane(Pane::List)),
        ("", dimmed(false)),
        ("alt-right", width(45)),
        ("alt-left", width(40)),
        ("alt-left", width(35)),
        ("alt-0", width(40)),
        ("enter", {
            let ws = ws.clone();
            Box::new(move |cx| {
                let closed = ws.read_with(cx, |ws, _| ws.history_view().is_none());
                let on = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
                (closed && on == Some(oldest))
                    .then_some(())
                    .ok_or(format!("history closed {closed}, Log on {on:?}"))
            })
        }),
    ];
    for (i, (k, check)) in steps.iter().enumerate() {
        if !k.is_empty() {
            press(cx, window, k);
        }
        cx.run_until_parked();
        if let Err(why) = check(cx) {
            panic!("step {i} `{k}`: {why}");
        }
    }
}

/// The File View keys the terminal UI's History list falls through to (after its own, before the
/// window's): `Shift+G` the last row, `Ctrl+C` copies the diff's line, `e` edits the file, `q` closes
/// the History and the diff under it instead of quitting.
#[gpui_kit::test]
fn the_file_view_keys_reach_the_history_list(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid_of_head(&repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("f.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 3)
        })
    });
    let history: Entity<HistoryPanel> = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    let w = ws.clone();
    let editor = move |want: bool| -> Check {
        let ws = w.clone();
        Box::new(move |cx| {
            let got = ws.read_with(cx, |ws, _| ws.editor_view().is_some());
            (got == want)
                .then_some(())
                .ok_or(format!("editor open {got}, want {want}"))
        })
    };
    let steps: Vec<(&'static str, Check)> = vec![
        ("shift-g", {
            let h = history.clone();
            Box::new(move |cx| {
                let at = h.read_with(cx, |h, _| h.model().cursor);
                (at == 2).then_some(()).ok_or(format!("cursor on {at}"))
            })
        }),
        ("ctrl-c", {
            let ws = ws.clone();
            Box::new(move |cx| {
                let got = notice(cx, &ws);
                (got == msg::diff_view::NO_TEXT_ROW.get())
                    .then_some(())
                    .ok_or(format!("said {got:?}"))
            })
        }),
        ("e", editor(true)),
        ("escape", editor(false)),
        ("q", {
            let ws = ws.clone();
            Box::new(move |cx| {
                let (open, diff) = ws.read_with(cx, |ws, _| (ws.view_open(), ws.diff_is_open()));
                (!open && !diff)
                    .then_some(())
                    .ok_or(format!("view open {open}, diff open {diff}"))
            })
        }),
    ];
    for (i, (k, check)) in steps.iter().enumerate() {
        press(cx, window, k);
        cx.run_until_parked();
        if let Err(why) = check(cx) {
            panic!("step {i} `{k}`: {why}");
        }
    }
}
