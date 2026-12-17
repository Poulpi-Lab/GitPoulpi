//! The merge view's commands: picks, navigation between conflicts and panes, undo, reset, and the one
//! place every surface's action lands ([`MergePanel::run_cmd`]).

use gitpoulpi_app::highlight::Highlight;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::merge_view::mode::Mode;
use gitpoulpi_app::merge_view::model::{Hint, MergeModel};
use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_core::domain::{ConflictResolution, ConflictSide};
use gitpoulpi_i18n::msg::merge as tr;
use gpui_kit::{Context, Window};

use super::rows::slot;
use super::{MergeEvent, MergePanel, Step, Strip, Then, DEFAULT_OUT_PCT, H_STEP};
use crate::dialogs::{self, Spec};

impl MergePanel {
    // -- picks ---------------------------------------------------------------------------------------

    pub(super) fn pick(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut MergeModel) -> bool) {
        if self.card.is_some() {
            return;
        }
        if self.model.is_outside() {
            return self.say(tr::MSG_PICKS_OFF.get(), cx);
        }
        if self.model.conflict_count() == 0 {
            return;
        }
        if f(&mut self.model) {
            if let Some(Hint::ReplacedEdit) = self.model.take_hint() {
                let key = gitpoulpi_app::keymap::current().shown(Action::MergeUndo);
                self.note = Some(tr::replaced_edit(key));
            } else {
                self.note = None;
            }
            self.output_changed();
            self.surface.follow = false;
            if let Some((first, _)) = self.model.region_lines(self.model.current()) {
                self.surface.top = first.saturating_sub(1);
            }
        }
        cx.notify();
    }

    /// A click on a conflict line's gutter: picks or drops the line.
    pub fn toggle_line_at(
        &mut self,
        c: usize,
        side: ConflictSide,
        k: usize,
        cx: &mut Context<Self>,
    ) {
        self.model_go_to(c);
        self.pick(cx, |m| m.toggle_line(c, side, k));
    }

    pub(super) fn pane_order(&self, narrow: bool) -> Vec<MergePane> {
        if narrow {
            return vec![
                MergePane::A,
                MergePane::B,
                MergePane::Base,
                MergePane::Output,
            ];
        }
        let mut order = vec![MergePane::A];
        if self.show_base {
            order.push(MergePane::Base);
        }
        order.push(MergePane::B);
        order.push(MergePane::Output);
        order
    }

    pub(super) fn narrow(&self) -> bool {
        self.mode() == Mode::Narrow
    }

    /// The layout the panel's size takes, in the terminal UI's cells (`merge.side_by_side_min_width`
    /// sets where A | B go side by side); `Wide` before the first layout.
    pub(super) fn mode(&self) -> Mode {
        let size = self.bounds.get().size;
        let (w, h) = (size.width.as_f32(), size.height.as_f32());
        if w <= 0.0 || h <= 0.0 {
            return Mode::Wide;
        }
        let cols = crate::settings::layout::cells_in(w).min(usize::from(u16::MAX)) as u16;
        let rows = (h / crate::zoom::scale(crate::panels::editor::surface::LINE_H)) as u16;
        gitpoulpi_app::merge_view::mode::choose(cols, rows, super::side_by_side_min())
    }

    pub fn focus_pane_now(&mut self, pane: MergePane, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_pane = pane;
        if let Some(side) = pane.side() {
            self.tab = side;
            self.cursor = 0;
            self.sides_focus.focus(window, cx);
        } else {
            self.surface.focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn goto_pane(
        &mut self,
        pane: MergePane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if pane == MergePane::Base && !self.narrow() && !self.show_base {
            self.show_base = true;
        }
        self.focus_pane_now(pane, window, cx);
        self.reveal_current();
        if pane == MergePane::Output {
            self.run_cmd(MergeCmd::EditInOutput, window, cx);
        }
    }

    pub(super) fn step_pane(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.pane_order(self.narrow());
        let i = order
            .iter()
            .position(|p| *p == self.focus_pane)
            .unwrap_or(0);
        let next = if forward { i + 1 } else { i.saturating_sub(1) };
        if let Some(&pane) = order.get(next).filter(|p| **p != self.focus_pane) {
            self.goto_pane(pane, window, cx);
        }
    }

    pub(super) fn cycle_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let order = self.pane_order(self.narrow());
        let n = order.len();
        let i = order
            .iter()
            .position(|p| *p == self.focus_pane)
            .unwrap_or(0);
        let next = if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        };
        self.focus_pane_now(order[next], window, cx);
    }

    // -- the commands --------------------------------------------------------------------------------

    /// The one place every surface's action lands: a key, a button, a menu row and a palette entry.
    pub fn run_cmd(&mut self, cmd: MergeCmd, window: &mut Window, cx: &mut Context<Self>) {
        // The one-time note (a pick that replaced a typed edit, the AI's) lasts until the next key, as
        // in the terminal UI.
        self.note = None;
        let c = self.model.current();
        // A vim count is spent by the command that follows it: `3n` goes three conflicts on.
        let count = self.take_count();
        match cmd {
            MergeCmd::NextConflict | MergeCmd::PrevConflict => {
                let forward = cmd == MergeCmd::NextConflict;
                let mut moved = None;
                for _ in 0..count {
                    moved = if forward {
                        self.model.next_conflict()
                    } else {
                        self.model.prev_conflict()
                    };
                }
                if moved.is_some() {
                    self.cursor = 0;
                    self.reveal_current();
                }
            }
            MergeCmd::NextFile => self.leave(Then::File(Step::Next), window, cx),
            MergeCmd::PrevFile => self.leave(Then::File(Step::Prev), window, cx),
            MergeCmd::ChunkA => self.pick(cx, |m| m.toggle_chunk(c, ConflictSide::Ours)),
            MergeCmd::ChunkB => self.pick(cx, |m| m.toggle_chunk(c, ConflictSide::Theirs)),
            MergeCmd::TakeA => self.pick(cx, |m| m.take_a(c)),
            MergeCmd::TakeB => self.pick(cx, |m| m.take_b(c)),
            MergeCmd::TakeBoth => self.pick(cx, |m| m.take_a_then_b(c)),
            MergeCmd::TakeBothReversed => self.pick(cx, |m| m.take_b_then_a(c)),
            MergeCmd::TakeBase => self.pick(cx, |m| m.take_base(c)),
            MergeCmd::Clear => self.pick(cx, |m| m.clear(c)),
            MergeCmd::Unpick => {
                let before = self.model.status(c);
                self.pick(cx, |m| m.unpick(c));
                if before != self.model.status(c) {
                    self.say(tr::MSG_UNPICKED.get(), cx);
                }
            }
            MergeCmd::SwapOrder => self.pick(cx, |m| m.swap_order(c)),
            MergeCmd::TakeAllA => self.pick(cx, |m| m.take_all_a()),
            MergeCmd::TakeAllB => self.pick(cx, |m| m.take_all_b()),
            MergeCmd::ToggleBase => {
                self.show_base = !self.show_base;
                if !self.show_base && self.focus_pane == MergePane::Base {
                    self.focus_pane_now(MergePane::A, window, cx);
                }
                if !self.show_base && self.tab == ConflictSide::Base {
                    self.tab = ConflictSide::Ours;
                }
            }
            MergeCmd::ToggleFullFile => self.full_file = !self.full_file,
            MergeCmd::Undo => self.undo_model(cx),
            MergeCmd::Redo => self.redo_model(cx),
            MergeCmd::Save => self.save(false, window, cx),
            MergeCmd::SaveResolve => self.save(true, window, cx),
            MergeCmd::Reset => self.reset(window, cx),
            MergeCmd::CycleHeight => {
                self.out_pct = match self.out_pct {
                    40 => 65,
                    65 => 25,
                    _ => DEFAULT_OUT_PCT,
                }
            }
            MergeCmd::WidenCurrent => self.widen(ConflictSide::Ours),
            MergeCmd::WidenIncoming => self.widen(ConflictSide::Theirs),
            MergeCmd::ResetPaneSizes => {
                self.weights = [1.0; 3];
                self.out_pct = DEFAULT_OUT_PCT;
                self.say(tr::MSG_PANES_RESET.get(), cx);
            }
            MergeCmd::Close => self.leave(Then::Close, window, cx),
            MergeCmd::FocusNext => self.cycle_focus(true, window, cx),
            MergeCmd::FocusPrev => self.cycle_focus(false, window, cx),
            MergeCmd::FocusPane(pane) => self.goto_pane(pane, window, cx),
            MergeCmd::PaneLeft => self.step_pane(false, window, cx),
            MergeCmd::PaneRight => self.step_pane(true, window, cx),
            MergeCmd::EditInOutput => {
                self.focus_pane_now(MergePane::Output, window, cx);
                if let Some((first, _)) = self.model.region_lines(c) {
                    let at = self.model.output().offset_at(first, 0);
                    self.model.output_for_caret().set_cursor(at, false);
                    self.surface.top = first.saturating_sub(1);
                    self.surface.follow = false;
                }
            }
            MergeCmd::ContinueFromDisk => match self.strip.take() {
                Some(Strip::EditedOutside { disk: Some(text) }) => {
                    let model = MergeModel::from_disk(self.merge.as_ref().clone(), &text);
                    self.replace_model(model);
                    self.say(tr::MSG_LOADED_DISK.get(), cx);
                }
                other => self.strip = other,
            },
            MergeCmd::StartOver => {
                if matches!(self.strip, Some(Strip::EditedOutside { .. })) {
                    self.strip = None;
                }
            }
            MergeCmd::Unresolve => cx.emit(MergeEvent::Unresolve),
            MergeCmd::Reload => cx.emit(MergeEvent::Reload),
            MergeCmd::UseFileA => self.whole(ConflictResolution::TakeSide(ConflictSide::Ours), cx),
            MergeCmd::UseFileB => {
                self.whole(ConflictResolution::TakeSide(ConflictSide::Theirs), cx)
            }
            MergeCmd::UseFileBase => {
                self.whole(ConflictResolution::TakeSide(ConflictSide::Base), cx)
            }
            MergeCmd::Keep => match self.card.as_ref().and_then(|c| c.keep) {
                Some(side) => self.whole(ConflictResolution::TakeSide(side), cx),
                None => self.say(tr::REASON_NOT_CARD.get(), cx),
            },
            MergeCmd::Delete => self.whole(ConflictResolution::Delete, cx),
            MergeCmd::ExternalTool => cx.emit(MergeEvent::ExternalTool),
            MergeCmd::TogglePanes => cx.emit(MergeEvent::TogglePanes),
            MergeCmd::ScrollLeft => self.h_scroll = self.h_scroll.saturating_sub(H_STEP),
            MergeCmd::ScrollRight => self.h_scroll += H_STEP,
            MergeCmd::AiSuggest => cx.emit(MergeEvent::AiSuggest),
        }
        cx.notify();
    }

    pub(super) fn widen(&mut self, side: ConflictSide) {
        let s = slot(side);
        self.weights[s] = (self.weights[s] + 0.25).min(3.0);
    }

    pub(super) fn undo_model(&mut self, cx: &mut Context<Self>) {
        if self.model.undo() {
            self.model.follow_caret();
            self.output_changed();
            self.surface.follow = true;
            self.note = None;
        } else {
            self.say(tr::MSG_NOTHING_UNDO.get(), cx);
        }
        cx.notify();
    }

    pub(super) fn redo_model(&mut self, cx: &mut Context<Self>) {
        if self.model.redo() {
            self.model.follow_caret();
            self.output_changed();
            self.surface.follow = true;
            self.note = None;
        } else {
            self.say(tr::MSG_NOTHING_REDO.get(), cx);
        }
        cx.notify();
    }

    /// Swaps in a new model (the file on disk was loaded, or the view restarts) and keeps the screen state.
    pub fn replace_model(&mut self, model: MergeModel) {
        self.model = model;
        self.hl_out = self.hl_out.take().map(|_| {
            Highlight::for_file(
                &self.path,
                self.model.output().line(0),
                crate::theme::syntax::theme_source,
            )
        });
        self.cursor = 0;
        self.reveal_current();
    }

    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.is_outside() {
            return self.say(tr::MSG_PICKS_OFF.get(), cx);
        }
        if !self.model.has_manual_edits() {
            return self.reset_now(cx);
        }
        // Typed text would be thrown away: ask first.
        let me = cx.weak_entity();
        dialogs::open_buttons(
            window,
            cx,
            Spec {
                title: tr::RESET_CONFIRM_TITLE.get().to_string(),
                lines: vec![tr::RESET_CONFIRM_TEXT.get().to_string()],
                choices: vec![
                    super::save::keyed(
                        tr::RESET_CONFIRM_BUTTON.get(),
                        gitpoulpi_app::keymap::Action::EditorPromptSave,
                        true,
                    ),
                    super::save::cancel(),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            0,
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| {
                        this.reset_now(cx);
                        cx.notify();
                    });
                }
            },
            || {},
        );
    }

    pub(super) fn reset_now(&mut self, cx: &mut Context<Self>) {
        if self.model.reset() {
            self.cursor = 0;
            self.output_changed();
            self.reveal_current();
            self.say(tr::MSG_RESET.get(), cx);
        }
    }
}
