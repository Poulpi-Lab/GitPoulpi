//! Saving and leaving the merge view: the write (`ResolveConflict` through the window), the "Save anyway?"
//! and unsaved-changes questions, resolving the whole file at once, and what a refresh says about the
//! open file.

use gitpoulpi_core::domain::{ConflictEntry, ConflictResolution, ResolveOptions};
use gitpoulpi_i18n::msg::merge as tr;
use gpui_kit::{Context, Window};

use super::{MergeEvent, MergePanel, Saved, Strip, Then};
use crate::dialogs::{self, Choice, Spec};
use gitpoulpi_app::keymap::Action;

/// A button of the merge view's questions as the terminal UI labels it, `Save (S)`, and answered by that
/// key (`merge_view/overlay.rs`).
pub(super) fn keyed(label: &str, action: Action, destructive: bool) -> Choice {
    let shown = gitpoulpi_app::keymap::current().shown(action);
    let text = match shown.as_str() {
        "" => format!("{label} (-)"),
        k => format!("{label} ({})", k.to_uppercase()),
    };
    let choice = if destructive {
        Choice::destructive(text)
    } else {
        Choice::new(text)
    };
    let mut chars = shown.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => choice.key(c.to_ascii_lowercase()),
        _ => choice,
    }
}

/// The Cancel button of those questions, `Cancel (Esc)`.
pub(super) fn cancel() -> Choice {
    let esc = gitpoulpi_app::keymap::chord::KeyChord {
        mods: gitpoulpi_app::keymap::chord::Mods::NONE,
        key: gitpoulpi_app::keymap::chord::Key::Esc,
    }
    .short();
    Choice::new(format!("{} ({esc})", tr::PROMPT_CANCEL.get()))
}

impl MergePanel {
    // -- saving and leaving ----------------------------------------------------------------------------

    pub(super) fn save(&mut self, stage: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A card has no text to write: its buttons resolve the file.
        if self.saving.is_some() || self.card.is_some() {
            return;
        }
        if stage {
            let checks = self.model.save_checks();
            if !checks.is_clean() {
                return self.ask_confirm(checks, window, cx);
            }
        }
        self.send_save(stage, if stage { Then::Close } else { Then::Stay }, cx);
    }

    pub(super) fn send_save(&mut self, stage: bool, then: Then, cx: &mut Context<Self>) {
        let file = self.model.output_file();
        let resolution = match &file.encoding {
            Some(label) => ConflictResolution::UseEncoded {
                text: file.content_string(),
                encoding: label.clone(),
            },
            None => ConflictResolution::UseContent(file.content_string()),
        };
        self.saving = Some(then);
        cx.emit(MergeEvent::Save {
            path: self.path.clone(),
            resolution,
            stage,
            expected: ResolveOptions::oids_of(&self.merge.entry),
        });
        cx.notify();
    }

    /// "Save anyway?": conflicts with nothing picked, or a conflict marker still in the Output.
    pub(super) fn ask_confirm(
        &mut self,
        checks: gitpoulpi_app::merge_view::model::SaveChecks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut lines = Vec::new();
        if !checks.unpicked.is_empty() {
            lines.push(tr::confirm_unpicked(checks.unpicked.len() as u64));
        }
        if let Some(line) = checks.marker_lines.first() {
            lines.push(tr::confirm_markers(*line as u64));
        }
        let goto = checks.unpicked.first().map(|c| c + 1);
        let mut choices = vec![keyed(
            tr::CONFIRM_SAVE_ANYWAY.get(),
            Action::EditorPromptSave,
            false,
        )];
        if let Some(n) = goto {
            choices.push(Choice::new(tr::confirm_go_to(n as u64)));
        }
        choices.push(cancel());
        let me = cx.weak_entity();
        dialogs::open_buttons(
            window,
            cx,
            Spec {
                title: tr::CONFIRM_TITLE.get().to_string(),
                lines,
                choices,
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            0,
            move |ix, cx| {
                let _ = me.update(cx, |this, cx| match (ix, goto) {
                    (0, _) => this.send_save(true, Then::Close, cx),
                    (1, Some(n)) => {
                        this.model_go_to(n - 1);
                        this.reveal_current();
                        cx.notify();
                    }
                    _ => {}
                });
            },
            || {},
        );
    }

    /// Leaving this file (closing it, or going to another): unsaved work asks first.
    pub(super) fn leave(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        if !self.model.is_dirty() {
            return self.leave_now(then, cx);
        }
        let me = cx.weak_entity();
        dialogs::open_buttons(
            window,
            cx,
            Spec {
                title: tr::PROMPT_TITLE.get().to_string(),
                lines: vec![tr::prompt_question(self.path.display())],
                choices: vec![
                    keyed(tr::PROMPT_SAVE.get(), Action::EditorPromptSave, false),
                    keyed(tr::PROMPT_DISCARD.get(), Action::EditorPromptDiscard, true),
                    cancel(),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            0,
            move |ix, cx| {
                let _ = me.update(cx, |this, cx| match ix {
                    0 => this.send_save(false, then, cx),
                    1 => this.leave_now(then, cx),
                    _ => {}
                });
            },
            || {},
        );
    }

    pub(super) fn leave_now(&mut self, then: Then, cx: &mut Context<Self>) {
        match then {
            Then::File(step) => cx.emit(MergeEvent::Goto(step)),
            _ => cx.emit(MergeEvent::Close),
        }
    }

    /// Resolves the whole file at once (a card's choice, or "use A's file").
    pub(super) fn whole(&mut self, resolution: ConflictResolution, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        self.saving = Some(Then::Close);
        cx.emit(MergeEvent::Whole {
            path: self.path.clone(),
            resolution,
            expected: ResolveOptions::oids_of(&self.merge.entry),
        });
    }

    /// The Output is what is on disk now (after the window remembered the picks).
    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.model.mark_saved();
        cx.notify();
    }

    /// The daemon answered a save. A save that did not stage leaves the file conflicted: the window
    /// remembers the picks, then calls [`MergePanel::mark_saved`].
    pub fn on_saved(
        &mut self,
        stage: bool,
        result: Result<(), gitpoulpi_core::Error>,
        cx: &mut Context<Self>,
    ) -> Saved {
        use gitpoulpi_core::domain::ConflictRefusal;
        use gitpoulpi_core::Error;
        let then = self.saving.take().unwrap_or(Then::Stay);
        cx.notify();
        match result {
            Ok(()) if stage || self.card.is_some() => {
                // An agent's proposal: this is the user's confirm.
                if let Some(mark) = &self.proposal {
                    mark.confirm(&self.model.output_text());
                }
                Saved::Staged
            }
            Ok(()) => Saved::Kept(then),
            Err(Error::ConflictRefused(ConflictRefusal::Stale)) => {
                if !matches!(self.strip, Some(Strip::Resolved)) {
                    self.strip = Some(Strip::Changed);
                }
                Saved::Stale
            }
            Err(e) => Saved::Failed(e.to_string()),
        }
    }

    /// A refresh landed: tells the open view when its file was resolved or re-conflicted by somebody
    /// else, and keeps "file k of N" right.
    pub fn on_conflicts(&mut self, entries: &[ConflictEntry], cx: &mut Context<Self>) {
        let n = entries.len().max(1);
        let k = entries
            .iter()
            .position(|e| e.path == self.path)
            .map_or(1, |i| i + 1);
        self.file_pos = (k, n);
        // A save in flight changes the index by itself.
        if self.saving.is_some() {
            return cx.notify();
        }
        match entries.iter().find(|e| e.path == self.path) {
            None => {
                if !matches!(self.strip, Some(Strip::Resolved)) {
                    self.strip = Some(Strip::Resolved);
                }
            }
            Some(e) if ResolveOptions::oids_of(e) != ResolveOptions::oids_of(&self.merge.entry) => {
                if !matches!(self.strip, Some(Strip::Changed)) {
                    self.strip = Some(Strip::Changed);
                }
            }
            Some(_) => {}
        }
        cx.notify();
    }
}
