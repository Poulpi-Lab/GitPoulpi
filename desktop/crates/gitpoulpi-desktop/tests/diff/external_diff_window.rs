//! Headless test of the file menu's External diff: the program that would start is recorded, not run.

use crate::refs_ops_common;

use std::sync::Mutex;

use gitpoulpi_desktop::commands::file_ops;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

#[gpui_kit::test]
fn external_diff_starts_git_difftool_on_the_selected_file(cx: &mut TestAppContext) {
    file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    dirty(&repo);
    wait_until(cx, "the change", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 1
        })
    });
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(0, cx)));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "a.txt",
                gitpoulpi_desktop::ref_target::FileSide::Unstaged,
                cx,
            )
        })
    });
    run(cx, window, "palette.file_menu_external_diff");
    wait_until(cx, "difftool started", |_| {
        SPAWNED.lock().unwrap().iter().any(|argv| {
            argv.first().map(String::as_str) == Some("git")
                && argv.iter().any(|a| a == "difftool")
                && argv.last().map(String::as_str) == Some("a.txt")
                && !argv.iter().any(|a| a == "--cached")
        })
    });
}
