//! The Activity Log's text is selectable on both tabs, with a real mouse and real keys (the terminal UI's
//! `pty_text_select_activity`): a drag over the words of an entry or a log line paints exactly them in the
//! text selection colour, `Ctrl+C` copies them and the status line says so, the focus stays, `Esc` drops
//! the selection first (the window stays), a drag that starts on a header selects instead of opening it,
//! and a plain click keeps its action (a header opens its details) and selects nothing.

use crate::activity_common::*;
use crate::refs_ops_common::{open, repo, run, wait_until};
use crate::select_common::*;

use gitpoulpi_desktop::panels::activity::log_model::LogTab;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gitpoulpi_log::Level;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_drag_over_the_activity_log_selects_its_words_and_ctrl_c_copies_them(cx: &mut TestAppContext) {
    let repo = repo();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let logger = gitpoulpi_log::init(gitpoulpi_log::Options {
        dir: Some(dir.path().to_path_buf()),
        level: Level::Trace,
        retention_days: 3,
        max_file_bytes: 1 << 20,
        process: "desktop",
    });
    std::mem::forget(dir);
    logger.set_level(Level::Trace);
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 0)
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    cx.run_until_parked();
    let (failure, title) = view
        .read_with(cx, |v, _| {
            v.git
                .iter()
                .find(|e| e.level == Level::Error)
                .map(|e| (e.id, e.title.clone()))
        })
        .expect("the failure is listed");
    let before = focused(cx, window);
    mark_clipboard(cx);

    // A drag over the operation's name in its header lights exactly it, and does not open the entry.
    let header = run_with(cx, window, "activity-text-", &title);
    let start = run_text(&header).find(&title).unwrap();
    drag_over(cx, window, &header, start..start + title.len());
    assert_eq!(lit(cx, window), vec![(header.clone(), title.clone())]);
    assert_eq!(
        gitpoulpi_desktop::util::select_text::painted(&header)
            .unwrap()
            .color,
        selection_colour(cx)
    );
    assert!(
        view.read_with(cx, |v, _| v.expanded.is_empty()),
        "a drag is not a click"
    );
    assert_eq!(focused(cx, window), before, "the drag keeps the focus");
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(title.as_str()));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::input::WHAT_SELECTION.get(), title.clone())
    );

    // Esc drops the selection first; the window stays.
    key(cx, window, "escape");
    assert!(lit(cx, window).is_empty());
    assert!(cx
        .update(|cx| gitpoulpi_desktop::panels::activity::activity_log::current(cx))
        .is_some());

    // A plain click on the header still opens its details, and selects nothing.
    let at = point_in(cx, window, &header, start + 1);
    click(cx, window, at);
    assert_eq!(view.read_with(cx, |v, _| v.expanded.clone()), vec![failure]);
    assert!(lit(cx, window).is_empty(), "a click selected text");

    // A detail line: its first word.
    let detail = view.read_with(cx, |v, _| {
        let e = v.git.iter().find(|e| e.id == failure).unwrap();
        gitpoulpi_desktop::panels::activity::log_model::entry_details(e)
            .into_iter()
            .map(|(t, _)| t)
            .find(|t| t.trim().contains(' '))
            .expect("a detail line with words")
    });
    let detail_id = run_with(cx, window, "activity-text-", detail.trim());
    let text = run_text(&detail_id);
    let lead = text.len() - text.trim_start().len();
    let word: String = text.trim_start().split(' ').next().unwrap().to_string();
    drag_over(cx, window, &detail_id, lead..lead + word.len());
    assert_eq!(lit(cx, window), vec![(detail_id.clone(), word.clone())]);
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(word.as_str()));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::input::WHAT_SELECTION.get(), word.clone())
    );
    key(cx, window, "escape");

    // The Application tab: a log line.
    logger.emit(Level::Info, "test", "select these words please");
    logger.flush();
    key(cx, window, "p");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
    let mut line = String::new();
    wait_until(cx, "the log line", |cx| {
        gitpoulpi_desktop::util::select_text::forget_painted();
        frames(cx, window);
        match gitpoulpi_desktop::util::select_text::find_painted(
            "activity-text-",
            "select these words",
        ) {
            Some(id) => {
                line = id;
                true
            }
            None => false,
        }
    });
    let text = run_text(&line);
    let start = text.find("these words").unwrap();
    // Another line is the picked one, so a drag that acted as a click would show.
    let ours = view
        .read_with(cx, |v, _| {
            v.app
                .iter()
                .position(|r| r.message.contains("select these words"))
        })
        .expect("the line is listed");
    let other = view.read_with(cx, |v, _| (0..v.app.len()).find(|&i| i != ours));
    if let Some(other) = other {
        view.update(cx, |v, cx| v.select(other, cx));
    }
    let selected_before = view.read_with(cx, |v, _| v.selected);
    assert_ne!(selected_before, ours, "another line is picked");
    drag_over(cx, window, &line, start..start + "these words".len());
    assert_eq!(lit(cx, window), vec![(line.clone(), "these words".into())]);
    assert_eq!(
        view.read_with(cx, |v, _| v.selected),
        selected_before,
        "a drag does not pick the line"
    );
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some("these words"));
    assert_eq!(focused(cx, window), before);
    key(cx, window, "escape");
    assert!(lit(cx, window).is_empty());
    assert_eq!(
        view.read_with(cx, |v, _| v.tab),
        LogTab::App,
        "the window stays"
    );
}
