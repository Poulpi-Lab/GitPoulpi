//! What the Log says instead of rows, as the terminal UI's Log does (`ui_kit::pane_notice`,
//! `draw/log.rs`): "Loading repository..." with the path, centred and animated, until the first load
//! lands ("Still loading..." past [`LOADING_TIMEOUT`]); the real error when the history could not be read;
//! "(no commits yet)" on an empty history.

use std::time::{Duration, Instant};

use gitpoulpi_i18n::msg;
use gpui_kit::{div, prelude::*, AnyElement, Context};

use super::LogPanel;
use crate::theme::Skin;

/// Past this the first line becomes "Still loading... (large repository?)" (the terminal UI's
/// `LOADING_TIMEOUT`).
pub const LOADING_TIMEOUT: Duration = Duration::from_secs(15);

/// One step of the dots' animation.
const DOT_EVERY: Duration = Duration::from_millis(400);

/// The Log's state while it has no rows to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The first load has not landed: since when.
    Loading(Instant),
    /// The history could not be read: the daemon's own message.
    Error(String),
    /// The history is empty (an unborn HEAD) and there is no working-tree row.
    NoCommits,
}

/// The lines of the loading notice after `elapsed` (the terminal UI's `loading_lines`).
pub fn loading_lines(root: &std::path::Path, elapsed: Duration) -> [String; 2] {
    let path = root.display().to_string();
    if elapsed >= LOADING_TIMEOUT {
        return [msg::pane_notice::STILL_LOADING.get().to_string(), path];
    }
    let dots = match (elapsed.as_millis() / DOT_EVERY.as_millis()) % 4 {
        1 => ".",
        2 => "..",
        3 => "...",
        _ => "",
    };
    [msg::pane_notice::loading(dots), path]
}

impl LogPanel {
    /// The first load has landed.
    pub fn loaded(&self) -> bool {
        self.loaded_once
    }

    /// A load is on its way.
    pub fn loading(&self) -> bool {
        self.reloading
    }

    /// What the Log says now instead of rows, if anything.
    pub fn notice(&self) -> Option<Notice> {
        if let Some(e) = &self.load_error {
            return Some(Notice::Error(e.clone()));
        }
        if !self.loaded_once || self.is_cold() {
            return Some(Notice::Loading(self.load_started));
        }
        (self.data.entry_count() == 0).then_some(Notice::NoCommits)
    }

    /// The notice's element over the list (nothing when the list has rows to show). The loading dots
    /// move on a timer of their own while the notice shows.
    pub(super) fn notice_overlay(
        &mut self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let notice = self.notice()?;
        let lines: Vec<String> = match &notice {
            Notice::Loading(since) => {
                if self._dots.is_none() {
                    self._dots = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(DOT_EVERY).await;
                        let _ = this.update(cx, |this, cx| {
                            this._dots = None;
                            cx.notify();
                        });
                    }));
                }
                loading_lines(&self.backend.repo_root(), since.elapsed()).to_vec()
            }
            Notice::Error(e) => vec![msg::log_draw::log_error(e)],
            // A row of the table, as the terminal UI draws it, not a centred notice.
            Notice::NoCommits => {
                return Some(
                    div()
                        .debug_selector(|| "log-no-commits".to_string())
                        .absolute()
                        .top_0()
                        .left_0()
                        .px_2()
                        .py_1()
                        .text_color(skin.muted)
                        .child(msg::log_draw::NO_COMMITS.get().to_string())
                        .into_any_element(),
                );
            }
        };
        let (selector, color) = match notice {
            Notice::Error(_) => ("log-load-error", skin.warning),
            _ => ("log-loading", skin.muted),
        };
        Some(
            gpui_kit::component::v_flex()
                .debug_selector(move || selector.to_string())
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .px_4()
                .gap_1()
                .text_color(color)
                .children(lines.into_iter().map(|l| div().text_center().child(l)))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loading_lines_animate_then_say_still_loading() {
        let root = std::path::Path::new("/repo");
        assert_eq!(
            loading_lines(root, Duration::from_millis(0))[0],
            msg::pane_notice::loading("")
        );
        assert_eq!(
            loading_lines(root, Duration::from_millis(1300))[0],
            msg::pane_notice::loading("...")
        );
        assert_eq!(
            loading_lines(root, LOADING_TIMEOUT)[0],
            msg::pane_notice::STILL_LOADING.get()
        );
        assert_eq!(loading_lines(root, LOADING_TIMEOUT)[1], "/repo");
    }
}
