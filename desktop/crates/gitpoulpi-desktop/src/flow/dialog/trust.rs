//! The question the Flow dialog asks before a repository's committed workflow hooks run: "This
//! repository's workflow runs these commands on your machine. Trust them?", with the commands shown
//! verbatim in a scrollable pane and two numbered answers.
//!
//! The pane decides nothing: it reports an [`Event`] and the dialog asks the daemon (`FlowTrustHooks`,
//! which re-reads the file and trusts only the hash it finds on disk). No answer is highlighted until the
//! user moves with an arrow key or presses a digit, so a stray Enter answers nothing. Every mouse action
//! has a key: PgUp / PgDn / Home / End scroll like the wheel, 1 / 2 or Up / Down + Enter answer like a
//! click, Escape goes back to the preview.

use crate::zoom::zpx;
use gitpoulpi_app::flow::hook_trust::{hook_lines, LineKind, Pick};
use gitpoulpi_core::workflow::HookInfo;
use gpui_kit::{point, px, ScrollHandle};

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Not for the pane.
    Ignored,
    /// Used (scrolled, moved the highlight).
    Handled,
    /// Escape: back to the preview, nothing answered.
    Cancel,
    Pick(Pick),
}

pub struct HookTrust {
    /// The hash the daemon gave for the file's hooks (what gets trusted).
    pub hash: String,
    /// The list trusted before, when the hooks changed since.
    pub changed: bool,
    lines: Vec<(LineKind, String)>,
    /// The highlighted answer; `None` until an arrow key or a digit.
    cursor: Option<usize>,
    pub scroll: ScrollHandle,
}

impl HookTrust {
    /// `now`: the commands the repository wants to run; `previous`: the list trusted before when the file
    /// changed since.
    pub fn new(hash: String, now: &[(String, String)], previous: Option<&[HookInfo]>) -> Self {
        Self {
            hash,
            changed: previous.is_some(),
            lines: hook_lines(now, previous),
            cursor: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn lines(&self) -> &[(LineKind, String)] {
        &self.lines
    }

    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    fn page(&self) -> f32 {
        let h: f32 = self.scroll.bounds().size.height.into();
        (h - 20.0).max(20.0)
    }

    fn scroll_by(&self, delta: f32) {
        let off = self.scroll.offset();
        let max: f32 = self.scroll.max_offset().y.into();
        let y: f32 = off.y.into();
        let y = (y - delta).clamp(-max, 0.0);
        self.scroll.set_offset(point(off.x, px(y)));
    }

    pub fn on_key(&mut self, key: &str) -> Event {
        match key {
            "escape" => Event::Cancel,
            "up" | "k" => {
                self.cursor = Some(self.cursor.map_or(0, |c| c.saturating_sub(1)));
                Event::Handled
            }
            "down" | "j" => {
                self.cursor = Some(self.cursor.map_or(0, |c| (c + 1).min(1)));
                Event::Handled
            }
            "enter" => match self.cursor {
                Some(0) => Event::Pick(Pick::Trust),
                Some(_) => Event::Pick(Pick::Skip),
                // No default: Enter answers nothing until the user chose.
                None => Event::Handled,
            },
            "1" => Event::Pick(Pick::Trust),
            "2" => Event::Pick(Pick::Skip),
            "pageup" => {
                self.scroll_by(-self.page());
                Event::Handled
            }
            "pagedown" => {
                self.scroll_by(self.page());
                Event::Handled
            }
            "home" => {
                self.scroll.set_offset(point(zpx(0.0), zpx(0.0)));
                Event::Handled
            }
            "end" => {
                self.scroll_by(f32::MAX / 4.0);
                Event::Handled
            }
            _ => Event::Ignored,
        }
    }
}
