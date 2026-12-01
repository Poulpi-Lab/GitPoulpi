//! The commit details pane with real gestures: a double click on the author, the date or the message
//! opens the Amend dialog like the terminal UI's, a single click does not; the message is one plain
//! area (no nested box).

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::history::reword;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two\n\nthe body of two")
        .unwrap()
        .build()
}

fn amend_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| reword::current(cx)).is_some()
}

#[gpui_kit::test]
fn a_double_click_on_the_author_the_date_or_the_message_opens_amend_a_single_click_does_not(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    use gitpoulpi_app::palette::vocab::reword_ui::AmendScope as S;
    // The author and the date keep the dialog's whole scope (the caret goes to the field); a line of
    // the message opens it on the part the line belongs to, as the terminal UI does: the first line is
    // the summary, the lines after it the description.
    for (sel, want) in [
        ("detail-author", S::All),
        ("detail-date", S::All),
        ("detail-summary", S::Summary),
        ("detail-description", S::Description),
    ] {
        let p = left_of(cx, window, sel, 12.0);
        click_at(cx, window, p, NONE);
        assert!(!amend_open(cx), "a single click on {sel} opens nothing");
        double_click_at(cx, window, p);
        assert!(amend_open(cx), "a double click on {sel} opens Amend");
        let view = cx.update(|cx| reword::current(cx)).unwrap();
        cx.run_until_parked();
        let field = cx
            .update_window(window, |_, w, cx| {
                view.read(cx).focused_message_field(w, cx)
            })
            .unwrap();
        use gitpoulpi_app::palette::vocab::reword_ui::AmendField as F;
        match want {
            S::Description => assert_eq!(field, F::Description, "{sel}"),
            S::Summary => assert_eq!(field, F::Summary, "{sel}"),
            _ => {}
        }
        cx.update_window(window, |_, w, cx| view.update(cx, |v, cx| v.cancel(w, cx)))
            .unwrap();
        drop(view);
        cx.run_until_parked();
        assert!(!amend_open(cx), "closed again after {sel}");
    }
}

/// The message sits in the details area as one level: no bordered or padded box of its own inside the
/// pane's. Red when the text view's fence keeps its frame (a border and a 14 px padding around the text,
/// a fill that reads as a second, blue box).
#[test]
fn the_message_style_takes_the_fences_own_box_off() {
    use gpui_kit::{px, transparent_black};
    let style = gitpoulpi_desktop::panels::right::message_style("Inter".into());
    let block = &style.code_block;
    let zero = Some(px(0.0).into());
    let b = &block.border_widths;
    assert_eq!(
        [b.top, b.right, b.bottom, b.left],
        [zero, zero, zero, zero],
        "no border"
    );
    let p = &block.padding;
    let zero: Option<gpui_kit::DefiniteLength> = Some(px(0.0).into());
    assert_eq!(
        [p.top, p.right, p.bottom, p.left],
        [zero, zero, zero, zero],
        "no padding"
    );
    assert_eq!(
        block.background,
        Some(transparent_black().into()),
        "no fill"
    );
}

/// Rendered: each line of the message is one text line tall, not a line inside a 14 + 14 px padded and
/// bordered box.
#[gpui_kit::test]
fn the_rendered_message_has_no_frame_around_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    for sel in ["detail-summary", "detail-description"] {
        let height = size_of(cx, window, sel).height.as_f32();
        assert!(height < 30.0, "{sel} is one plain line: {height}");
    }
}
