//! The shortcut capture as a plain state machine.
//!
//! A frontend opens a [`Capture`] for one action, feeds it the keys the user
//! presses as [`CaptureKey`]s (the chord the key stands for, plus what it
//! means as navigation or typed text) and reads the result: the chord and its
//! conflict analysis for the popup, the buttons on offer, and a
//! [`CaptureStep`] saying whether to keep the popup, close it, or press a
//! button. Writing the binding stays with the frontend (the `[keybindings]`
//! writers of `gitpoulpi_config`).

use crate::keymap::action::ActionDef;
use crate::keymap::chord::ChordError;
use crate::keymap::conflict::{self, Analysis};
use crate::keymap::{KeyChord, Keymap, ACTIONS};
use gitpoulpi_i18n::msg::keys_page as msg;

/// A button of the capture popup (and of the reset confirmation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Replace,
    Save,
    TypeIt,
    Cancel,
    ConfirmReset,
}

impl Btn {
    pub fn label(self) -> &'static str {
        match self {
            Btn::Replace => msg::BTN_REPLACE.get(),
            Btn::Save => msg::BTN_SAVE.get(),
            Btn::TypeIt => msg::BTN_TYPE_IT.get(),
            Btn::Cancel => msg::BTN_CANCEL.get(),
            Btn::ConfirmReset => msg::BTN_RESET_ALL.get(),
        }
    }
}

/// The translated text of a chord parse error (`ChordError`'s own `Display`
/// stays English: it is also what `config.toml` diagnostics say).
pub fn chord_error_text(error: &ChordError) -> String {
    match error {
        ChordError::Empty => msg::CHORD_EMPTY.get().to_string(),
        ChordError::UnknownKey(k) => msg::chord_unknown_key(k),
        ChordError::AltGr => msg::CHORD_ALTGR.get().to_string(),
    }
}

/// What a key means to the popup besides the chord it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Esc,
    Enter,
    Tab,
    BackTab,
    Left,
    Right,
    Backspace,
    /// A printable character typed without Ctrl.
    Char(char),
    /// Anything else: only its chord matters.
    Other,
}

/// One key press, as the capture reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureKey {
    pub kind: KeyKind,
    /// The chord the key stands for, when it is one.
    pub chord: Option<KeyChord>,
}

/// What a key did to the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureStep {
    /// Keep the popup open.
    Stay,
    /// Close it without saving.
    Close,
    /// Press this button.
    Activate(Btn),
}

/// The capture popup's state.
#[derive(Debug, Clone)]
pub struct Capture {
    /// Index into `ACTIONS`.
    pub action: usize,
    /// Add an alternative chord rather than replace the chords.
    pub add: bool,
    pub chord: Option<KeyChord>,
    /// The "Type it instead" field, while it is open.
    pub typing: Option<String>,
    pub error: Option<String>,
    pub analysis: Analysis,
    pub focus: usize,
}

impl Capture {
    /// A fresh capture for the action at index `action` of `ACTIONS`.
    pub fn new(action: usize, add: bool) -> Self {
        Self {
            action,
            add,
            chord: None,
            typing: None,
            error: None,
            analysis: Analysis::default(),
            focus: 0,
        }
    }

    /// A fresh capture for `action`, when the registry has it.
    pub fn for_action(action: crate::keymap::Action) -> Option<Self> {
        ACTIONS
            .iter()
            .position(|d| d.action == action)
            .map(|index| Self::new(index, false))
    }

    pub fn def(&self) -> &'static ActionDef {
        &ACTIONS[self.action]
    }

    /// The chords the action would have after Save.
    pub fn new_chords(&self, km: &Keymap) -> Vec<KeyChord> {
        let Some(chord) = self.chord else {
            return Vec::new();
        };
        let mut chords = if self.add {
            km.chords_of(self.def().action).to_vec()
        } else {
            Vec::new()
        };
        if !chords.iter().any(|c| c.class() == chord.class()) {
            chords.push(chord);
        }
        chords
    }

    /// Takes `chord` as the new binding and analyses it.
    pub fn set_chord(&mut self, chord: KeyChord, km: &Keymap) {
        self.chord = Some(chord);
        self.error = None;
        self.focus = 0;
        let new = self.new_chords(km);
        self.analysis =
            conflict::analyse(km, conflict::current_transport(), self.def().action, &new);
    }

    /// The buttons on offer now.
    pub fn buttons(&self) -> Vec<Btn> {
        let mut out = Vec::new();
        if self.chord.is_some() && self.analysis.refusal.is_none() {
            out.push(if self.analysis.replace.is_some() {
                Btn::Replace
            } else {
                Btn::Save
            });
        }
        out.push(Btn::TypeIt);
        out.push(Btn::Cancel);
        out
    }

    /// Feeds one key press.
    pub fn key(&mut self, key: CaptureKey, km: &Keymap) -> CaptureStep {
        if let Some(text) = self.typing.as_mut() {
            match key.kind {
                KeyKind::Esc => self.typing = None,
                KeyKind::Enter => match KeyChord::parse(text) {
                    Ok(chord) => {
                        self.typing = None;
                        self.set_chord(chord, km);
                    }
                    Err(e) => self.error = Some(msg::bad_chord(text, chord_error_text(&e))),
                },
                KeyKind::Backspace => {
                    text.pop();
                }
                KeyKind::Char(c) => text.push(c),
                _ => {}
            }
            return CaptureStep::Stay;
        }
        if key.kind == KeyKind::Esc {
            return CaptureStep::Close;
        }
        if self.chord.is_some()
            && matches!(
                key.kind,
                KeyKind::Enter | KeyKind::Tab | KeyKind::BackTab | KeyKind::Left | KeyKind::Right
            )
        {
            let buttons = self.buttons();
            match key.kind {
                KeyKind::Enter => {
                    return CaptureStep::Activate(buttons[self.focus.min(buttons.len() - 1)]);
                }
                KeyKind::Tab | KeyKind::Right => self.focus = (self.focus + 1) % buttons.len(),
                _ => self.focus = (self.focus + buttons.len() - 1) % buttons.len(),
            }
        } else if let Some(chord) = key.chord {
            self.set_chord(chord, km);
        }
        CaptureStep::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind: KeyKind) -> CaptureKey {
        CaptureKey { kind, chord: None }
    }

    #[test]
    fn a_chord_key_is_captured_and_enter_then_presses_the_first_button() {
        let km = Keymap::defaults();
        let mut cap = Capture::new(0, false);
        let chord = KeyChord::parse("Ctrl+F9").unwrap();
        let step = cap.key(
            CaptureKey {
                kind: KeyKind::Other,
                chord: Some(chord),
            },
            &km,
        );
        assert_eq!(step, CaptureStep::Stay);
        assert_eq!(cap.chord, Some(chord));
        assert_eq!(cap.buttons()[0], Btn::Save);
        assert_eq!(
            cap.key(key(KeyKind::Enter), &km),
            CaptureStep::Activate(Btn::Save)
        );
    }

    #[test]
    fn escape_closes_and_typing_parses_a_chord_or_says_why_not() {
        let km = Keymap::defaults();
        let mut cap = Capture::new(0, false);
        assert_eq!(cap.key(key(KeyKind::Esc), &km), CaptureStep::Close);
        cap.typing = Some(String::new());
        for c in "Ctrl+Nope".chars() {
            cap.key(key(KeyKind::Char(c)), &km);
        }
        cap.key(key(KeyKind::Enter), &km);
        assert!(cap.error.is_some() && cap.typing.is_some());
        cap.key(key(KeyKind::Esc), &km);
        assert!(cap.typing.is_none());
    }
}
