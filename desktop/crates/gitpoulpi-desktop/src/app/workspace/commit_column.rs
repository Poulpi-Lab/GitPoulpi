//! The window's side of the commit column (`panels::commit_column`): where it is shown (beside the open
//! Diff, File View or Blame of one commit's file), the `File | All` bar over it, the state it is in, what
//! picking a commit does to the open view (the view follows: its diff of the file when the commit changed
//! it, the file as it was otherwise, a Blame stays a Blame), and the commands (`commands/commit_column_ops.rs`).

use crate::zoom::{self, zpx};
use gitpoulpi_link::history_model::ViewMode;
use std::path::PathBuf;

use gitpoulpi_app::palette::vocab::commit_column::{ColumnCmd, ColumnState};
use gitpoulpi_app::palette::vocab::log_menu::ColumnOp;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::commit_column as m;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    div, relative, AnyElement, App, Context, Focusable as _, InteractiveElement as _,
    IntoElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::file_views::FileTarget;
use super::Center;
use super::Workspace;
use crate::commands::nav_badges::NavTarget;
use crate::panels::commit_column::{ColumnEvent, Mode, Pref, MIN_VIEW, MIN_WIDTH};
use crate::panels::file_views::insight::Mode as InsightMode;
use crate::panels::file_views::insight::Target;
use crate::theme::Skin;

/// The reopen strip's width beside the view while the column is hidden.
const STRIP_WIDTH: f32 = 16.0;

/// What the column sits beside.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum Host {
    /// A commit's diff of a file.
    Diff { commit: Oid, path: PathBuf },
    /// The file as it was at a commit, or blamed as of it.
    Insight {
        commit: Oid,
        path: PathBuf,
        blame: bool,
    },
    /// The File History: it has the file's own list.
    History,
}

/// What the open view becomes when another commit is picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Kind {
    Diff,
    Content,
    Blame,
}

impl Workspace {
    /// The view the column is for, when one is open.
    pub(in crate::app) fn column_host(&self, cx: &App) -> Option<Host> {
        match self.center {
            Center::Diff => {
                let d = self.diff.read(cx);
                Some(Host::Diff {
                    commit: d.single_commit()?,
                    path: d.current_path()?,
                })
            }
            Center::Insight => {
                let i = self.views.insight.as_ref()?.read(cx);
                let t = i.target();
                (!t.worktree).then(|| Host::Insight {
                    commit: t.at,
                    path: t.path.clone(),
                    blame: i.mode() == InsightMode::Blame,
                })
            }
            Center::FileHistory => Some(Host::History),
            _ => None,
        }
    }

    fn window_width(window: &Window) -> f32 {
        window.viewport_size().width.as_f32()
    }

    /// The list is drawn beside the open view (not the File History, which has its own).
    pub(in crate::app) fn column_drawn(&self, window: &Window, cx: &App) -> bool {
        matches!(
            self.column_host(cx),
            Some(Host::Diff { .. } | Host::Insight { .. })
        ) && self.column.read(cx).wanted(Self::window_width(window))
    }

    /// The state the column is in now: the file's list in the File History, the Log's commits beside a
    /// commit's file, else off.
    pub fn column_state(&self, window: &Window, cx: &App) -> ColumnState {
        match self.column_host(cx) {
            Some(Host::History) => {
                if self.column.read(cx).pref() == Pref::Off {
                    ColumnState::Off
                } else {
                    ColumnState::File
                }
            }
            Some(_) if self.column_drawn(window, cx) => ColumnState::Graph,
            _ => ColumnState::Off,
        }
    }

    /// The bar's `File | All` pick is remembered: a commit's file opened while the column is wanted and `File` is
    /// the remembered list opens as that file's History, the way a click on `File` would, instead of the Log's
    /// commits. Once per opened file: leaving the History for the graph (or a click on `All`) sets the mode to
    /// `All`, so this does not fight the user (the terminal UI's `apply_remembered_list`).
    pub(in crate::app) fn apply_remembered_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The mode the file was opened in (File View, Blame) is kept by its History (the terminal UI's
        // `history_origin`); a diff stays a diff.
        let (commit, path, mode) = match self.column_host(cx) {
            Some(Host::Diff { commit, path }) => (commit, path, ViewMode::Diff),
            Some(Host::Insight {
                commit,
                path,
                blame,
            }) => (
                commit,
                path,
                if blame {
                    ViewMode::Blame
                } else {
                    ViewMode::File
                },
            ),
            _ => {
                self.list_applied_to = None;
                return;
            }
        };
        let column = self.column.read(cx);
        if column.mode() != Mode::File || !column.wanted(Self::window_width(window)) {
            return;
        }
        let key = (path.clone(), commit);
        if self.list_applied_to.as_ref() == Some(&key) {
            return;
        }
        self.list_applied_to = Some(key);
        // At once, before the frame draws the centre: a deferred History left one frame of the diff (or the
        // File View, the Blame) beside the Log's commits on screen first.
        self.open_history_in(path, commit, Some(commit), mode, window, cx);
    }

    // -- painting ----------------------------------------------------------------------------------

    /// The open view with the `File | All` bar over it and the column beside it.
    pub(in crate::app) fn with_column(
        &mut self,
        view: AnyElement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The TUI's bar is over every Diff and File View, a working-tree one too (where the choice is
        // remembered and the column says it has no commit to follow).
        let host = self.column_host(cx);
        if host.is_none() && !matches!(self.center, Center::Diff | Center::Insight) {
            return view;
        }
        let of_a_commit = matches!(host, Some(Host::Diff { .. } | Host::Insight { .. }));
        let skin = cx.global::<Skin>().clone();
        let state = self.column_state(window, cx);
        let remembered = self.column.read(cx).mode();
        // A conflicted file's card has no bar, as in the terminal UI.
        let bar = (!(self.center == Center::Diff && self.diff.read(cx).card_shown()))
            .then(|| self.view_bar(state, remembered, window, cx));
        let body = if state == ColumnState::Graph {
            let width = self.column.read(cx).width();
            h_flex()
                .size_full()
                .overflow_hidden()
                .gap(zpx(6.0))
                .child(
                    div()
                        .w(zpx(width))
                        .min_w(zpx(MIN_WIDTH))
                        .max_w(relative(0.6))
                        .flex_none()
                        .h_full()
                        .relative()
                        .child(self.column.clone())
                        .children(
                            crate::commands::nav_badges::char_for(NavTarget::CommitColumn, cx)
                                .map(|c| crate::commands::nav_badges::chip(c, &skin)),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(zpx(MIN_VIEW))
                        .h_full()
                        .relative()
                        .child(view)
                        .children(
                            crate::commands::nav_badges::char_for(NavTarget::Log, cx)
                                .map(|c| crate::commands::nav_badges::chip(c, &skin)),
                        ),
                )
                .into_any_element()
        } else if of_a_commit && Self::window_width(window) >= zoom::scale(MIN_WIDTH + MIN_VIEW) {
            // Hidden, and it would fit: a strip brings it back by mouse (Alt+C and the palette's Toggle
            // are its keyboard twins).
            let hot = skin.hover;
            h_flex()
                .size_full()
                .overflow_hidden()
                .child(
                    div()
                        .id("column-strip")
                        .debug_selector(|| "column-strip".to_string())
                        .flex_none()
                        .w(zpx(STRIP_WIDTH))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .relative()
                        .border_r_1()
                        .border_color(skin.border)
                        .text_color(skin.muted)
                        .cursor_pointer()
                        .hover(move |d| d.bg(hot))
                        .child("\u{203A}")
                        .child(crate::util::focus_mark::border_in(
                            crate::util::focus_mark::Side::Right,
                            "view-bar",
                        ))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_column(ColumnCmd::Toggle, window, cx)
                        })),
                )
                .child(div().flex_1().min_w(zpx(MIN_VIEW)).h_full().child(view))
                .into_any_element()
        } else {
            div().size_full().child(view).into_any_element()
        };
        v_flex()
            .relative()
            .size_full()
            .children(bar)
            .child(div().flex_1().min_h_0().child(body))
            // The bar's line, lit along the view or the column with the keyboard (`util::focus_mark`).
            .child(crate::util::focus_mark::painter("view-bar"))
            .into_any_element()
    }

    // -- what the column asks ----------------------------------------------------------------------

    pub(in crate::app) fn on_column_event(
        &mut self,
        ev: &ColumnEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            ColumnEvent::Say(text) => self.say(text.clone(), cx),
            ColumnEvent::Close => self.run_column(ColumnCmd::Set(ColumnState::Off), window, cx),
            ColumnEvent::Menu => self.run_column(ColumnCmd::Menu, window, cx),
            ColumnEvent::Leave => self.focus_view(window, cx),
        }
    }

    /// The keyboard goes to the view beside the column.
    fn focus_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.center {
            Center::Diff => self.diff.read(cx).focus_handle(cx).focus(window, cx),
            Center::Insight => {
                if let Some(i) = self.views.insight.clone() {
                    let h = i.read(cx).focus_handle_of().clone();
                    h.focus(window, cx);
                }
            }
            _ => {}
        }
    }

    // -- the commands ------------------------------------------------------------------------------

    /// Says why the column is not there, when it is not.
    fn column_why_not(&self, window: &Window, cx: &App) -> &'static str {
        let of_a_commit = matches!(
            self.column_host(cx),
            Some(Host::Diff { .. } | Host::Insight { .. })
        );
        if of_a_commit && !self.column.read(cx).wanted(Self::window_width(window)) {
            m::TOO_NARROW.get()
        } else {
            m::NOT_OPEN.get()
        }
    }

    /// Runs a command of the column.
    pub fn run_column(&mut self, cmd: ColumnCmd, window: &mut Window, cx: &mut Context<Self>) {
        let text = match cmd {
            ColumnCmd::Toggle => self.column_toggle(window, cx),
            ColumnCmd::Set(state) => self.column_set(state, window, cx),
            ColumnCmd::Show(op) => self.column_show(op, window, cx),
            ColumnCmd::ToggleShown(part) => {
                self.column.update(cx, |c, cx| c.toggle_shown(part, cx))
            }
            ColumnCmd::ResetWidths => self.column.update(cx, |c, cx| c.reset_widths(cx)),
            // The terminal UI asks for a commit first: the WIP row has no menu of a commit.
            ColumnCmd::Menu if self.log.read(cx).selected_commit().is_none() => {
                msg::input::SELECT_COMMIT_NOT_WIP.get().to_string()
            }
            _ if !self.column_drawn(window, cx) => self.column_why_not(window, cx).to_string(),
            ColumnCmd::Focus => {
                self.column.read(cx).focus_handle(cx).focus(window, cx);
                m::FOCUSED.get().to_string()
            }
            ColumnCmd::Menu => self.column_menu(window, cx),
            ColumnCmd::Widen => self.column.update(cx, |c, cx| c.widen(cx)),
            ColumnCmd::Narrow => self.column.update(cx, |c, cx| c.narrow(cx)),
            ColumnCmd::ScrollLeft => self.column.update(cx, |c, cx| c.scroll_h(false, cx)),
            ColumnCmd::ScrollRight => self.column.update(cx, |c, cx| c.scroll_h(true, cx)),
            ColumnCmd::NextPart => self.column.update(cx, |c, cx| c.next_part(cx)),
            ColumnCmd::MovePart(side) => self.column.update(cx, |c, cx| c.move_part(side, cx)),
            ColumnCmd::PartWider => self.column.update(cx, |c, cx| c.resize_part(true, cx)),
            ColumnCmd::PartNarrower => self.column.update(cx, |c, cx| c.resize_part(false, cx)),
            ColumnCmd::Fit => self.column.update(cx, |c, cx| c.fit(window, cx)),
            ColumnCmd::FitAll => self.column.update(cx, |c, cx| c.fit_all(window, cx)),
            ColumnCmd::ColumnsMenu => {
                self.column.update(cx, |c, cx| c.open_chooser(window, cx));
                String::new()
            }
        };
        if text.is_empty() {
            cx.notify();
        } else {
            self.say(text, cx);
        }
    }

    /// `Alt+C`: hides the column, or shows it again with the list last chosen.
    fn column_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) -> String {
        let on = match self.column_host(cx) {
            Some(Host::History) => self.column_state(window, cx) == ColumnState::File,
            _ => self.column.read(cx).wanted(Self::window_width(window)),
        };
        let target = if on {
            ColumnState::Off
        } else {
            self.column.read(cx).mode().state()
        };
        self.column_set(target, window, cx)
    }

    /// A click on a segment of the bar's selector: that list, shown; on the lit one the column hides.
    pub(in crate::app) fn column_select(
        &mut self,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = if self.column_state(window, cx) == mode.state() {
            ColumnState::Off
        } else {
            mode.state()
        };
        let text = self.column_set(target, window, cx);
        self.say(text, cx);
    }

    /// Puts the column in `target` and remembers the choice. Off is one choice for both lists and leaves the
    /// mode alone; File opens the open file's history; Graph shows the Log's commits beside the file.
    fn column_set(
        &mut self,
        target: ColumnState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> String {
        let now = self.column_state(window, cx);
        let host = self.column_host(cx);
        match target {
            ColumnState::Off => self
                .column
                .update(cx, |c, cx| c.set_pref(Pref::Off, None, cx)),
            ColumnState::File => match host {
                Some(Host::History) => self
                    .column
                    .update(cx, |c, cx| c.set_pref(Pref::On, Some(Mode::File), cx)),
                Some(Host::Diff { commit, path } | Host::Insight { commit, path, .. }) => {
                    self.column
                        .update(cx, |c, cx| c.set_pref(Pref::On, Some(Mode::File), cx));
                    self.open_history(path, commit, Some(commit), window, cx);
                }
                // The terminal UI's `show_list`: no diff nor file on show, so no history to list.
                None => return msg::history_view::NO_FILE.get().to_string(),
            },
            ColumnState::Graph => {
                self.column
                    .update(cx, |c, cx| c.set_pref(Pref::On, Some(Mode::All), cx));
                match host {
                    Some(Host::History) => {
                        if !self.leave_history_for_graph(window, cx) {
                            return msg::history_view::NO_ROW.get().to_string();
                        }
                    }
                    None => {
                        // Remembered even with nothing to show it beside (yet).
                        return format!(
                            "{} {}",
                            m::state_changed(target.label()),
                            m::NOT_OPEN.get()
                        );
                    }
                    Some(_) => {}
                }
            }
        }
        if now == target {
            String::new()
        } else {
            m::state_changed(target.label())
        }
    }

    /// From the File History to the Log's commits: the open row's commit, its diff of the file, the column
    /// beside it.
    fn leave_history_for_graph(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(h) = self.views.history.clone() else {
            return false;
        };
        let Some((commit, path)) = h
            .read(cx)
            .model()
            .current()
            .map(|e| (e.commit, e.path.clone()))
        else {
            return false;
        };
        // The right side keeps what it showed: a Blame stays a Blame beside the commits, as in the terminal
        // UI (its `All` only changes the list).
        let kind = match h.read(cx).mode() {
            ViewMode::Diff => Kind::Diff,
            ViewMode::File => Kind::Content,
            ViewMode::Blame => Kind::Blame,
        };
        self.log.update(cx, |l, cx| l.select_oid(commit, cx));
        self.show_file_at(commit, path, kind, window, cx);
        true
    }

    /// The menu of the selected commit, with the column's own rows first.
    fn column_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> String {
        let palette = self.command_state(window, cx).palette_context();
        let (at, focus) = {
            let c = self.column.read(cx);
            (c.menu_anchor(), c.focus_handle(cx))
        };
        self.log.update(cx, |l, cx| {
            l.open_column_menu(at, palette, focus, window, cx)
        });
        String::new()
    }

    /// One of the menu's rows on the selected commit.
    fn column_show(&mut self, op: ColumnOp, window: &mut Window, cx: &mut Context<Self>) -> String {
        let Some(commit) = self.log.read(cx).selected_commit() else {
            return msg::input::SELECT_COMMIT_NOT_WIP.get().to_string();
        };
        let path = match self.column_host(cx) {
            Some(Host::Diff { path, .. } | Host::Insight { path, .. }) => path,
            Some(Host::History) => match self.history_path(cx) {
                Some(p) => p,
                None => return m::NOT_OPEN.get().to_string(),
            },
            None => return m::NOT_OPEN.get().to_string(),
        };
        match op {
            ColumnOp::ShowInLog => {
                self.close_view(window, cx);
                self.show_log(cx);
                self.log.update(cx, |l, cx| l.select_oid(commit, cx));
                self.focus_log(window, cx);
            }
            ColumnOp::Diff => self.show_file_at(commit, path, Kind::Diff, window, cx),
            ColumnOp::File => self.show_file_at(commit, path, Kind::Content, window, cx),
            ColumnOp::Blame => self.show_file_at(commit, path, Kind::Blame, window, cx),
        }
        String::new()
    }

    fn history_path(&self, cx: &App) -> Option<PathBuf> {
        self.views
            .history
            .as_ref()
            .map(|h| h.read(cx).model().path.clone())
    }

    // -- following ---------------------------------------------------------------------------------

    /// The Log's selection moved to the commit `to`: the open view follows it while the column is drawn.
    pub(in crate::app) fn follow_column(
        &mut self,
        to: Oid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.column_drawn(window, cx) {
            return;
        }
        match self.column_host(cx) {
            Some(Host::Diff { commit, path }) if commit != to => {
                self.show_file_at(to, path, Kind::Diff, window, cx)
            }
            Some(Host::Insight {
                commit,
                path,
                blame: false,
            }) if commit != to => self.show_file_at(to, path, Kind::Diff, window, cx),
            Some(Host::Insight {
                commit,
                path,
                blame: true,
            }) if commit != to => {
                if let Some(i) = self.views.insight.clone() {
                    let target = Target {
                        path,
                        at: to,
                        worktree: false,
                        staged: false,
                    };
                    i.update(cx, |i, cx| i.retarget(target, InsightMode::Blame, cx));
                }
            }
            _ => {}
        }
    }

    /// Shows the file `path` at `commit` in the centre: its diff there when the commit changed it (else the
    /// file as it was), the file as it was, or its blame. The keyboard stays where it was.
    pub(in crate::app) fn show_file_at(
        &mut self,
        commit: Oid,
        path: PathBuf,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys_in_column = self
            .column
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        let target = FileTarget {
            path: path.clone(),
            at: commit,
            worktree: false,
            staged: false,
        };
        match kind {
            Kind::Blame => self.open_file_view(target, InsightMode::Blame, window, cx),
            Kind::Content => self.open_file_view(target, InsightMode::File, window, cx),
            Kind::Diff => {
                let files = self.backend.commit_diff(commit);
                cx.spawn_in(window, async move |this, cx| {
                    let files = files.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        let files = std::sync::Arc::new(files.unwrap_or_default());
                        match files.iter().position(|f| f.path == path) {
                            Some(ix) => this.show_commit_file_diff(files, ix, commit, window, cx),
                            None => {
                                this.open_file_view(target, InsightMode::File, window, cx);
                            }
                        }
                        if keys_in_column {
                            this.column.read(cx).focus_handle(cx).focus(window, cx);
                        }
                        cx.notify();
                    });
                })
                .detach();
                return;
            }
        }
        if keys_in_column {
            self.column.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    /// The commit's diff of file `ix` in the centre, replacing a File View, Blame or File History.
    pub(in crate::app) fn show_commit_file_diff(
        &mut self,
        files: std::sync::Arc<Vec<gitpoulpi_core::domain::FileDiff>>,
        ix: usize,
        commit: Oid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_image_diff(
            &files,
            ix,
            crate::panels::diff::DiffSource::Commit,
            window,
            cx,
        ) {
            return;
        }
        if self.views.history.take().is_some() {
            self.diff.update(cx, |d, cx| d.set_embedded(false, cx));
        }
        self.views.insight = None;
        self.views.image = None;
        self.views.subs.clear();
        self.views.under = None;
        self.diff.update(cx, |d, cx| {
            d.show_at(
                files,
                ix,
                crate::panels::diff::DiffSource::Commit,
                Some(commit),
                None,
                cx,
            )
        });
        self.center = Center::Diff;
        self.diff.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}
