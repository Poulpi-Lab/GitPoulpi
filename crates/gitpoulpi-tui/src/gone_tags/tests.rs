use super::*;
use crate::tag_where_ui::tests::tag;
use crossterm::event::{KeyEventState, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn gone(name: &str, at: u8) -> Ref {
    let mut r = tag(name, at, true, &[], &[]);
    if let Some(sync) = r.tag_sync.as_mut() {
        sync.deleted_on = vec!["origin".to_string()].into();
    }
    r
}

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent {
        code: c,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

/// The dialog is one process-wide slot: its tests take turns.
static SERIAL: Mutex<()> = Mutex::new(());

fn root() -> PathBuf {
    PathBuf::from("/repo")
}

#[test]
fn the_notice_comes_with_a_new_tag_not_at_first_load() {
    let plain = tag("v1", 1, true, &["origin"], &[]);
    // First load already lists one: no notice.
    sync(&root(), Some(&[plain.clone(), gone("old", 2)]));
    assert_eq!(notice(), None);
    assert_eq!(pending().len(), 1, "still offered from the palette");
    // A refresh brings another one: the notice, counting both.
    sync(
        &root(),
        Some(&[plain.clone(), gone("old", 2), gone("older", 3)]),
    );
    assert_eq!(notice(), Some((2, vec!["origin".to_string()])));
    // Later hides it; the same list does not bring it back.
    later();
    sync(
        &root(),
        Some(&[plain.clone(), gone("old", 2), gone("older", 3)]),
    );
    assert_eq!(notice(), None);
    // Once decided, the list empties and the notice stays away.
    sync(&root(), Some(&[plain]));
    assert_eq!(notice(), None);
    assert!(pending().is_empty());
}

#[test]
fn every_row_starts_ticked_and_delete_keeps_the_unticked() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert!(open(of_refs(&[gone("a", 1), gone("b", 2), gone("c", 3)])));
    // Untick the second.
    on_key(key(KeyCode::Down));
    on_key(key(KeyCode::Char(' ')));
    let decision = on_key(key(KeyCode::Char('d')));
    assert_eq!(
        decision,
        Some(Decision::Delete {
            delete: vec!["a".into(), "c".into()],
            keep: vec!["b".into()],
        })
    );
    assert!(!is_open());
}

#[test]
fn nothing_ticked_keeps_the_dialog_and_keep_all_keeps_every_tag() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    open(of_refs(&[gone("a", 1), gone("b", 2)]));
    on_key(key(KeyCode::Char('a')));
    assert_eq!(
        on_key(key(KeyCode::Char('d'))),
        Some(Decision::NothingTicked)
    );
    assert!(is_open(), "nothing decided, the dialog stays");
    assert_eq!(
        on_key(key(KeyCode::Char('k'))),
        Some(Decision::KeepAll(vec!["a".into(), "b".into()]))
    );
    assert!(!is_open());
}

#[test]
fn esc_decides_nothing() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    open(of_refs(&[gone("a", 1)]));
    assert_eq!(on_key(key(KeyCode::Esc)), None);
    assert!(!is_open());
    assert!(!open(Vec::new()), "an empty list opens nothing");
}

#[test]
fn the_dialog_lists_the_tags_and_a_click_toggles_a_row() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    open(of_refs(&[gone("a", 1), gone("b", 2)]));
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(render).unwrap();
    let text = dialog_kit::buffer_text(terminal.backend().buffer());
    assert!(text.contains("[x] a"), "{text}");
    assert!(text.contains("[x] b"), "{text}");
    assert!(text.contains(msg::GONE_DELETE.get()), "{text}");
    let row_b = POPUP.lock().unwrap().as_ref().unwrap().row_rects[1].0;
    on_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: row_b.x + 3,
        row: row_b.y,
        modifiers: KeyModifiers::NONE,
    });
    terminal.draw(render).unwrap();
    let text = dialog_kit::buffer_text(terminal.backend().buffer());
    assert!(text.contains("[ ] b"), "{text}");
    // The Delete locally button acts.
    let delete = POPUP.lock().unwrap().as_ref().unwrap().buttons[0].0;
    let decision = on_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: delete.x + 1,
        row: delete.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        decision,
        Some(Decision::Delete {
            delete: vec!["a".into()],
            keep: vec!["b".into()],
        })
    );
    close();
}

#[test]
fn the_notice_paints_its_words_and_buttons() {
    let mut terminal = Terminal::new(TestBackend::new(120, 1)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|f| {
            hits = render_notice(
                f,
                Rect::new(0, 0, 120, 1),
                2,
                &["origin".to_string()],
                Some(NoticeButton::Review),
            )
        })
        .unwrap();
    let text = dialog_kit::buffer_text(terminal.backend().buffer());
    assert!(
        text.contains(&notice_text(2, &["origin".to_string()])),
        "{text}"
    );
    assert!(text.contains(msg::GONE_REVIEW.get()), "{text}");
    assert_eq!(
        hits.iter().map(|(_, b)| *b).collect::<Vec<_>>(),
        vec![NoticeButton::Review, NoticeButton::Later]
    );
}
