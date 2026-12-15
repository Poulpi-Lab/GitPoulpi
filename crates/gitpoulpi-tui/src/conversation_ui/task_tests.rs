//! The task boxes of a request's description and comments over the fake
//! provider: a click or a key ticks one through the host (the description's
//! edit, or the comment's), the box shows at once and goes back on a
//! refusal, and an issue's boxes stay read-only with a reason.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use gitpoulpi_hosting::conversation::{ItemKey, TimelineEntry};
use ratatui::style::Modifier;

use super::rows::Text;
use super::tests::{
    comment, conversation, integration, paint, ready, shared, text, wait_for, AREA,
};
use super::*;

const DESCRIPTION: &str = "Adds the column.\n\n- [ ] sorted by planet\n- [x] tested";

/// A pull request whose description and one comment have task items.
fn pr(shared: &std::sync::Arc<std::sync::Mutex<super::tests::Shared>>) -> Conversation {
    {
        let mut s = shared.lock().unwrap();
        let page = s.page.as_mut().unwrap();
        page.header.key = ItemKey::pull_request(7);
        page.header.body.text = DESCRIPTION.into();
        s.caps.edit_description = true;
    }
    let mut conv = conversation(shared, None, None);
    conv.source = worker::Source {
        integration: integration(),
        all: vec![integration()],
        project: "g/p".into(),
        key: ItemKey::pull_request(7),
    };
    ready(&mut conv);
    // The rows (what a box belongs to) come with the first paint.
    let _ = paint(&mut conv, AREA);
    conv
}

fn entries() -> Vec<TimelineEntry> {
    vec![TimelineEntry::Comment(comment(
        "c1",
        "carol",
        "Left to do:\n\n* [ ] docs\n  + [ ] changelog",
        "2026-11-12T10:30:00Z",
    ))]
}

fn click(conv: &mut Conversation, x: u16, y: u16) -> Option<Act> {
    conv.on_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    })
}

fn boxes(conv: &Conversation) -> Vec<(ratatui::layout::Rect, Hit)> {
    conv.hits
        .iter()
        .filter(|(_, h)| matches!(h, Hit::Task { .. }))
        .copied()
        .collect()
}

fn writes(shared: &std::sync::Arc<std::sync::Mutex<super::tests::Shared>>) -> Vec<String> {
    shared.lock().unwrap().write_log.clone()
}

fn settled(conv: &mut Conversation) {
    wait_for(conv, "the write", |c| !c.is_writing());
    let _ = conv.take_write_done();
}

#[test]
fn clicking_a_description_box_ticks_it_through_the_host_and_shows_at_once() {
    let shared = shared(entries());
    let mut conv = pr(&shared);
    let buf = paint(&mut conv, AREA);
    let found = boxes(&conv);
    // Two in the description, two in the comment, each exactly its cells.
    assert_eq!(found.len(), 4, "{}", text(&buf));
    for (rect, _) in &found {
        let cells: String = (rect.x..rect.right())
            .map(|x| buf[(x, rect.y)].symbol().to_string())
            .collect();
        assert!(cells == "[ ]" || cells == "[x]", "{cells:?}");
        // Live: drawn in bold (the read-only look is the plain dim one).
        assert!(buf[(rect.x, rect.y)].modifier.contains(Modifier::BOLD));
    }
    let (rect, hit) = found[0];
    assert_eq!(
        hit,
        Hit::Task {
            item: 0,
            text: Text::Description,
            index: 0
        }
    );
    let act = click(&mut conv, rect.x + 1, rect.y).expect("a click on the box");
    let Act::ToggleTask {
        item,
        text: t,
        index,
    } = act
    else {
        panic!("expected a toggle, got {act:?}");
    };
    conv.toggle_task(item, t, index).unwrap();
    // Shown at once, before the host answers.
    let screen = text(&paint(&mut conv, AREA));
    assert!(screen.contains("[x] sorted by planet"), "{screen}");
    settled(&mut conv);
    assert_eq!(
        writes(&shared),
        ["describe|7|Adds the column.\n\n- [x] sorted by planet\n- [x] tested"]
    );
}

#[test]
fn space_ticks_the_keyboard_box_and_t_moves_to_the_next_one_of_the_entry() {
    let shared = shared(entries());
    let mut conv = pr(&shared);
    conv.select(1);
    let _ = paint(&mut conv, AREA);
    let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    assert!(conv.takes_key(&key(' ')) && conv.takes_key(&key('T')));
    assert_eq!(conv.on_key(key('T')), Some(Act::NextTask));
    assert!(conv.next_task());
    let Some(Act::ToggleTask {
        item,
        text: t,
        index,
    }) = conv.on_key(key(' '))
    else {
        panic!("Space ticks the keyboard's box");
    };
    assert_eq!((item, t, index), (1, Text::Comment, 1));
    // The keyboard's box is drawn reversed.
    let buf = paint(&mut conv, AREA);
    let (rect, _) = boxes(&conv)
        .into_iter()
        .find(|(_, h)| {
            *h == Hit::Task {
                item: 1,
                text: Text::Comment,
                index: 1,
            }
        })
        .unwrap();
    assert!(buf[(rect.x, rect.y)].modifier.contains(Modifier::REVERSED));
    conv.toggle_task(item, t, index).unwrap();
    settled(&mut conv);
    assert_eq!(
        writes(&shared),
        ["edit|c1|Left to do:\n\n* [ ] docs\n  + [x] changelog"]
    );
    // An entry with no boxes leaves Space and T to the surface.
    conv.select(0);
    conv.header.as_mut().unwrap().body.text = "no items".into();
    assert!(!conv.takes_key(&key(' ')));
}

#[test]
fn a_refused_tick_puts_the_box_back_and_says_why() {
    let shared = shared(entries());
    let mut conv = pr(&shared);
    shared.lock().unwrap().fail_write = Some("403 Forbidden".into());
    conv.toggle_task(0, Text::Description, 0).unwrap();
    wait_for(&mut conv, "the refusal", |c| !c.is_writing());
    let done = conv.take_write_done().expect("the outcome");
    assert!(done.result.unwrap_err().contains("403"));
    assert_eq!(conv.header.as_ref().unwrap().body.text, DESCRIPTION);
    assert!(conv.wants_refresh(), "the text is read again");
}

#[test]
fn an_issue_keeps_its_boxes_read_only_with_the_reason() {
    let shared = shared(entries());
    shared
        .lock()
        .unwrap()
        .page
        .as_mut()
        .unwrap()
        .header
        .body
        .text = DESCRIPTION.into();
    let mut conv = conversation(&shared, None, None);
    ready(&mut conv);
    let buf = paint(&mut conv, AREA);
    let found = boxes(&conv);
    assert!(!found.is_empty());
    let (rect, hit) = found[0];
    assert!(!buf[(rect.x, rect.y)].modifier.contains(Modifier::BOLD));
    let Hit::Task {
        item,
        text: t,
        index,
    } = hit
    else {
        unreachable!()
    };
    assert_eq!(
        conv.toggle_task(item, t, index),
        Err(gitpoulpi_i18n::msg::item_view::WHY_TASK_NOT_REQUEST.get())
    );
    assert!(writes(&shared).is_empty(), "nothing is sent");
}
