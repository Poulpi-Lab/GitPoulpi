//! The ref menu as a part of the window: opening it (a right click, a drop, the menu key), what its
//! events do and the overlay it is drawn in.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::{
    anchored, deferred, div, AnyElement, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, Subscription, Window,
};

use super::Workspace;
use crate::daemon::refs_ops as rules;
use crate::ref_menu::{self, MenuFacts, RefMenu, RefMenuEvent};
use crate::ref_target::RefTarget;

/// A drop waiting for its target to be picked (the first step's menu is open): the dragged ref and the refs
/// of the Log row it was released on.
pub(in crate::app) struct DropPick {
    source: RefTarget,
    source_combined: bool,
    targets: Vec<gitpoulpi_link::ref_drop::DropTarget>,
}

/// An open ref menu: what it acts on, where the keyboard goes back to, and its subscription.
pub(in crate::app) struct OpenMenu {
    pub(super) view: Entity<RefMenu>,
    pub(super) target: RefTarget,
    /// For a drop menu, the ref that was dropped.
    source: Option<RefTarget>,
    back_to: Option<gpui_kit::FocusHandle>,
    _sub: Subscription,
}

impl Workspace {
    /// Where a menu opened by the keyboard appears: under the selected Refs row.
    pub fn menu_origin(&self, cx: &gpui_kit::App) -> Point<Pixels> {
        self.refs
            .read(cx)
            .selected_row_origin()
            .unwrap_or_else(|| Point::new(zpx(48.0), zpx(120.0)))
    }

    /// The menu key in the Refs sidebar: the menu of the selected row (`open_context_menu` picks the pane).
    pub(super) fn open_menu_for_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hosting = self.refs.read(cx).hosting().clone();
        if hosting.read(cx).has_focus(window, cx) && hosting.update(cx, |h, cx| h.open_menu(cx)) {
            return;
        }
        if let Some(target) = self.refs.read(cx).selected_target() {
            let at = self.menu_origin(cx);
            return self.open_ref_menu(target, at, window, cx);
        }
        self.say(msg::input::NOTHING_FOR_MENU.get(), cx);
    }

    /// A click on a ref pill of `commit` in the Log: the menu key opens its menu from now on.
    pub fn pick_log_pill(
        &mut self,
        commit: gitpoulpi_core::domain::Oid,
        target: RefTarget,
        cx: &mut Context<Self>,
    ) {
        self.log.update(cx, |l, _| l.pick_pill(commit, target));
    }

    /// Opens the menu of `target` at `at`.
    pub fn open_ref_menu(
        &mut self,
        target: RefTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let RefTarget::File(path, side) = &target {
            return self.open_file_menu(path.clone(), *side, at, window, cx);
        }
        if let Some(items) = self.repo_target_items(&target, cx) {
            let title = self.menu_title_of(&target, cx);
            return self.show_items_titled(items, title, target, at, window, cx);
        }
        let snap = self.snapshot(cx);
        let (hidden, solo) = self.refs.read(cx).hidden_or_solo(&target);
        let items = ref_menu::items_for(&target, &snap, MenuFacts { hidden, solo });
        let title = self.menu_title_of(&target, cx);
        self.show_menu(
            move |cx| RefMenu::new(items, at, cx).with_title(title),
            target,
            None,
            window,
            cx,
        );
    }

    /// The caption of the menu of `target` (the terminal UI's: the ref's name, `stash@{n}`, a remote as
    /// "remote origin", a worktree's folder name, a submodule's path).
    pub(in crate::app) fn menu_title_of(&self, target: &RefTarget, _cx: &gpui_kit::App) -> String {
        match target {
            RefTarget::RemoteNode(name) => msg::remotes::menu_title(name),
            RefTarget::Stash(id) => format!("stash@{{{id}}}"),
            // The `+` menu of the WORKTREES header has no worktree: its own caption.
            RefTarget::Worktree(path) if path.is_empty() => {
                msg::worktree_manage::PLUS_TITLE.get().to_string()
            }
            RefTarget::Worktree(path) => std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone()),
            other => other.name().to_string(),
        }
    }

    fn show_items_titled(
        &mut self,
        items: Vec<crate::ref_menu::Item>,
        title: String,
        target: RefTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_menu(
            move |cx| RefMenu::new(items, at, cx).with_title(title),
            target,
            None,
            window,
            cx,
        );
    }

    /// Opens the Refs pane's own menu (a plain folder row's, a section header's) at `at`.
    pub fn open_pane_menu(
        &mut self,
        menu: crate::panels::refs::PaneMenu,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::panels::refs::PaneMenu;
        let (items, title) = match menu {
            PaneMenu::Folder {
                path,
                all_hidden,
                all_soloed,
            } => (ref_menu::folder_items(all_hidden, all_soloed), path),
            PaneMenu::Section { kind, state } => (
                ref_menu::section_items(kind.section(), state),
                kind.section().display_title().to_string(),
            ),
            PaneMenu::Sections => return self.open_sections_menu(at, window, cx),
        };
        // The rows act on the pane, not on a ref (the hosting menus do the same).
        let target = RefTarget::Local(String::new());
        self.show_menu(
            move |cx| RefMenu::new(items, at, cx).with_title(title),
            target,
            None,
            window,
            cx,
        );
    }

    /// Opens the show/hide checklist of sections at `at` (the terminal UI's `open_menu` of
    /// `sidebar_sections`): the boxes flip and the menu stays open.
    pub fn open_sections_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.sections_menu_items(cx);
        let title = msg::sidebar::SECTIONS_MENU_TITLE.get().to_string();
        self.show_menu(
            move |cx| RefMenu::new(items, at, cx).with_title(title),
            RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// Opens the menu a drop of `source` on `target` offers. `combined` says which side is a combined Log
    /// pill (a branch and its remote-tracking branch at one commit): the menu then offers the rows of both.
    pub fn open_drop_menu(
        &mut self,
        source: RefTarget,
        target: RefTarget,
        combined: rules::Combined,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        // A side is combined only when the refs say so: a pill for a branch whose remote-tracking branch
        // sits on the same commit.
        let combined = rules::Combined {
            source: combined.source && rules::pill_is_combined(&snap, &source),
            target: combined.target && rules::pill_is_combined(&snap, &target),
        };
        let rows = ref_menu::drop_items(&snap, &source, &target, combined);
        if rows.is_empty() {
            let text = msg::menu_drop::cannot_drop(source.name(), target.name());
            return self.say(text, cx);
        }
        let title = format!("{} \u{25B8} {}", source.name(), target.name());
        self.show_menu(
            move |cx| RefMenu::for_drop(title, rows, at, cx),
            target,
            Some(source),
            window,
            cx,
        );
    }

    /// A drop released on a Log pill (the terminal UI's `drop_on_log_pill`): when the pill's commit carries
    /// several refs that can take it, the first step asks which one (the pill shows one name and a `+N`
    /// chip); otherwise the drop menu opens for the pill. A Refs row or a row of the `+N` popup is exact and
    /// goes straight to [`Self::open_drop_menu`].
    pub fn drop_on_log_pill(
        &mut self,
        source: RefTarget,
        target: RefTarget,
        combined: rules::Combined,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        let targets = match (source.kind(), target.kind()) {
            (Some(sk), Some(tk)) => gitpoulpi_link::ref_drop::row_drop_targets(
                &snap.refs,
                (&target.name(), tk),
                (&source.name(), sk, combined.source),
            ),
            _ => Vec::new(),
        };
        if targets.len() < 2 {
            return self.open_drop_menu(source, target, combined, at, window, cx);
        }
        let items = ref_menu::pick_target_items(&targets);
        let title = msg::menu_drop::pick_target(source.name());
        self.pending_drop_pick = Some(DropPick {
            source,
            source_combined: combined.source,
            targets,
        });
        self.show_menu(
            move |cx| RefMenu::new(items, at, cx).with_title(title),
            target,
            None,
            window,
            cx,
        );
    }

    /// The first step's row `index`: the drop menu for that target, where the first step was.
    pub(in crate::app) fn pick_drop_target(
        &mut self,
        index: u8,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pick) = self.pending_drop_pick.take() else {
            return;
        };
        let Some(t) = pick.targets.get(usize::from(index)) else {
            return;
        };
        let combined = rules::Combined {
            source: pick.source_combined,
            target: t.combined,
        };
        let target = RefTarget::of_kind(t.kind, &t.name);
        self.open_drop_menu(pick.source, target, combined, at, window, cx);
    }

    pub(in crate::app) fn show_menu(
        &mut self,
        build: impl FnOnce(&mut Context<RefMenu>) -> RefMenu,
        target: RefTarget,
        source: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Another menu replaces an open question: its held ticket ends.
        if self.ref_menu.is_some() {
            self.drop_question_ticket();
        }
        let back_to = window.focused(cx);
        let view = cx.new(build);
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &RefMenuEvent, window, cx| {
            this.on_menu_event(ev, window, cx)
        });
        use gpui_kit::Focusable as _;
        let focus = view.read(cx).focus_handle(cx);
        self.ref_menu = Some(OpenMenu {
            view,
            target,
            source,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    pub(super) fn on_menu_event(
        &mut self,
        ev: &RefMenuEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            RefMenuEvent::Refused(why) => self.say(why.clone(), cx),
            RefMenuEvent::Close => self.close_ref_menu(window, cx),
            RefMenuEvent::Hosting(act) => {
                let act = act.clone();
                self.close_ref_menu(window, cx);
                self.run_hosting_act(act, window, cx);
            }
            // The checklist stays open: the boxes flip in place.
            RefMenuEvent::Run(crate::commands::refs_ops::RefOp::Sections(op)) => {
                self.run_refs_pane_op(*op, window, cx);
                let items = self.sections_menu_items(cx);
                if let Some(menu) = self.ref_menu.as_ref() {
                    menu.view.update(cx, |m, cx| m.replace_items(items, cx));
                }
            }
            // From the section's fold menu: the checklist opens where that menu was.
            RefMenuEvent::Run(crate::commands::refs_ops::RefOp::SectionsMenu) => {
                let at = self.ref_menu.as_ref().map(|m| m.view.read(cx).position);
                self.close_ref_menu(window, cx);
                let at = at.unwrap_or_else(|| self.menu_origin(cx));
                self.open_sections_menu(at, window, cx);
            }
            // The first step of a drop on a multi-ref Log row: the drop menu opens where it was.
            RefMenuEvent::Run(crate::commands::refs_ops::RefOp::DropPick(i)) => {
                let at = self.ref_menu.as_ref().map(|m| m.view.read(cx).position);
                self.close_ref_menu(window, cx);
                let at = at.unwrap_or_else(|| self.menu_origin(cx));
                self.pick_drop_target(*i, at, window, cx);
            }
            RefMenuEvent::Run(op) => {
                let target = self.ref_menu.as_ref().map(|m| m.target.clone());
                // A question's answer takes its held ticket on; only a close without one cancels it.
                let held =
                    matches!(op, crate::commands::refs_ops::RefOp::TransferRow(_)).then(|| {
                        (
                            self.question_ticket.take(),
                            self.pending_autostash.take(),
                            std::mem::take(&mut self.pending_guided),
                        )
                    });
                self.close_ref_menu(window, cx);
                if let Some((ticket, autostash, guided)) = held {
                    self.question_ticket = ticket;
                    self.pending_autostash = autostash;
                    self.pending_guided = guided;
                }
                self.run_ref_op(*op, target, window, cx);
            }
            RefMenuEvent::Drop(op) => {
                let pair = self
                    .ref_menu
                    .as_ref()
                    .and_then(|m| m.source.clone().map(|s| (s, m.target.clone())));
                self.close_ref_menu(window, cx);
                if let Some((source, target)) = pair {
                    let pull_mode = gitpoulpi_config::Settings::resolve_ambient()
                        .map(|s| s.config().git.pull_mode)
                        .unwrap_or_default();
                    let plan =
                        rules::drop_plan(&self.snapshot(cx), *op, &source, &target, pull_mode);
                    self.carry_out(plan, window, cx);
                }
            }
        }
    }

    /// Closes the menu and gives the keyboard back to where it was.
    pub fn close_ref_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_question_ticket();
        if let Some(menu) = self.ref_menu.take() {
            if let Some(handle) = menu.back_to {
                handle.focus(window, cx);
            }
            cx.notify();
        }
    }

    /// The open ref menu, for tests and the window.
    pub fn ref_menu(&self) -> Option<&Entity<RefMenu>> {
        self.ref_menu.as_ref().map(|m| &m.view)
    }

    /// The menu drawn over the window, at its position.
    pub(in crate::app) fn menu_overlay(&self, cx: &gpui_kit::App) -> Option<AnyElement> {
        let menu = self.ref_menu.as_ref()?;
        let (at, corner) = {
            let m = menu.view.read(cx);
            (m.position, m.anchor)
        };
        Some(
            deferred(
                anchored()
                    .position(at)
                    .anchor(corner)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(div().occlude().child(menu.view.clone())),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
