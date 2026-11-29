//! S23 in the workbench: the branches the host protects, and the three ways
//! through when one of them blocks the rewrite.
//!
//! The host is read by the window (hosting is client side and only a linked
//! repository is asked): it hands the view a [`HostHandle`], the answer of the
//! lookup arrives later on its channel. What it says reaches the daemon in
//! the recipe's `scope_options.host_protection` (see `request_recipe`), where
//! its patterns count as protected names: the Refs tab lists those branches
//! with the same checkbox and all/none toggle, labelled "protected on
//! GitHub". When one blocks (a refused preview, a push the host rejected) the
//! "How to get through" button opens the overlay that explains the three
//! ways with the exact settings page of the provider. Instructions only:
//! nothing here changes anything on the host.

use std::sync::mpsc;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use gitpoulpi_app::rewrite_host as model;
use gitpoulpi_app::rewrite_host::HowtoLine as Line;
use gitpoulpi_core::domain::rewrite::{HostProtection, PushRefStatus};
use gitpoulpi_i18n::msg::rewrite_host as h;

use super::bars::BarId;
use super::render::{bold, dim, plain, row_bg, wrap, RewriteHit};
use super::{Notice, RewriteView};
use crate::dialog_kit::{self, ButtonState};
use crate::th;

/// What the window learned about the repository's host.
pub(crate) use gitpoulpi_link::rewrite_host::HostHandle;

/// The host side of the workbench.
pub(crate) struct HostState {
    /// The window has not yet handed the host over.
    wanted: bool,
    pub info: Option<HostProtection>,
    answer: Option<mpsc::Receiver<HostProtection>>,
    /// The last preview was refused because every branch in scope is
    /// protected: the how-to is the way out.
    pub refused: bool,
    /// The how-to overlay, when open.
    pub howto: Option<Howto>,
    /// Opens a link in the browser (replaced in tests).
    pub opener: fn(&str) -> Result<(), String>,
}

impl Default for HostState {
    fn default() -> Self {
        Self {
            wanted: true,
            info: None,
            answer: None,
            refused: false,
            howto: None,
            opener: crate::repo_menu::open_url,
        }
    }
}

/// The open overlay: how far the text is scrolled and which link is picked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Howto {
    pub scroll: usize,
    pub link: usize,
}

impl RewriteView {
    // ------------------------------------------------------------ the host

    /// The window has not handed the host over yet.
    pub(crate) fn wants_host(&self) -> bool {
        self.host.wanted
    }

    /// The window's answer: the host (`None`: none can be named) and, for a
    /// linked repository, the lookup on its way.
    pub(crate) fn set_host(&mut self, handle: Option<HostHandle>) {
        self.host.wanted = false;
        if let Some(handle) = handle {
            self.host.info = Some(handle.base);
            self.host.answer = handle.answer;
        }
    }

    /// Takes the lookup's answer when it has come. A change of what is
    /// protected makes the plan on screen stale.
    pub(super) fn poll_host(&mut self) {
        let Some(rx) = &self.host.answer else {
            return;
        };
        match rx.try_recv() {
            Ok(info) => {
                self.host.answer = None;
                self.host.info = Some(info);
                self.touch();
            }
            Err(mpsc::TryRecvError::Disconnected) => self.host.answer = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// What the host protects, once it was asked.
    pub(crate) fn host(&self) -> Option<&HostProtection> {
        self.host.info.as_ref()
    }

    /// "protected on GitHub" when the host protects `name` (short or full).
    pub(crate) fn host_label(&self, name: &str) -> Option<String> {
        model::host_label(self.host()?, name)
    }

    /// The branches the host protects that stand in the way: the ones of the
    /// preview's protected list, the ones a push was refused for, else
    /// whatever the host named.
    fn howto_branches(&self) -> Vec<String> {
        let Some(host) = self.host() else {
            return Vec::new();
        };
        let protected = self.protected();
        let refused = self.push.sent.iter().flat_map(|sent| {
            sent.results
                .iter()
                .filter(|r| r.status == PushRefStatus::RejectedProtectedByHost)
                .map(|r| r.name.as_str())
        });
        model::howto_branches(host, protected.iter().map(|e| e.name.as_str()), refused)
    }

    /// Whether the "How to get through" button is offered: a branch the host
    /// protects is excluded, a push was refused by the host, or the preview
    /// was refused because every branch is protected.
    pub(crate) fn howto_offered(&self) -> bool {
        let Some(host) = self.host() else {
            return false;
        };
        model::howto_offered(host, self.host.refused, &self.howto_branches())
    }

    // ------------------------------------------------------------ the how-to

    pub(crate) fn open_howto(&mut self) {
        if self.host().is_some() {
            self.host.howto = Some(Howto::default());
        }
    }

    pub(crate) fn close_howto(&mut self) {
        self.host.howto = None;
    }

    /// The links of the overlay, in the order they are listed.
    pub(crate) fn howto_links(&self) -> Vec<String> {
        self.host().map(model::howto_links).unwrap_or_default()
    }

    fn howto_lines(&self, width: usize) -> Vec<Line> {
        let Some(host) = self.host() else {
            return Vec::new();
        };
        model::howto_lines(host, self.howto_branches(), width, &wrap)
    }

    fn picked_link(&self) -> Option<String> {
        let at = self.host.howto?.link;
        self.howto_links().get(at).cloned()
    }

    pub(crate) fn howto_copy(&mut self) {
        let Some(url) = self.picked_link() else {
            return;
        };
        let said = crate::clipboard::copy_shared(h::WHAT_LINK.get(), &url);
        self.notice = Some(Notice {
            text: said,
            error: false,
        });
    }

    pub(crate) fn howto_open(&mut self) {
        let Some(url) = self.picked_link() else {
            return;
        };
        self.notice = Some(match (self.host.opener)(&url) {
            Ok(()) => Notice {
                text: h::OPENED.get().to_string(),
                error: false,
            },
            Err(why) => Notice {
                text: why,
                error: true,
            },
        });
    }

    pub(crate) fn howto_pick(&mut self, link: usize) {
        let count = self.howto_links().len();
        if let Some(open) = &mut self.host.howto {
            open.link = link.min(count.saturating_sub(1));
        }
    }

    /// A key while the overlay is open.
    pub(super) fn on_howto_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let Some(open) = self.host.howto else {
            return;
        };
        let links = self.howto_links().len();
        match key.code {
            KeyCode::Esc => self.close_howto(),
            KeyCode::Up => {
                if let Some(o) = &mut self.host.howto {
                    o.scroll = open.scroll.saturating_sub(1);
                }
            }
            KeyCode::Down => {
                if let Some(o) = &mut self.host.howto {
                    o.scroll = open.scroll + 1;
                }
            }
            KeyCode::PageUp => {
                if let Some(o) = &mut self.host.howto {
                    o.scroll = open.scroll.saturating_sub(8);
                }
            }
            KeyCode::PageDown => {
                if let Some(o) = &mut self.host.howto {
                    o.scroll = open.scroll + 8;
                }
            }
            KeyCode::Left => self.howto_pick(open.link.saturating_sub(1)),
            KeyCode::Right | KeyCode::Tab => {
                self.howto_pick((open.link + 1).min(links.saturating_sub(1)))
            }
            KeyCode::Char('c') | KeyCode::Char('C') | KeyCode::Enter => self.howto_copy(),
            KeyCode::Char('o') | KeyCode::Char('O') => self.howto_open(),
            _ => {}
        }
    }

    /// The overlay's buttons and links, as the pointer reaches them.
    pub(super) fn on_howto_press(&mut self, hit: RewriteHit) {
        match hit {
            RewriteHit::HostClose | RewriteHit::HostShield => self.close_howto(),
            RewriteHit::HostLink(i) => {
                self.howto_pick(i);
                self.howto_copy();
            }
            RewriteHit::HostCopy => self.howto_copy(),
            RewriteHit::HostOpen => self.howto_open(),
            _ => {}
        }
    }

    // ------------------------------------------------------------- painting

    /// The Refs tab's dim line when the host's protection could not be read.
    pub(super) fn host_unknown_line(&self) -> Option<String> {
        model::unknown_line(self.host()?)
    }

    pub(super) fn paint_howto(
        &self,
        buf: &mut Buffer,
        bounds: Rect,
        hovered: Option<RewriteHit>,
    ) -> Vec<(Rect, RewriteHit)> {
        let mut hits = Vec::new();
        let Some(open) = self.host.howto else {
            return hits;
        };
        let rect = Rect::new(
            bounds.x + 2,
            bounds.y + 1,
            bounds.width.saturating_sub(4),
            bounds.height.saturating_sub(2),
        );
        if rect.width < 40 || rect.height < 8 {
            hits.push((bounds, RewriteHit::HostShield));
            return hits;
        }
        dialog_kit::panel(buf, rect, h::TITLE.get());
        if let Some(cross) =
            crate::chrome::close_cross::paint(buf, rect, hovered == Some(RewriteHit::HostClose))
        {
            hits.push((cross, RewriteHit::HostClose));
        }
        let inner = Rect::new(rect.x + 2, rect.y + 1, rect.width - 4, rect.height - 2);
        let body = Rect::new(
            inner.x,
            inner.y,
            inner.width,
            inner.height.saturating_sub(3),
        );
        let lines = self.howto_lines(body.width as usize);
        let room = body.height as usize;
        // Keep the picked link in view, then the scroll inside the text.
        let picked_row = lines
            .iter()
            .position(|l| matches!(l, Line::Link(i, _) if *i == open.link));
        let mut top = open.scroll.min(lines.len().saturating_sub(room));
        if self.bar_free(BarId::Howto, Some(open.link)) {
            // The bar or the wheel put the text here, and the picked link
            // has not moved since.
        } else if let Some(row) = picked_row {
            if row < top {
                top = row;
            } else if row >= top + room {
                top = row + 1 - room;
            }
        }
        self.paint_bar_on(
            buf,
            &mut hits,
            hovered == Some(RewriteHit::Bar(BarId::Howto)),
            BarId::Howto,
            (rect.right() - 1, body.y, body.height),
            lines.len(),
            room,
            top,
            Some(open.link),
        );
        for (slot, line) in lines.iter().skip(top).take(room).enumerate() {
            let y = body.y + slot as u16;
            match line {
                Line::Gap => {}
                Line::Heading(text) => {
                    dialog_kit::put(buf, body.x, y, text, body.width, bold(false));
                }
                Line::Text(text) => {
                    dialog_kit::put(buf, body.x, y, text, body.width, plain());
                }
                Line::Dim(text) => {
                    dialog_kit::put(buf, body.x, y, text, body.width, dim());
                }
                Line::Link(i, url) => {
                    let hit = RewriteHit::HostLink(*i);
                    let selected = *i == open.link;
                    let bg = row_bg(selected, hovered == Some(hit));
                    let band = Rect::new(body.x, y, body.width, 1);
                    dialog_kit::fill(buf, band, Style::default().bg(bg));
                    let label = format!("  {}: {url}", h::LINK_LABEL.get());
                    dialog_kit::put(
                        buf,
                        band.x,
                        y,
                        &label,
                        band.width,
                        Style::default().fg(th().ui.text).bg(bg),
                    );
                    hits.push((band, hit));
                }
            }
        }
        // The buttons and the key hint.
        let by = inner.bottom().saturating_sub(2);
        let mut x = inner.x;
        for (label, hit) in [
            (h::BTN_COPY.get(), RewriteHit::HostCopy),
            (h::BTN_OPEN.get(), RewriteHit::HostOpen),
            (h::BTN_CLOSE.get(), RewriteHit::HostClose),
        ] {
            let state = ButtonState::Normal {
                hovered: hovered == Some(hit),
                focused: false,
            };
            let r = dialog_kit::button(buf, x, by, label, state);
            hits.push((r, hit));
            x += r.width + 1;
        }
        dialog_kit::put(
            buf,
            inner.x,
            inner.bottom().saturating_sub(1),
            h::KEYS_HINT.get(),
            inner.width,
            dim(),
        );
        hits.push((rect, RewriteHit::HostPanel));
        hits.push((bounds, RewriteHit::HostShield));
        hits
    }
}
