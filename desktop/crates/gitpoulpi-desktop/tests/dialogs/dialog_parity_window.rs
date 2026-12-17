//! The input dialogs of the desktop against their terminal UI counterparts: the footer keys, the line that
//! says what the dialog will do, the notes, the placeholders, the fields and the validation messages. The
//! forms are driven by typing into the focused field and by key chords.

use crate::{gesture_common, tabs_common};

use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::{AppContext as _, TestAppContext};
use tabs_common::*;

fn form_now(cx: &mut TestAppContext) -> gpui_kit::Entity<form_dialog::FormView> {
    cx.update(|cx| form_dialog::current(cx))
        .expect("a form is open")
}

fn home(cx: &mut TestAppContext) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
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

#[gpui_kit::test]
fn the_init_form_has_the_terminal_uis_footer_plan_line_and_branch_note(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "palette.create_repository");
    let f = form_now(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.hint_line()),
        "Tab next \u{00b7} Enter create \u{00b7} Ctrl+B browse \u{00b7} Ctrl+U clear field"
    );
    assert_eq!(
        f.read_with(cx, |f, _| f.notes()),
        ["defaults to `general.default_branch_name`"]
    );
    // The terminal UI's label column (sixteen wide at least) left of each field, and the caret in Name.
    for ix in 0..3 {
        gesture_common::assert_label_beside(cx, w.window, ix, true);
    }
    let focused = cx
        .update_window(w.window, |_, win, cx| f.read(cx).focused_field(win, cx))
        .unwrap();
    assert_eq!(focused, Some(1), "the caret starts in Name");
    // The line under the fields says what Create will do, or why it cannot.
    type_into(cx, w.window, 0, parent.path().to_str().unwrap());
    type_into(cx, w.window, 1, "fresh");
    let line = f.read_with(cx, |f, cx| f.preview_line(cx)).unwrap();
    assert_eq!(
        line,
        format!("Will create {}", parent.path().join("fresh").display())
    );
    type_into(cx, w.window, 1, "a/b");
    let line = f.read_with(cx, |f, cx| f.preview_line(cx)).unwrap();
    assert!(line.contains("single folder"), "{line}");
    // Ctrl+U empties the field that has the keyboard.
    type_into(cx, w.window, 1, "abc");
    let handle = f.read_with(cx, |f, cx| {
        use gpui_kit::Focusable as _;
        f.focus_handle(cx)
    });
    cx.update_window(w.window, |_, win, cx| handle.focus(win, cx))
        .unwrap();
    press(cx, w.window, "ctrl-u");
    assert_eq!(f.read_with(cx, |f, cx| f.values(cx).texts[0].clone()), "");
}

#[gpui_kit::test]
fn the_worktree_form_has_the_terminal_uis_footer_and_plan_line(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    wait_until(cx, "the Refs", |cx| {
        w.ws(cx, 0).read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Local).is_empty()
        })
    });
    w.run(cx, "palette.create_worktree_from_current_branch");
    let f = form_now(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.hint_line()),
        "Tab next \u{00b7} Enter create \u{00b7} Ctrl+B browse \u{00b7} Space toggle"
    );
    let line = f.read_with(cx, |f, cx| f.preview_line(cx)).unwrap();
    assert!(line.starts_with("Will create "), "{line}");
    // The terminal UI's label column left of Name, Folder, Ref and Branch; the box keeps its own line.
    for ix in 0..4 {
        gesture_common::assert_label_beside(cx, w.window, ix, true);
    }
    // The box stands in the fields' column, as the terminal UI draws it at `field_x` (falsified: at the
    // label column it started 100 px left of the fields).
    let open_ix = f.read_with(cx, |f, _| f.spec().fields.len() - 1);
    let check = gesture_common::bounds(cx, w.window, &format!("form-check-{open_ix}"));
    let field = gesture_common::bounds(cx, w.window, "form-field-0");
    assert!(
        (check.left() - field.left()).abs() < gpui_kit::px(4.0),
        "the box under the fields: {check:?} {field:?}"
    );
    // The key line on the buttons' row, one piece per key (each key in the accent, as the terminal UI's).
    let key = gesture_common::bounds(cx, w.window, "form-key-0");
    let cancel = gesture_common::bounds(cx, w.window, "form-cancel");
    assert!(
        key.top() < cancel.bottom() && cancel.top() < key.bottom(),
        "the keys share the buttons' row: {key:?} {cancel:?}"
    );
}

#[gpui_kit::test]
fn the_add_remote_form_has_the_name_the_fetch_url_and_the_push_url(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    wait_until(cx, "the Refs", |cx| {
        w.ws(cx, 0).read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Local).is_empty()
        })
    });
    let other = repo.root().parent().unwrap().join("pushed.git");
    repo.git(&["init", "--bare", &other.to_string_lossy()]);
    w.run(cx, "refs.add_remote");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| form_dialog::current(cx)).is_some()
    });
    let f = form_now(cx);
    let spec = f.read_with(cx, |f, _| format!("{:?}", f.spec().fields));
    for wanted in [
        "Name",
        "Fetch URL",
        "Push URL",
        "https://host/owner/repo.git",
        "(same as fetch URL)",
    ] {
        assert!(spec.contains(wanted), "{wanted} is in {spec}");
    }
    // The terminal UI's popup (`remotes_ui/form.rs` `render`): a "URL" tab heads it, and each label
    // stands left of its field on the field's row.
    gesture_common::bounds(cx, w.window, "form-tab-0");
    for ix in 0..3 {
        let label = gesture_common::bounds(cx, w.window, &format!("form-label-{ix}"));
        let field = gesture_common::bounds(cx, w.window, &format!("form-field-{ix}"));
        assert!(
            label.right() <= field.left(),
            "label {ix} is left of its field"
        );
        assert!(
            label.top() < field.bottom() && field.top() < label.bottom(),
            "label {ix} is on its field's row: {label:?} {field:?}"
        );
    }
    type_into(cx, w.window, 0, "second");
    type_into(cx, w.window, 1, &other.to_string_lossy());
    // A separate push URL is judged: a garbage one is refused with the terminal UI's prefix.
    type_into(cx, w.window, 2, "nonsense");
    submit(cx, w.window);
    let why = form_error(cx).expect("a push URL that is none is refused");
    assert!(why.starts_with("push URL"), "{why}");
    let push = repo.root().parent().unwrap().join("push-target.git");
    repo.git(&["init", "--bare", &push.to_string_lossy()]);
    type_into(cx, w.window, 2, &push.to_string_lossy());
    submit(cx, w.window);
    wait_until(cx, "the remote and its push URL", |_| {
        repo.git(&["remote", "get-url", "--push", "second"]).trim() == push.to_string_lossy()
    });
    assert_eq!(
        repo.git(&["remote", "get-url", "second"]).trim(),
        other.to_string_lossy()
    );
}

#[gpui_kit::test]
fn the_tag_message_is_a_message_area_with_its_keys_line(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    wait_until(cx, "the Refs", |cx| {
        w.ws(cx, 0).read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Local).is_empty()
        })
    });
    // The name box (the inline one needs the Ref column).
    w.run(cx, "palette.toggle_column_ref");
    // An annotated tag: the name box (the name only, as the terminal UI's), then the message dialog.
    crate::refs_ops_common::annotated_tag_message_dialog(cx, w.window, "v9");
    let f = form_now(cx);
    let (spec, title) = f.read_with(cx, |f, _| {
        (format!("{:?}", f.spec().fields), f.spec().title.clone())
    });
    assert!(
        spec.contains("Area"),
        "the message is several lines: {spec}"
    );
    let head = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(
        title,
        gitpoulpi_i18n::msg::prompt_dialog::tag_new_title("v9", &head[..7])
    );
}

#[gpui_kit::test]
fn the_sparse_dialog_offers_disable_only_while_the_checkout_is_sparse(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    wait_until(cx, "the Refs", |cx| {
        w.ws(cx, 0).read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Local).is_empty()
        })
    });
    w.run(cx, "palette.sparse_checkout");
    wait_until(cx, "the dialog", |cx| {
        cx.update(|cx| form_dialog::current(cx)).is_some()
    });
    let f = form_now(cx);
    assert!(
        f.read_with(cx, |f, _| f.button_labels()).is_empty(),
        "no Disable while it is off"
    );
    assert_eq!(
        f.read_with(cx, |f, _| f.notes()),
        ["Separated by spaces or commas, relative to the repository root. The files at the root are always shown."]
    );
}
