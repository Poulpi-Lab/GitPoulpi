//! The right pane's `Ctrl+N` badges (the terminal UI's `FocusTarget`s of the Status pane): on the working
//! changes each list and the commit form's Summary, on a commit's details the changed-files list and its
//! controls (Path / Tree, sort, View all files, the filter). Pressing a badge does what the click does.

use gpui_kit::{Context, Focusable as _, Window};

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;

use super::status::ListView;
use super::{Mode, RightPanel};
use crate::commands::nav_badges::{self, NavTarget};
use crate::theme::Skin;

impl RightPanel {
    /// The sub-panes `Ctrl+N` can focus here, in the terminal UI's badge order.
    pub fn nav_targets(&self) -> Vec<NavTarget> {
        match self.mode {
            Mode::Wip => vec![
                NavTarget::StatusSection(StatusSection::Unstaged),
                NavTarget::StatusSection(StatusSection::Staged),
                NavTarget::ComposerSummary,
            ],
            Mode::Commit(..) => vec![
                NavTarget::CommitFiles,
                NavTarget::CommitPathTree,
                NavTarget::CommitSort,
                NavTarget::CommitViewAll,
                NavTarget::CommitFilter,
            ],
            Mode::Empty | Mode::Compare(_) => Vec::new(),
        }
    }

    /// "Focus Status Pane": the pane takes the keyboard and, on the working tree's lists, the cursor lands
    /// on the first row (Unstaged, else Staged) when it is in neither, as the terminal UI's focused status
    /// pane shows its cursor row.
    pub fn focus_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if matches!(self.mode, Mode::Wip) && !self.view_all && self.selection.cursor().is_none() {
            let section = if self.section_view(StatusSection::Unstaged).0.is_empty() {
                StatusSection::Staged
            } else {
                StatusSection::Unstaged
            };
            let (rows, files) = self.section_view(section);
            self.selection.land(&ListView {
                section,
                rows: &rows,
                files: &files,
            });
        }
        cx.notify();
    }

    /// Pressing the badge of `target`: the same as a click on it (the toggles flip, the lists and fields
    /// take the keyboard).
    pub fn focus_nav(&mut self, target: NavTarget, window: &mut Window, cx: &mut Context<Self>) {
        match target {
            NavTarget::StatusSection(section) => {
                self.focus.focus(window, cx);
                let (rows, files) = self.section_view(section);
                self.selection.land(&ListView {
                    section,
                    rows: &rows,
                    files: &files,
                });
                cx.notify();
            }
            NavTarget::ComposerSummary => self.focus_summary(window, cx),
            NavTarget::CommitFiles => {
                self.focus.focus(window, cx);
                if self.selected.is_none() {
                    self.step_file(1, cx);
                }
            }
            NavTarget::CommitPathTree => {
                self.toggle_tree(cx);
            }
            NavTarget::CommitSort => {
                self.sort_az = !self.sort_az;
                self.rebuild_rows(cx);
            }
            NavTarget::CommitViewAll => self.toggle_view_all(cx),
            NavTarget::CommitFilter => self.filter.read(cx).focus_handle(cx).focus(window, cx),
            _ => {}
        }
    }

    /// The flag of `target` while a `Ctrl+N` waits, as an absolutely placed chip for the element it sits on.
    pub(super) fn badge_of(
        &self,
        target: NavTarget,
        skin: &Skin,
        cx: &gpui_kit::App,
    ) -> Option<impl gpui_kit::IntoElement> {
        nav_badges::char_for(target, cx).map(|c| nav_badges::chip(c, skin))
    }
}
