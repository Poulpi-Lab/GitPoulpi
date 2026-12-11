//! The Log's commit operations on the selected row(s): cherry-pick, revert, reset, detached checkout,
//! copying a field, and opening the commit menu. Each is one daemon action (one undo entry); revert and
//! `reset --hard` ask first, the way the terminal UI's `log_action_confirmation` does.

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::log_menu::CommitField;
use gitpoulpi_app::palette::PaletteContext;
use gitpoulpi_core::domain::{CommitNode, Oid, ResetMode};
use gitpoulpi_i18n::msg;
use gpui_kit::{point, px, AppContext as _, ClipboardItem, Context, Pixels, Point, Window};

use super::menu::CommitMenu;
use super::menu_items::{build, MenuCtx};
use super::{LogEvent, LogPanel};
use crate::daemon::commit_ops::{self as ops, short};
use crate::dialogs;
use crate::form_dialog::{self, ComboOption, Field, FormSpec};
use gitpoulpi_app::log_multiselect::RowKey as MarkKey;

/// A one-line echo of what was copied, so the confirmation is verifiable.
fn preview(value: &str) -> String {
    let line = value.lines().next().unwrap_or("");
    let mut out: String = line.chars().take(40).collect();
    if out.chars().count() < line.chars().count() || value.contains('\n') {
        out.push('\u{2026}');
    }
    out
}

impl LogPanel {
    pub(super) fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(LogEvent::Say(text.into()));
    }

    /// The subject of the Log's first commit (the WIP row is not one).
    pub fn top_subject(&self) -> Option<String> {
        self.data.nodes.first().map(|n| n.summary.clone())
    }

    /// The subject of a commit the Log has loaded.
    pub fn subject_of(&self, oid: Oid) -> Option<String> {
        self.node(oid).map(|n| n.summary.clone())
    }

    fn node(&self, oid: Oid) -> Option<&CommitNode> {
        self.data.nodes.iter().find(|n| n.id == oid)
    }

    /// The commits an operation acts on, oldest first: the marked commits, else the selected one.
    /// Stashes and the WIP row are not commits to apply.
    pub fn target_commits(&self) -> Vec<Oid> {
        // A menu opened on a commit outside the marked ones acts on that commit alone (the terminal UI's
        // right click outside a multi-selection).
        if let Some(oid) = self.acting.filter(|o| !self.marks.contains_id(o)) {
            return vec![oid];
        }
        if self.marks.is_empty() {
            return self.selected_commit().into_iter().collect();
        }
        let display = self.data.display_marks();
        // Stashes and the WIP row are not commits to apply: only a commit of the graph counts.
        let mut commits: Vec<Oid> = self
            .marks
            .in_display_order(&display)
            .into_iter()
            .filter_map(|k| match k {
                MarkKey::Id(oid) if self.node(oid).is_some() => Some(oid),
                _ => None,
            })
            .collect();
        commits.reverse();
        commits
    }

    /// The commit single-commit operations act on, or says why there is none.
    fn single(&mut self, cx: &mut Context<Self>) -> Option<Oid> {
        let commit = self.selected_commit();
        if commit.is_none() {
            self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx);
        }
        commit
    }

    // ---- cherry-pick ---------------------------------------------------------------------------------

    /// Applies the selected commit, or every marked commit oldest first, on top of HEAD.
    pub fn cherry_pick(&mut self, cx: &mut Context<Self>) {
        let commits = self.target_commits();
        match commits.as_slice() {
            [] => self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx),
            [one] => {
                self.backend.submit(ops::cherry_pick_action(*one));
                self.say(msg::menu_log::cherry_picking(short(*one)), cx);
            }
            many => {
                use gitpoulpi_core::domain::CherryPickOutcome as Outcome;
                use msg::link as l;
                let fut = self.backend.cherry_pick_many(many);
                self.say(
                    msg::menu_log::cherry_picking(
                        many.iter()
                            .map(|c| short(*c))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    cx,
                );
                cx.spawn(async move |this, cx| {
                    let text = match fut.await {
                        Ok(Outcome::Completed(done)) => l::cherry_picked(
                            done.iter()
                                .map(|c| short(*c))
                                .collect::<Vec<_>>()
                                .join(", "),
                        ),
                        Ok(Outcome::Conflicted { paused_at, .. }) => {
                            l::cherry_pick_paused(short(paused_at))
                        }
                        Err(why) => why,
                    };
                    let _ = this.update(cx, |this, cx| this.say(text, cx));
                })
                .detach();
            }
        }
    }

    // ---- revert --------------------------------------------------------------------------------------

    /// Reverts the selected commit after asking; a merge commit asks which parent stays first.
    pub fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(commit) = self.single(cx) else {
            return;
        };
        let parents = self
            .node(commit)
            .map(|n| n.parents.clone())
            .unwrap_or_default();
        let me = cx.entity().downgrade();
        if parents.len() < 2 {
            return self.ask_revert(commit, None, window, cx);
        }
        // The terminal UI's dropdown: one row per parent, the first (the branch the merge was made on) is
        // the chosen one and the list is open; a pick goes on to the confirmation.
        let options: Vec<ComboOption> = parents
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let summary = self.node(*p).map_or("", |n| n.summary.as_str());
                ComboOption::new(
                    msg::revert_mainline::parent(i + 1, short(*p), summary),
                    (i + 1).to_string(),
                )
            })
            .collect();
        let form = form_dialog::open(
            window,
            cx,
            FormSpec {
                title: msg::revert_mainline::TITLE.get().to_string(),
                intro: vec![msg::revert_mainline::QUESTION.get().to_string()],
                fields: vec![Field::combo("", "", options, "1", false)],
                submit: msg::menu_log::REVERT
                    .get()
                    .trim_end_matches("...")
                    .to_string(),
                cancel: msg::dialog::CANCEL.get().to_string(),
            },
            |_| Ok(()),
            move |values, window, cx| {
                let parent = values.text(0).parse::<u32>().unwrap_or(1);
                let _ = me.update(cx, |this, cx| {
                    this.ask_revert(commit, Some(parent), window, cx)
                });
            },
        );
        form.update(cx, |f, cx| {
            // The terminal UI's popup: one Escape closes it.
            f.set_escape_closes();
            // A row picked is the answer: no second button to press.
            f.set_on_edit(std::rc::Rc::new({
                let weak = form.downgrade();
                move |_, window, cx| {
                    if let Some(form) = weak.upgrade() {
                        form.update(cx, |f, cx| f.submit(window, cx));
                    }
                }
            }));
            f.open_combo(0, cx);
            f.focus_field(0, window, cx);
        });
    }

    fn ask_revert(
        &mut self,
        commit: Oid,
        mainline: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let backend = self.backend.clone();
        let started = msg::link::ACT_REVERTING.get().to_string();
        let me = cx.entity().downgrade();
        // The terminal UI's `PendingDestructive::Revert` confirmation.
        dialogs::confirm(
            window,
            cx,
            ops::revert_prompt(commit, mainline),
            gitpoulpi_app::confirm_word::ConfirmWord::Revert,
            true,
            move |cx| {
                backend.submit(ops::revert_action(commit, mainline));
                let _ = me.update(cx, |this, cx| this.say(started, cx));
            },
        );
    }

    // ---- reset and checkout --------------------------------------------------------------------------

    /// Moves the current branch to the selected commit; a hard reset asks first.
    pub fn reset(&mut self, mode: ResetMode, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.single(cx) else {
            return;
        };
        let started = msg::menu_log::resetting(ops::mode_word(mode), short(target));
        match ops::reset_prompt(target, mode) {
            None => {
                self.backend.submit(ops::reset_action(target, mode));
                self.say(started, cx);
            }
            Some(prompt) => {
                let backend = self.backend.clone();
                let me = cx.entity().downgrade();
                // The terminal UI's `PendingDestructive::ResetHard` confirmation.
                dialogs::confirm(
                    window,
                    cx,
                    prompt,
                    gitpoulpi_app::confirm_word::ConfirmWord::Reset,
                    true,
                    move |cx| {
                        backend.submit(ops::reset_action(target, mode));
                        let _ = me.update(cx, |this, cx| this.say(started, cx));
                    },
                );
            }
        }
    }

    /// Detaches HEAD onto the selected commit (nothing is lost, so it never asks).
    pub fn checkout_commit(&mut self, cx: &mut Context<Self>) {
        let Some(commit) = self.single(cx) else {
            return;
        };
        self.backend.submit(ops::checkout_action(commit));
        self.say(msg::menu_log::checking_out(short(commit)), cx);
    }

    // ---- copy ----------------------------------------------------------------------------------------

    /// Puts one field of the selected commit on the clipboard.
    pub fn copy_field(&mut self, field: CommitField, cx: &mut Context<Self>) {
        let Some(commit) = self.single(cx) else {
            return;
        };
        let label = ops::field_label(field);
        let text = match self.node(commit) {
            Some(node) => ops::field_value(field, node, crate::prefs::PrefsStore::get(cx).dates()),
            // The ids are still copyable once the commit has left the loaded page.
            None => match field {
                CommitField::ShortSha => short(commit),
                CommitField::LongSha => commit.to_hex(),
                _ => return self.say(msg::menu_log::not_loaded(short(commit)), cx),
            },
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.say(msg::input::copied(label, preview(&text)), cx);
    }

    // ---- the menu ------------------------------------------------------------------------------------

    /// Right-click on row `ix`: a click outside the selection selects that row first.
    pub fn open_menu_on(
        &mut self,
        ix: usize,
        at: Point<Pixels>,
        palette: PaletteContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu_on_in(ix, at, palette, None, window, cx)
    }

    /// The menu of row `ix` of the Log's list (`column` `None`) or of the commit column's (its focus
    /// handle: the menu adds the column's rows and gives the keyboard back to it).
    pub fn open_menu_on_in(
        &mut self,
        ix: usize,
        at: Point<Pixels>,
        palette: PaletteContext,
        column: Option<gpui_kit::FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Inside a multi-selection the menu acts on all of it; outside, on the row under the pointer, which
        // is not selected: the selection and the column beside the Log stay as they were (the terminal UI's
        // `mouse_right.rs` keeps them, and drops only a multi-selection the row is not part of).
        let key = self.data.mark_at(ix);
        let inside = key.as_ref().is_some_and(|k| self.marks.contains(k)) && self.marks.len() > 1;
        if !inside && self.marks.len() > 1 {
            self.marks.reset_to(self.data.mark_at(self.selected));
            cx.notify();
        }
        column.as_ref().unwrap_or(&self.focus).focus(window, cx);
        let row = (!inside).then_some(ix);
        self.open_menu_for(at, palette, column, row, window, cx);
    }

    /// The menu key / Shift+F10 / `.`: the menu of the selected row, beside it.
    pub fn open_menu(
        &mut self,
        palette: PaletteContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.row_anchor();
        self.open_menu_for(at, palette, None, None, window, cx);
    }

    /// The commit column's menu on the selected row (its menu key and palette row): the column's rows,
    /// then the Log's. `at` is where the column's list is.
    pub fn open_column_menu(
        &mut self,
        at: Point<Pixels>,
        palette: PaletteContext,
        focus: gpui_kit::FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_commit().is_none() && self.marks.is_empty() {
            return self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx);
        }
        self.open_menu_for(at, palette, Some(focus), None, window, cx);
    }

    /// Where a keyboard-opened menu appears: under the selected row when the list knows where it is,
    /// else near the top of the Log.
    fn row_anchor(&self) -> Point<Pixels> {
        let bounds = self.scroll.0.borrow().base_handle.bounds();
        let scrolled = -self.scroll.0.borrow().base_handle.offset().y.as_f32();
        let first = (scrolled / crate::graph::ch()).max(0.0) as usize;
        let below = self.selected.saturating_sub(first) as f32 + 1.0;
        let y = (bounds.origin.y + px(crate::graph::ch() * below))
            .min(bounds.origin.y + bounds.size.height);
        point(
            bounds.origin.x + zpx(80.0),
            y.max(bounds.origin.y + zpx(20.0)),
        )
    }

    /// The menu of display row `row` (a right click: not selected), or of the selection (`None`).
    fn open_menu_for(
        &mut self,
        at: Point<Pixels>,
        palette: PaletteContext,
        column: Option<gpui_kit::FocusHandle>,
        row: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (marked, commit) = match row {
            Some(ix) => match self.data.key_at(ix) {
                Some(super::data::RowKey::Commit(oid)) => (vec![oid], Some(oid)),
                _ => (Vec::new(), None),
            },
            None => {
                let marked = self.target_commits();
                let commit = self.selected_commit().or_else(|| marked.first().copied());
                (marked, commit)
            }
        };
        let Some(commit) = commit else {
            let row = row.unwrap_or(self.selected);
            return self.open_non_commit_menu(row, at, palette, window, cx);
        };
        let ctx = MenuCtx {
            head: self
                .data
                .head_branch
                .clone()
                .unwrap_or_else(|| "HEAD".to_string()),
            detached: self.data.head_branch.is_none(),
            selected: marked.len().max(1),
            merge_commit: self.node(commit).is_some_and(|n| n.parents.len() > 1),
            palette: PaletteContext {
                selected_commit: true,
                ..palette
            },
        };
        // The caption is the short SHA, as the terminal UI's menu frame title.
        let title = short(commit);
        let mut items = build(&ctx);
        if marked.len() < 2 {
            items = super::menu_items::with_ref_submenus(items, self.ref_submenus(commit));
        }
        if column.is_some() {
            items = super::menu_items::with_column_rows(items, &ctx);
        }
        let back_to = column.unwrap_or_else(|| self.focus.clone());
        self.show_menu(title, items, at, back_to, window, cx);
        // A row other than the selection: its commands act on it, as on the terminal UI's menu commit,
        // and the selection stays where it was.
        if row.is_some() && self.selected_commit() != Some(commit) {
            let log = cx.entity().downgrade();
            if let Some(menu) = self.menu.clone() {
                menu.update(cx, |m, _| m.set_acting(log, commit));
            }
        }
    }

    /// While a menu row's command runs, the commit it acts on (see `acting`).
    pub(super) fn set_acting(&mut self, commit: Option<Oid>) {
        self.acting = commit;
    }

    /// The menu of a part of the commit details (a right click on the summary, the description or the author):
    /// the amend row of that property, `Edit commit message...` for the message parts, and `Amend...` (the
    /// terminal UI's `detail_part_menu_entries`).
    pub fn open_amend_menu(
        &mut self,
        scope: gitpoulpi_app::palette::vocab::reword_ui::AmendScope,
        at: Point<Pixels>,
        palette: PaletteContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::palette::vocab::reword_ui::AmendScope as S;
        use gitpoulpi_app::palette::PaletteCommand as C;
        use gitpoulpi_i18n::msg::menu_log as m;
        let Some(commit) = self.selected_commit() else {
            return;
        };
        let ctx = MenuCtx {
            head: self
                .data
                .head_branch
                .clone()
                .unwrap_or_else(|| "HEAD".to_string()),
            detached: self.data.head_branch.is_none(),
            selected: 1,
            merge_commit: self.node(commit).is_some_and(|n| n.parents.len() > 1),
            palette: PaletteContext {
                selected_commit: true,
                ..palette
            },
        };
        use super::menu_items::{g, row};
        // The terminal UI's `detail_part_menu_entries`: the amend rows carry ✐, the message editor ✎.
        let amend =
            |label: &str, scope: S| g("\u{2710}", row(label, C::AmendSelectedCommit(scope), &ctx));
        let mut items = Vec::new();
        match scope {
            S::Summary => items.push(amend(m::AMEND_SUMMARY.get(), S::Summary)),
            S::Description => items.push(amend(m::AMEND_DESCRIPTION.get(), S::Description)),
            S::Author => items.push(amend(m::AMEND_AUTHOR.get(), S::Author)),
            S::All | S::Message | S::Date => {}
        }
        if matches!(scope, S::Summary | S::Description) {
            items.push(g(
                "\u{270E}",
                row(m::EDIT_MESSAGE.get(), C::EditSelectedCommitMessage, &ctx),
            ));
        }
        items.push(amend(m::AMEND.get(), S::All));
        let title = short(commit);
        let back_to = self.focus.clone();
        self.show_menu(title, items, at, back_to, window, cx);
    }

    fn show_menu(
        &mut self,
        title: String,
        items: Vec<super::menu_items::Item>,
        at: Point<Pixels>,
        back_to: gpui_kit::FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = cx.new(|cx| CommitMenu::new(title, items, at, back_to, window, cx));
        self._menu_sub = Some(cx.subscribe(&menu, |this, _, _: &super::menu::Closed, cx| {
            this.menu = None;
            this._menu_sub = None;
            cx.notify();
        }));
        self.menu = Some(menu);
        cx.notify();
    }
}

impl LogPanel {
    /// The menu of a ref pill (a right click on it, or the menu key with the pill picked): the ref's rows and
    /// the commit's in one list.
    pub fn open_pill_menu(
        &mut self,
        commit: Oid,
        target: crate::ref_target::RefTarget,
        at: Point<Pixels>,
        palette: PaletteContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // As the terminal UI's (`mouse_right.rs`): the pill's menu carries its commit, nothing selects it.
        self.focus.focus(window, cx);
        // The `+N` list gives way to the menu (the terminal UI's `mouse_right.rs`).
        self.close_ref_popup(cx);
        let snap = self.menu_snapshot();
        let name = target.name();
        let facts = crate::ref_menu::MenuFacts {
            hidden: gitpoulpi_app::refs_tree::hidden_in_graph(
                &self.hidden,
                &name,
                matches!(target, crate::ref_target::RefTarget::Remote(_)),
            ),
            solo: self.solo.contains(&name),
        };
        let ref_items = crate::ref_menu::items_for(&target, &snap, facts);
        let others: Vec<_> = self
            .ref_submenus(commit)
            .into_iter()
            .filter(|(full, _)| *full != name)
            .collect();
        let ctx = MenuCtx {
            head: self
                .data
                .head_branch
                .clone()
                .unwrap_or_else(|| "HEAD".to_string()),
            detached: self.data.head_branch.is_none(),
            selected: 1,
            merge_commit: self.node(commit).is_some_and(|n| n.parents.len() > 1),
            palette: PaletteContext {
                selected_commit: true,
                ..palette
            },
        };
        let items = super::pill_menu::build_pill(&ctx, &target, ref_items, others);
        let back_to = self.focus.clone();
        self.show_menu(name, items, at, back_to, window, cx);
        // On a commit other than the selection, the commit rows act on the pill's commit.
        if self.selected_commit() != Some(commit) {
            let log = cx.entity().downgrade();
            if let Some(menu) = self.menu.clone() {
                menu.update(cx, |m, _| m.set_acting(log, commit));
            }
        }
    }

    /// The menu of the WIP row (whole-tree actions) or of a stash row (the stash's own rows): what a right
    /// click or the menu key on a row that is no commit opens.
    fn open_non_commit_menu(
        &mut self,
        row: usize,
        at: Point<Pixels>,
        palette: PaletteContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctx = |palette: PaletteContext| MenuCtx {
            head: self
                .data
                .head_branch
                .clone()
                .unwrap_or_else(|| "HEAD".to_string()),
            detached: self.data.head_branch.is_none(),
            selected: 1,
            merge_commit: false,
            palette,
        };
        let (title, items) = match self.data.key_at(row) {
            Some(super::data::RowKey::Wip) => (
                msg::input::WIP_MENU_TITLE.get().to_string(),
                super::menu_items::build_wip(&ctx(PaletteContext {
                    has_wip: self.data.dirty(),
                    ..palette
                })),
            ),
            Some(super::data::RowKey::Stash(..)) => {
                let Some(super::Selection::Stash(stash)) = self.data.selection_at(row) else {
                    return;
                };
                let target = crate::ref_target::RefTarget::Stash(stash.id.0);
                let snap = self.menu_snapshot();
                let rows = crate::ref_menu::items_for(
                    &target,
                    &snap,
                    crate::ref_menu::MenuFacts {
                        hidden: false,
                        solo: false,
                    },
                );
                (target.name(), super::menu_items::ref_rows(rows, &target))
            }
            _ => return self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx),
        };
        let back_to = self.focus.clone();
        self.show_menu(title, items, at, back_to, window, cx);
    }

    /// One submenu per ref on `commit` (in the Ref column's order), holding that ref's own rows.
    /// The refs, the loaded history and the fast-forward policy: what the ref rows of a menu decide from.
    fn menu_snapshot(&self) -> crate::daemon::refs_ops::Snapshot {
        let snap = crate::daemon::refs_ops::Snapshot::new(
            self.data.refs.as_ref().clone(),
            self.data.stashes.as_ref().clone(),
        );
        let snap = if self.data.refs.is_empty() {
            snap
        } else {
            snap.with_remotes(self.remotes.clone())
        };
        snap.with_history(
            self.graph(),
            gitpoulpi_link::commit_settings::CommitSettings::load(
                &self.backend.repo_root(),
                &Default::default(),
            )
            .merge_ff,
        )
    }

    fn ref_submenus(&self, commit: Oid) -> Vec<(String, Vec<super::menu_items::Item>)> {
        let Some(at) = self.data.refs_by_commit.get(&commit) else {
            return Vec::new();
        };
        let snap = self.menu_snapshot();
        super::pills::pills_for(&self.data.refs, at)
            .iter()
            .map(|pill| {
                let target = super::ref_menu::target_of(pill);
                let name = target.name();
                let facts = crate::ref_menu::MenuFacts {
                    hidden: gitpoulpi_app::refs_tree::hidden_in_graph(
                        &self.hidden,
                        &name,
                        matches!(pill.kind, super::pills::PillKind::Remote),
                    ),
                    solo: self.solo.contains(&name),
                };
                let rows = super::menu_items::ref_rows(
                    crate::ref_menu::items_for(&target, &snap, facts),
                    &target,
                );
                (pill.full.clone(), rows)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_echo_is_one_short_line() {
        assert_eq!(preview("short"), "short");
        assert!(preview("first\nsecond").ends_with('\u{2026}'));
        assert!(preview(&"x".repeat(100)).chars().count() <= 41);
    }
}
