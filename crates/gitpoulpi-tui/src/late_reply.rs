//! Swallows a start-up probe reply that comes after the probe stopped
//! listening (`startup_probe`).
//!
//! The probe waits [`crate::startup_probe::PROBE_BUDGET`] for the terminal's
//! answers. On a slow start (a loaded machine, kitty still busy) some come
//! later, and crossterm reads them as keys: it knows no OSC or DCS, so
//! `ESC ] 11 ; rgb:1e1e/2e2e/3e3e ESC \` is `Alt+]`, then one key per
//! character, then `Alt+\`. The `/` in the color opened the Refs filter and
//! the rest was typed into it. The two other replies are not keys (crossterm
//! takes `CSI ? <flags> u` and the device attributes for itself, and drops
//! them), so the two string replies are the ones to catch: the background
//! color (OSC 11) and XTVERSION (`ESC P > | <name> ESC \`).
//!
//! Only a reply the probe did not get is expected, and only while the device
//! attributes (the probe's sentinel, answered last) were not in either: once
//! that was read, every reply had been. A key run that starts like a reply
//! and then differs is handed back unchanged, in order.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// A reply longer than this is not one (a color is about 30 characters, a
/// terminal's name and version under 100): the keys are let through again.
const MAX_BODY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// `ESC ] 11 ;` ... : the background color.
    Background,
    /// `ESC P > |` ... : XTVERSION.
    Version,
}

impl Kind {
    /// The characters after the introducer that make the run a reply.
    fn prefix(self) -> &'static [char] {
        match self {
            Kind::Background => &['1', '1', ';'],
            Kind::Version => &['>', '|'],
        }
    }
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    /// The introducer and part of the prefix, held back.
    Prefix { kind: Kind, held: Vec<Event> },
    /// Inside a reply: everything up to the terminator is dropped.
    Body { kind: Kind, len: usize },
}

/// The late replies still expected, and where the input is in one.
#[derive(Debug, Default)]
pub(crate) struct LateReplies {
    background: bool,
    version: bool,
    state: State,
}

fn key(event: &Event) -> Option<&KeyEvent> {
    match event {
        Event::Key(k) if k.kind != KeyEventKind::Release => Some(k),
        _ => None,
    }
}

/// A character as a reply byte reads: no modifier but the Shift crossterm
/// adds to an upper-case letter.
fn plain_char(event: &Event) -> Option<char> {
    let k = key(event)?;
    match k.code {
        KeyCode::Char(c) if (k.modifiers - KeyModifiers::SHIFT).is_empty() => Some(c),
        _ => None,
    }
}

fn alt_char(event: &Event) -> Option<char> {
    let k = key(event)?;
    match k.code {
        KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::ALT) => Some(c),
        _ => None,
    }
}

/// `ESC \` (`Alt+\`) or BEL (`Ctrl+G`): the end of a string reply.
fn is_terminator(event: &Event) -> bool {
    let Some(k) = key(event) else {
        return false;
    };
    match k.code {
        KeyCode::Char('\\') => k.modifiers.contains(KeyModifiers::ALT),
        KeyCode::Char('g') => k.modifiers == KeyModifiers::CONTROL,
        _ => false,
    }
}

impl LateReplies {
    /// What to expect after the start-up probe heard `reply`.
    pub(crate) fn after(reply: &crate::startup_probe::Reply) -> Self {
        let cut_short = reply.attributes.is_none() && cfg!(unix);
        LateReplies {
            background: cut_short && reply.background.is_none(),
            version: cut_short && reply.version.is_none(),
            state: State::Idle,
        }
    }

    fn expects(&self, kind: Kind) -> bool {
        match kind {
            Kind::Background => self.background,
            Kind::Version => self.version,
        }
    }

    fn done(&mut self, kind: Kind) {
        match kind {
            Kind::Background => self.background = false,
            Kind::Version => self.version = false,
        }
    }

    /// Takes one event read from the terminal and returns the events to act
    /// on: none while a reply is being swallowed, the held keys and this one
    /// when the run turned out not to be a reply.
    pub(crate) fn feed(&mut self, event: Event) -> Vec<Event> {
        if !self.background && !self.version && matches!(self.state, State::Idle) {
            return vec![event];
        }
        match std::mem::take(&mut self.state) {
            State::Idle => {
                let kind = match alt_char(&event) {
                    Some(']') => Some(Kind::Background),
                    Some('P') => Some(Kind::Version),
                    _ => None,
                };
                match kind.filter(|k| self.expects(*k)) {
                    Some(kind) => {
                        self.state = State::Prefix {
                            kind,
                            held: vec![event],
                        };
                        Vec::new()
                    }
                    None => vec![event],
                }
            }
            State::Prefix { kind, mut held } => {
                let want = kind.prefix()[held.len() - 1];
                if plain_char(&event) == Some(want) {
                    held.push(event);
                    self.state = if held.len() > kind.prefix().len() {
                        State::Body { kind, len: 0 }
                    } else {
                        State::Prefix { kind, held }
                    };
                    Vec::new()
                } else {
                    held.push(event);
                    held
                }
            }
            State::Body { kind, len } => {
                if is_terminator(&event) {
                    self.done(kind);
                } else if plain_char(&event).is_some() && len < MAX_BODY {
                    self.state = State::Body { kind, len: len + 1 };
                } else {
                    // Not a reply after all (a mouse event, a key with a
                    // modifier, a run too long): stop dropping.
                    self.done(kind);
                    return vec![event];
                }
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_probe::Reply;

    /// The events crossterm makes of `bytes` (the subset a reply uses).
    fn keys(bytes: &str) -> Vec<Event> {
        let mut out = Vec::new();
        let mut chars = bytes.chars();
        while let Some(c) = chars.next() {
            let ev = match c {
                '\x1b' => {
                    let next = chars.next().unwrap();
                    let mods = if next.is_uppercase() {
                        KeyModifiers::ALT | KeyModifiers::SHIFT
                    } else {
                        KeyModifiers::ALT
                    };
                    KeyEvent::new(KeyCode::Char(next), mods)
                }
                '\x07' => KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL),
                c if c.is_uppercase() => KeyEvent::new(KeyCode::Char(c), KeyModifiers::SHIFT),
                c => KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
            };
            out.push(Event::Key(ev));
        }
        out
    }

    fn run(filter: &mut LateReplies, events: Vec<Event>) -> Vec<Event> {
        events.into_iter().flat_map(|e| filter.feed(e)).collect()
    }

    #[cfg(unix)]
    fn cut_short() -> LateReplies {
        LateReplies::after(&Reply::default())
    }

    #[cfg(unix)]
    #[test]
    fn a_late_background_and_version_reply_are_swallowed_and_typing_goes_on() {
        let mut f = cut_short();
        let late = "\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\\x1bP>|kitty(0.35.2)\x1b\\";
        assert_eq!(run(&mut f, keys(late)), Vec::<Event>::new());
        assert_eq!(run(&mut f, keys("/main")), keys("/main"));
    }

    #[cfg(unix)]
    #[test]
    fn a_bel_ends_a_reply_too() {
        let mut f = cut_short();
        assert!(run(&mut f, keys("\x1b]11;rgb:ffff/ffff/ffff\x07")).is_empty());
        assert_eq!(run(&mut f, keys("q")), keys("q"));
    }

    #[cfg(unix)]
    #[test]
    fn a_run_that_only_starts_like_a_reply_is_given_back_in_order() {
        let mut f = cut_short();
        assert_eq!(run(&mut f, keys("\x1b]1x")), keys("\x1b]1x"));
        assert_eq!(run(&mut f, keys("\x1bPa")), keys("\x1bPa"));
        // Still expected afterwards.
        assert!(run(&mut f, keys("\x1b]11;rgb:0/0/0\x07")).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn each_reply_is_swallowed_once() {
        let mut f = cut_short();
        assert!(run(&mut f, keys("\x1b]11;rgb:0/0/0\x07")).is_empty());
        let again = keys("\x1b]11;x");
        assert_eq!(run(&mut f, again.clone()), again);
    }

    #[test]
    fn nothing_is_held_when_the_probe_heard_the_sentinel() {
        let reply = Reply {
            attributes: Some(vec![62]),
            ..Reply::default()
        };
        let mut f = LateReplies::after(&reply);
        let typed = keys("\x1b]11;rgb:0/0/0\x07");
        assert_eq!(run(&mut f, typed.clone()), typed);
    }

    #[cfg(unix)]
    #[test]
    fn a_reply_the_probe_got_is_not_expected_again() {
        let reply = Reply {
            background: Some((0, 0, 0)),
            ..Reply::default()
        };
        let mut f = LateReplies::after(&reply);
        let typed = keys("\x1b]11;x");
        assert_eq!(run(&mut f, typed.clone()), typed);
        assert!(run(&mut f, keys("\x1bP>|foot\x1b\\")).is_empty());
    }
}
