//! Ctrl+V and Shift+Insert into the fields of a form: a secret takes one trimmed line and never echoes it, a
//! plain field one line, an area its lines (the same rules as the terminal UI's fields).

use crate::commit_ops_common::press;
use crate::tabs_common::*;

use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::form_dialog::{self, Field, FormSpec};
use gpui_kit::{AppContext as _, ClipboardItem, TestAppContext};

fn home(cx: &mut TestAppContext) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let _ = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

fn clip(cx: &mut TestAppContext, text: &str) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text.to_string())));
}

#[gpui_kit::test]
fn a_secret_field_takes_a_trimmed_one_line_token_and_never_echoes_it(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let spec = FormSpec {
        title: "Connect".into(),
        intro: vec![],
        fields: vec![
            Field::text("Host", "host", ""),
            Field::secret("Token", "token"),
            Field::area("Notes", "notes", ""),
        ],
        submit: "Connect".into(),
        cancel: "Cancel".into(),
    };
    let form = cx
        .update_window(w.window, |_, win, cx| {
            form_dialog::open(win, cx, spec, |_| Ok(()), |_, _, _| {})
        })
        .unwrap();
    cx.run_until_parked();
    let text = |cx: &mut TestAppContext, i: usize| {
        form.read_with(cx, |f, cx| f.values(cx).texts[i].clone())
    };
    let focus = |cx: &mut TestAppContext, i: usize| {
        cx.update_window(w.window, |_, win, cx| {
            form.update(cx, |f, cx| f.focus_field(i, win, cx))
        })
        .unwrap();
        cx.run_until_parked();
    };
    // A token copied with its line break: one trimmed line, whichever chord.
    focus(cx, 1);
    clip(cx, "  tok_SECRET-123\r\n");
    press(cx, w.window, "ctrl-v");
    assert_eq!(text(cx, 1), "tok_SECRET-123");
    press(cx, w.window, "ctrl-a");
    press(cx, w.window, "shift-insert");
    assert_eq!(text(cx, 1), "tok_SECRET-123");
    // The secret is nowhere on the status line.
    let said = cx.update(|cx| {
        gitpoulpi_desktop::commands::status::notice(cx)
            .map(|n| n.text)
            .unwrap_or_default()
    });
    assert!(!said.contains("SECRET"), "{said:?}");
    // The plain field of the same form drops the line break; the several-line one keeps it.
    focus(cx, 0);
    clip(cx, "ab\r\ncd\u{7}e");
    press(cx, w.window, "ctrl-v");
    assert_eq!(text(cx, 0), "abcde");
    focus(cx, 2);
    clip(cx, "l1\r\nl2\u{7}");
    press(cx, w.window, "ctrl-v");
    assert_eq!(text(cx, 2), "l1\nl2");
}

/// A form's dropdown with a typed filter keys as the terminal UI's `Combo`: Down opens it on the choice in
/// the box; typing puts the highlight back on the first match and Enter picks it; Enter with nothing
/// matching never submits the form (a dropdown that takes typed text keeps the text and closes, another
/// stays open).
#[gpui_kit::test]
fn a_form_dropdown_highlights_the_first_match_and_enter_with_no_match_does_not_submit(
    cx: &mut TestAppContext,
) {
    use form_dialog::ComboOption;
    let (w, _o) = home(cx);
    let branches = ["main", "topic", "feature/x", "feature/y"]
        .map(|b| ComboOption::new(b, b))
        .to_vec();
    let remotes = ["origin", "upstream"]
        .map(|r| ComboOption::new(r, r))
        .to_vec();
    let spec = FormSpec {
        title: "Branch".into(),
        intro: vec![],
        fields: vec![
            Field::combo("Branch", "branch", branches, "topic", false),
            Field::combo("Remote", "remote", remotes, "origin", true),
        ],
        submit: "Go".into(),
        cancel: "Cancel".into(),
    };
    let submitted = std::rc::Rc::new(std::cell::RefCell::new(None::<Vec<String>>));
    let got = submitted.clone();
    let form = cx
        .update_window(w.window, |_, win, cx| {
            form_dialog::open(
                win,
                cx,
                spec,
                |_| Ok(()),
                move |v, _, _| *got.borrow_mut() = Some(v.texts),
            )
        })
        .unwrap();
    cx.run_until_parked();
    let focus = |cx: &mut TestAppContext, i: usize| {
        cx.update_window(w.window, |_, win, cx| {
            form.update(cx, |f, cx| f.focus_field(i, win, cx))
        })
        .unwrap();
        cx.run_until_parked();
    };
    let hi =
        |cx: &mut TestAppContext, i: usize| form.read_with(cx, |f, cx| f.combo_highlight(i, cx));
    let text = |cx: &mut TestAppContext, i: usize| {
        form.read_with(cx, |f, cx| f.values(cx).texts[i].clone())
    };

    focus(cx, 0);
    assert_eq!(hi(cx, 0), None, "closed on a chosen value");
    press(cx, w.window, "down");
    assert_eq!(hi(cx, 0).as_deref(), Some("topic"), "opens on the choice");
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "fea");
    assert_eq!(hi(cx, 0).as_deref(), Some("feature/x"), "the first match");
    press(cx, w.window, "down");
    assert_eq!(hi(cx, 0).as_deref(), Some("feature/y"));
    cx.simulate_input(w.window, "t");
    assert_eq!(hi(cx, 0).as_deref(), Some("feature/x"), "typing resets it");
    press(cx, w.window, "enter");
    assert_eq!(text(cx, 0), "feature/x");
    assert_eq!(hi(cx, 0), None, "picked and closed");
    assert!(submitted.borrow().is_none(), "a pick does not submit");

    // Nothing matches in a plain dropdown: Enter does nothing, twice.
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "zzz");
    press(cx, w.window, "enter");
    press(cx, w.window, "enter");
    assert!(
        submitted.borrow().is_none(),
        "no submit with nothing matching"
    );
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "main");
    press(cx, w.window, "enter");
    assert_eq!(text(cx, 0), "main");

    // A dropdown that takes typed text: Enter keeps the text and closes; the next Enter submits.
    focus(cx, 1);
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "mine");
    press(cx, w.window, "enter");
    assert!(
        submitted.borrow().is_none(),
        "the first Enter only closes the list"
    );
    press(cx, w.window, "enter");
    assert_eq!(
        submitted.borrow().clone(),
        Some(vec!["main".to_string(), "mine".to_string()])
    );
}
