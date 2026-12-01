//! `Ctrl+V` and `Shift+Insert` as keys, turned into the paste every text
//! input already takes.
//!
//! Most terminals answer those keys themselves with a bracketed paste
//! (`Event::Paste`), which every input handles (see the `Event::Paste` arms of
//! `event_loop::window::drain`). A terminal that forwards them as *keys*
//! (WezTerm on Windows, any terminal with the kitty keyboard protocol on)
//! never pastes by itself, so the key is answered here, once, for all inputs:
//! the clipboard's text goes down the same `Event::Paste` route, and each
//! input applies its own rules (control characters dropped from a single
//! line, a token trimmed...).
//!
//! Nothing here logs or shows the text: it can be a secret.
//!
//! When the terminal sends both the key and a bracketed paste of the same
//! text, the second one is dropped ([`Recent`]).

use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// How long after a key-made paste an identical bracketed paste is its echo.
const ECHO_WINDOW: Duration = Duration::from_millis(400);

/// Whether `key` is a paste key: `Ctrl+V` (as `Char('v')` with `CONTROL`, or
/// as the bare control character `\x16`) or `Shift+Insert`.
pub(crate) fn is_paste_key(key: &KeyEvent) -> bool {
    if key.kind != KeyEventKind::Press {
        return false;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char('\u{16}') => !alt,
        KeyCode::Char(c) if ctrl && !alt => c.eq_ignore_ascii_case(&'v'),
        KeyCode::Insert => key.modifiers.contains(KeyModifiers::SHIFT) && !ctrl && !alt,
        _ => false,
    }
}

/// The last paste made from a key, to recognise the bracketed paste a
/// terminal may send for the same gesture.
#[derive(Debug, Default)]
pub(crate) struct Recent {
    last: Option<(Instant, String)>,
}

impl Recent {
    /// Remembers that `text` was just pasted from a key.
    pub(crate) fn note(&mut self, text: &str, now: Instant) {
        self.last = Some((now, text.to_string()));
    }

    /// Whether `text` arriving as a bracketed paste is the echo of the key
    /// paste just made.
    pub(crate) fn is_echo(&self, text: &str, now: Instant) -> bool {
        self.last
            .as_ref()
            .is_some_and(|(at, t)| now.duration_since(*at) <= ECHO_WINDOW && t == text)
    }
}

/// Turns a paste key into the `Event::Paste` of the clipboard's text, using
/// `read` for the clipboard. `None` when `event` is no paste key, or the
/// clipboard has nothing to give (nothing is pasted then).
pub(crate) fn as_paste(
    event: &Event,
    read: impl FnOnce() -> Result<String, String>,
) -> Option<Event> {
    let Event::Key(key) = event else { return None };
    if !is_paste_key(key) {
        return None;
    }
    match read() {
        Ok(text) if !text.is_empty() => Some(Event::Paste(text)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, mods)
    }

    #[test]
    fn the_paste_keys_in_every_spelling() {
        let ctrl = KeyModifiers::CONTROL;
        assert!(is_paste_key(&key(KeyCode::Char('v'), ctrl)));
        assert!(is_paste_key(&key(
            KeyCode::Char('V'),
            ctrl | KeyModifiers::SHIFT
        )));
        assert!(is_paste_key(&key(
            KeyCode::Char('\u{16}'),
            KeyModifiers::NONE
        )));
        assert!(is_paste_key(&key(KeyCode::Insert, KeyModifiers::SHIFT)));
        assert!(!is_paste_key(&key(KeyCode::Insert, KeyModifiers::NONE)));
        assert!(!is_paste_key(&key(KeyCode::Char('v'), KeyModifiers::NONE)));
        assert!(!is_paste_key(&key(
            KeyCode::Char('v'),
            ctrl | KeyModifiers::ALT
        )));
        let mut release = key(KeyCode::Char('v'), ctrl);
        release.kind = KeyEventKind::Release;
        assert!(!is_paste_key(&release));
    }

    #[test]
    fn an_empty_or_failed_clipboard_pastes_nothing() {
        let k = Event::Key(key(KeyCode::Char('v'), KeyModifiers::CONTROL));
        assert_eq!(
            as_paste(&k, || Ok("tok".into())),
            Some(Event::Paste("tok".into()))
        );
        assert_eq!(as_paste(&k, || Ok(String::new())), None);
        assert_eq!(as_paste(&k, || Err("no clipboard".into())), None);
    }

    #[test]
    fn the_echo_is_the_same_text_soon_after() {
        let t0 = Instant::now();
        let mut r = Recent::default();
        assert!(!r.is_echo("a", t0));
        r.note("a", t0);
        assert!(r.is_echo("a", t0 + Duration::from_millis(100)));
        assert!(!r.is_echo("b", t0 + Duration::from_millis(100)));
        assert!(!r.is_echo("a", t0 + Duration::from_secs(2)));
    }
}
