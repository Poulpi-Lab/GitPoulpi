//! The editing keys and the mouse of a text surface: keys decoded for `Doc::apply_key`, click, drag, double
//! click (a word), shift+click, and the wheel.

use std::time::{Duration, Instant};

use gitpoulpi_app::text::caret::{KeyEdit, Motion, Op};
use gitpoulpi_app::text::doc::{byte_at_visual_in, DocKey, Group};
use gpui_kit::{px, ClipboardItem, Context, KeyDownEvent, Pixels, Point, ScrollEvent, Window};

use super::surface::{line_h, PaintedRow, TextHost};

/// Two clicks this close in time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(450);
/// Lines per wheel notch.
const WHEEL_LINES: f32 = 3.0;

// -- keys ------------------------------------------------------------------------------------------------

/// What an editing key asks for.
#[derive(Debug, PartialEq)]
pub enum KeyAction {
    Doc(DocKey, bool),
    Undo,
    Redo,
    Paste,
    Ignored,
}

/// Decodes a key of the editing set: the arrows with Ctrl for words and Shift to select, Home and End,
/// Page keys, Backspace and Delete (Ctrl for a word is the caret's own `Op`), Enter, Tab and the
/// Ctrl chords of text (A, C, X, V, Z, Y).
pub fn decode_key(key: &str, ctrl: bool, alt: bool, shift: bool, page: usize) -> KeyAction {
    let page = page.max(1) as isize;
    let motion = |m: Motion| {
        KeyAction::Doc(
            DocKey::Caret {
                op: Some(Op::Move(m, shift)),
                group: Group::Alone,
            },
            shift,
        )
    };
    let op = |op: Op, group: Group| {
        KeyAction::Doc(
            DocKey::Caret {
                op: Some(op),
                group,
            },
            shift,
        )
    };
    if alt {
        return KeyAction::Ignored;
    }
    match key {
        "up" if !ctrl => KeyAction::Doc(DocKey::Lines(-1), shift),
        "down" if !ctrl => KeyAction::Doc(DocKey::Lines(1), shift),
        "pageup" => KeyAction::Doc(DocKey::Lines(-page), shift),
        "pagedown" => KeyAction::Doc(DocKey::Lines(page), shift),
        "left" if ctrl => motion(Motion::WordLeft),
        "right" if ctrl => motion(Motion::WordRight),
        "left" => motion(Motion::Left),
        "right" => motion(Motion::Right),
        "home" if ctrl => motion(Motion::TextStart),
        "end" if ctrl => motion(Motion::TextEnd),
        "home" => KeyAction::Doc(DocKey::SmartHome, shift),
        "end" => motion(Motion::LineEnd),
        "enter" if !ctrl => KeyAction::Doc(DocKey::Enter, shift),
        "tab" if shift && !ctrl => KeyAction::Doc(DocKey::BackTab, shift),
        "tab" if !ctrl => KeyAction::Doc(DocKey::Tab, shift),
        "backspace" => op(Op::Backspace, Group::Deleting),
        "delete" => op(Op::Delete, Group::Deleting),
        "a" if ctrl => op(Op::SelectAll, Group::Alone),
        "c" if ctrl => op(Op::Copy, Group::Alone),
        "x" if ctrl => op(Op::Cut, Group::Alone),
        "v" if ctrl => KeyAction::Paste,
        "z" if ctrl && shift => KeyAction::Redo,
        "z" if ctrl => KeyAction::Undo,
        "y" if ctrl => KeyAction::Redo,
        _ => KeyAction::Ignored,
    }
}

/// A key down in the surface. Returns whether it was an editing key (the caller then stops it, so the
/// text input protocol does not see it again).
pub fn key_down<H: TextHost>(h: &mut H, ev: &KeyDownEvent, cx: &mut Context<H>) -> bool {
    let m = &ev.keystroke.modifiers;
    let ctrl = m.control || (cfg!(target_os = "macos") && m.platform);
    let action = decode_key(
        ev.keystroke.key.as_str(),
        ctrl,
        m.alt,
        m.shift,
        h.surface().rows.get().saturating_sub(1),
    );
    let editable = h.editable();
    match action {
        KeyAction::Ignored => false,
        KeyAction::Undo => {
            if editable {
                h.undo(cx);
            }
            true
        }
        KeyAction::Redo => {
            if editable {
                h.redo(cx);
            }
            true
        }
        KeyAction::Paste => {
            if editable {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    super::ime::insert_str(h, &text);
                    h.surface_mut().follow = true;
                    h.edited(cx);
                    cx.notify();
                }
            }
            true
        }
        KeyAction::Doc(key, shift) => {
            // Keys that only move the caret also work on a read-only text.
            let edits = matches!(
                key,
                DocKey::Enter
                    | DocKey::Tab
                    | DocKey::BackTab
                    | DocKey::Caret {
                        op: Some(Op::Backspace | Op::Delete | Op::Cut | Op::Insert(_)),
                        ..
                    }
            );
            if edits && !editable {
                return true;
            }
            let result = h.edit(|doc| doc.apply_key(key, shift));
            match result {
                KeyEdit::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                KeyEdit::Cut(text) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    h.edited(cx);
                }
                KeyEdit::Edited => h.edited(cx),
                KeyEdit::Moved | KeyEdit::Ignored => {}
            }
            h.surface_mut().marked = None;
            h.surface_mut().follow = true;
            cx.notify();
            true
        }
    }
}

// -- mouse -----------------------------------------------------------------------------------------------

/// The byte offset under the pointer.
fn offset_at<H: TextHost>(h: &H, pos: Point<Pixels>) -> usize {
    let s = h.surface();
    let b = s.bounds.get();
    let cw = s.cw.get().max(1.0);
    let y = (pos.y - b.origin.y).as_f32().max(0.0);
    let doc = h.doc();
    let row = (y / line_h()) as usize;
    let line = match s.painted.borrow().get(row) {
        Some(PaintedRow::Line(line)) => *line,
        Some(PaintedRow::Virtual { before, .. }) => *before,
        // Below the last row painted: as many lines on.
        None => s.top + row,
    }
    .min(doc.line_count().saturating_sub(1));
    let x = (pos.x - b.origin.x).as_f32() - s.gutter.get() as f32 * cw;
    let col = s.left + (x.max(0.0) / cw).round() as usize;
    doc.line_start(line) + byte_at_visual_in(doc.line(line), col, doc.tab_cols())
}

/// The virtual row under the pointer, if it is one.
fn virtual_at<H: TextHost>(h: &H, pos: Point<Pixels>) -> Option<usize> {
    let s = h.surface();
    let y = (pos.y - s.bounds.get().origin.y).as_f32();
    if y < 0.0 {
        return None;
    }
    match s.painted.borrow().get((y / line_h()) as usize) {
        Some(PaintedRow::Virtual { id, .. }) => Some(*id),
        _ => None,
    }
}

pub fn mouse_down<H: TextHost>(
    h: &mut H,
    pos: Point<Pixels>,
    shift: bool,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    h.surface().focus.focus(window, cx);
    if let Some(id) = virtual_at(h, pos) {
        h.virtual_clicked(id, window, cx);
        cx.notify();
        return;
    }
    let at = offset_at(h, pos);
    let now = Instant::now();
    let double = h
        .surface()
        .last_click
        .is_some_and(|(t, o)| now.duration_since(t) < DOUBLE_CLICK && o == at);
    h.surface_mut().last_click = Some((now, at));
    h.surface_mut().marked = None;
    if double {
        h.caret_doc().select_word_at(at);
    } else {
        h.caret_doc().set_cursor(at, shift);
        h.surface_mut().dragging = true;
    }
    h.surface_mut().follow = false;
    cx.notify();
}

pub fn mouse_move<H: TextHost>(h: &mut H, pos: Point<Pixels>, cx: &mut Context<H>) {
    if !h.surface().dragging {
        return;
    }
    let at = offset_at(h, pos);
    h.caret_doc().set_cursor(at, true);
    cx.notify();
}

pub fn mouse_up<H: TextHost>(h: &mut H, cx: &mut Context<H>) {
    if h.surface().dragging {
        h.surface_mut().dragging = false;
        cx.notify();
    }
}

pub fn wheel<H: TextHost>(h: &mut H, ev: &ScrollEvent, cx: &mut Context<H>) {
    let d = ev.delta.pixel_delta(px(line_h()));
    let lines = (-d.y.as_f32() / line_h() * (WHEEL_LINES / 3.0)).round() as isize;
    let cols = (-d.x.as_f32() / h.surface().cw.get().max(1.0)).round() as isize;
    let last = h.doc().line_count().saturating_sub(1);
    let s = h.surface_mut();
    s.top = s.top.saturating_add_signed(lines).min(last);
    s.left = s.left.saturating_add_signed(cols);
    s.follow = false;
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_decode_like_the_terminal_editor() {
        assert_eq!(
            decode_key("up", false, false, false, 10),
            KeyAction::Doc(DocKey::Lines(-1), false)
        );
        assert_eq!(
            decode_key("pagedown", false, false, true, 10),
            KeyAction::Doc(DocKey::Lines(10), true)
        );
        assert_eq!(
            decode_key("tab", false, false, true, 10),
            KeyAction::Doc(DocKey::BackTab, true)
        );
        assert_eq!(decode_key("z", true, false, false, 1), KeyAction::Undo);
        assert_eq!(decode_key("z", true, false, true, 1), KeyAction::Redo);
        assert_eq!(decode_key("y", true, false, false, 1), KeyAction::Redo);
        assert_eq!(decode_key("a", false, false, false, 1), KeyAction::Ignored);
        assert_eq!(
            decode_key("left", false, true, false, 1),
            KeyAction::Ignored
        );
    }
}
