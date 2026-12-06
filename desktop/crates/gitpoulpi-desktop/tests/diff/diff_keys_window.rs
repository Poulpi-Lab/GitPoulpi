//! The diff's keys pressed one by one, as the terminal UI's (`diff` context): each key and what it leaves
//! behind, on the working-tree diff of a text file opened from its Status row. The toggles of the bar
//! (`m`, `w`, `s`, `Shift+H`, `Shift+M`) and the cursor keys are in `diff_toggles_window.rs` and
//! `diff_text_window.rs`.

use crate::commit_ops_common::*;
use crate::diff_toggles_window::{all_text, frames, open_diff, repo};
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_i18n::msg;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn staged(root: &std::path::Path) -> String {
    let out = std::process::Command::new("git")
        .args(["diff", "--cached", "--name-only"])
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

type Check = Box<dyn Fn(&mut TestAppContext) -> Result<(), String>>;

fn said(ws: &Entity<gitpoulpi_desktop::app::Workspace>, want: String) -> Check {
    let ws = ws.clone();
    Box::new(move |cx| {
        let got = notice(cx, &ws);
        (got == want)
            .then_some(())
            .ok_or(format!("said {got:?}, want {want:?}"))
    })
}

fn said_start(ws: &Entity<gitpoulpi_desktop::app::Workspace>, want: &'static str) -> Check {
    let ws = ws.clone();
    Box::new(move |cx| {
        let got = notice(cx, &ws);
        got.starts_with(want)
            .then_some(())
            .ok_or(format!("said {got:?}, want {want:?}..."))
    })
}

fn key(cx: &mut TestAppContext, window: AnyWindowHandle, k: &'static str) {
    press(cx, window, k);
    frames(cx, window, 1);
}

/// Down to the first changed row of the diff (`line 20` removed).
fn to_the_change(cx: &mut TestAppContext, window: AnyWindowHandle, pane: &Entity<DiffPane>) {
    for _ in 0..40 {
        let row = pane.read_with(cx, |p, _| p.cursor_row());
        let text: String = pane.read_with(cx, |p, cx| {
            p.row_pieces(row, 0, cx)
                .iter()
                .map(|(t, ..)| t.as_str())
                .collect()
        });
        if text.contains("line 20") && !text.contains("line 2 ") {
            return;
        }
        key(cx, window, "j");
    }
    panic!("no changed row: {}", all_text(cx, pane));
}

#[gpui_kit::test]
fn every_diff_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    let repo = repo();
    let root = repo.root().to_path_buf();
    let (window, ws, pane) = open_diff(cx, &repo, "notes.txt");
    let p = pane.clone();
    let w = ws.clone();
    let raw = move |on: bool| -> Check {
        let p = p.clone();
        Box::new(move |cx| {
            (p.read_with(cx, |p, _| p.lfs_raw()) == on)
                .then_some(())
                .ok_or(format!("lfs_raw is not {on}"))
        })
    };
    let wd = ws.clone();
    let dialog = move |cx: &mut TestAppContext| -> Result<(), String> {
        dialog_open(cx, window)
            .then_some(())
            .ok_or(format!("no confirm dialog; said {:?}", notice(cx, &wd)))
    };
    let r = root.clone();
    let checks: Vec<(&'static str, Vec<Check>)> = vec![
        // A file that is no LFS pointer still flips the switch, in the terminal UI's words with the key.
        (
            "r",
            vec![
                raw(true),
                said(
                    &ws,
                    msg::input::showing_raw_pointer_hint(" (r: back to the LFS card)"),
                ),
            ],
        ),
        (
            "r",
            vec![
                raw(false),
                said(&ws, msg::input::showing_lfs_card_hint(" (r: raw pointer)")),
            ],
        ),
        // `r` starts the cursor over, as the terminal UI's: back down to the change.
        ("down-to-the-change", vec![]),
        // Copy the cursor's line.
        ("y", vec![said_start(&ws, "copied the line (line 20)")]),
        // The discards ask first.
        ("x", vec![Box::new(dialog.clone())]),
        ("escape", vec![]),
        ("shift-x", vec![Box::new(dialog)]),
        ("escape", vec![]),
        // The encoding list.
        ("shift-c", {
            let w = w.clone();
            vec![Box::new(move |cx| {
                w.read_with(cx, |ws, _| ws.encoding_menu().is_some())
                    .then_some(())
                    .ok_or("no encoding list".into())
            })]
        }),
        ("escape", vec![]),
        // No conflicted file: the terminal UI's line.
        ("shift-e", vec![said(&ws, "no conflicted files".into())]),
        // The editor on the file, and Esc back to the diff.
        ("e", {
            let w = w.clone();
            vec![Box::new(move |cx| {
                w.read_with(cx, |ws, _| ws.editor_view().is_some())
                    .then_some(())
                    .ok_or("no editor".into())
            })]
        }),
        ("escape", vec![]),
        // Stage the cursor's line, then the hunk.
        ("enter", vec![said_start(&ws, "staging 1 line of hunk 0")]),
        ("space", {
            let r = r.clone();
            vec![Box::new(move |cx| {
                cx.run_until_parked();
                staged(&r)
                    .contains("notes.txt")
                    .then_some(())
                    .ok_or("notes.txt not staged".into())
            })]
        }),
        // Close the diff.
        ("q", {
            let w = w.clone();
            vec![Box::new(move |cx| {
                (!w.read_with(cx, |ws, _| ws.diff_is_open()))
                    .then_some(())
                    .ok_or("the diff is still open".into())
            })]
        }),
    ];
    for (i, (k, checks)) in checks.iter().enumerate() {
        if *k == "down-to-the-change" {
            to_the_change(cx, window, &pane);
        } else {
            key(cx, window, k);
        }
        for check in checks {
            if let Err(why) = check(cx) {
                panic!("step {i} `{k}`: {why}");
            }
        }
    }
}
