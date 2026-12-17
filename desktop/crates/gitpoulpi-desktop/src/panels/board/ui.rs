//! The board's popups: the column and filter choosers (the shared searchable list), the column labels form,
//! and the card menu (a right click, `.`, `e`).

use std::rc::Rc;

use gitpoulpi_app::palette::vocab::board::BoardCmd;
use gitpoulpi_hosting::board as rules;
use gitpoulpi_i18n::msg::board as msg;
use gpui_kit::{App, Context, FocusHandle, Pixels, Point, Window};

use super::model::FilterKind;
use super::{BoardView, CardMenu, MenuCmd, MenuRow};
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};
use crate::form_dialog::{self, Field, FormSpec};

fn row(label: String, run: impl Fn(&mut Window, &mut App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: "".into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(run),
    }
}

impl BoardView {
    /// "Move card to...": the columns, the card's own marked.
    pub(super) fn pick_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self.model.sel_number else {
            return;
        };
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = (0..self.model.columns.len())
            .map(|i| {
                let mark = if i == self.model.sel_col {
                    "  \u{2713}"
                } else {
                    ""
                };
                let me = me.clone();
                row(
                    format!("{}{mark}", self.model.column_title(i)),
                    move |_, cx| {
                        let _ = me.update(cx, |this, cx| this.move_card(number, i, cx));
                    },
                )
            })
            .collect();
        let title = msg::MENU_MOVE.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    /// A filter dropdown: "All ..." first, then the values the cards carry.
    pub(super) fn pick_filter(
        &mut self,
        kind: FilterKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let values = match kind {
            FilterKind::Assignee => self.model.choices.assignees.clone(),
            FilterKind::Label => self.model.choices.labels.clone(),
            FilterKind::Milestone => self.model.choices.milestones.clone(),
        };
        let current = match kind {
            FilterKind::Assignee => self.model.filter.assignee.clone(),
            FilterKind::Label => self.model.filter.label.clone(),
            FilterKind::Milestone => self.model.filter.milestone.clone(),
        };
        let me = cx.entity().downgrade();
        let mut rows = Vec::new();
        {
            let me = me.clone();
            rows.push(row(kind.placeholder().to_string(), move |_, cx| {
                let _ = me.update(cx, |this, cx| this.apply_filter(kind, None, cx));
            }));
        }
        for v in values {
            let me = me.clone();
            let mark = if current.as_deref() == Some(v.as_str()) {
                "  \u{2713}"
            } else {
                ""
            };
            let value = v.clone();
            rows.push(row(format!("{v}{mark}"), move |_, cx| {
                let value = value.clone();
                let _ = me.update(cx, |this, cx| this.apply_filter(kind, Some(value), cx));
            }));
        }
        let title = kind.placeholder();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    pub fn apply_filter(
        &mut self,
        kind: FilterKind,
        value: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.model.set_filter(kind, value);
        self.sync_scrolls();
        cx.notify();
    }

    /// "Set Column Labels": the ordered, comma-separated labels that are the columns of a host board.
    pub(super) fn columns_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let proposal = if self.target.labels.is_empty() {
            rules::status_like_labels(&self.model.choices.labels)
        } else {
            Vec::new()
        };
        let mut intro = vec![msg::COLUMNS_ABOUT.get().to_string()];
        if !proposal.is_empty() {
            intro.push(msg::columns_proposal(proposal.join(", ")));
        }
        let spec = FormSpec {
            title: msg::COLUMNS_TITLE.get().to_string(),
            intro,
            fields: vec![Field::text(
                msg::COLUMNS_TITLE.get(),
                msg::COLUMNS_PLACEHOLDER,
                &self.target.labels.join(", "),
            )],
            submit: msg::COLUMNS_SAVE.get().to_string(),
            cancel: msg::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |values, _, cx| {
                let labels = rules::parse_label_list(values.text(0));
                let _ = me.update(cx, |this, cx| this.save_column_labels(labels, cx));
            },
        );
    }

    // -- the card menu ----------------------------------------------------------------------------------------

    /// The rows of the menu: the whole card menu, or only the metadata edits.
    fn menu_rows(&self, edit_only: bool) -> Vec<MenuRow> {
        let avail = self.avail();
        let cmd = |label: String, c: BoardCmd| MenuRow {
            label,
            cmd: Some(MenuCmd::Board(c)),
            why: None,
        };
        let gated = |label: String, c: BoardCmd| match c.unavailable(Some(avail)) {
            Some(why) => MenuRow {
                label,
                cmd: None,
                why: Some(why.to_string()),
            },
            None => cmd(label, c),
        };
        // The terminal UI's order (`board_view/input.rs`): Open, the metadata edits, Move to, Copy.
        let mut rows = Vec::new();
        if !edit_only {
            rows.push(gated(msg::MENU_OPEN.get().to_string(), BoardCmd::OpenCard));
        }
        if self.can_edit_meta() {
            let kind = self.target.seed.integration.kind;
            for (field, c) in [
                (crate::meta::MetaField::Assignees, BoardCmd::EditAssignees),
                (crate::meta::MetaField::Labels, BoardCmd::EditLabels),
                (crate::meta::MetaField::Milestone, BoardCmd::SetMilestone),
            ] {
                if crate::meta::supports_field(kind, field) {
                    rows.push(gated(field.menu_label().to_string(), c));
                }
            }
        }
        if !edit_only {
            rows.push(gated(msg::MENU_MOVE.get().to_string(), BoardCmd::MoveTo));
            rows.push(MenuRow {
                label: msg::MENU_COPY.get().to_string(),
                cmd: Some(MenuCmd::Copy),
                why: None,
            });
        }
        rows
    }

    /// Opens the card menu at `at` (the selected card's corner for the keyboard).
    pub fn open_menu(
        &mut self,
        edit_only: bool,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.selected_issue().is_none() {
            return self.say_off(msg::WHY_NO_CARD.get().to_string(), cx);
        }
        let rows = self.menu_rows(edit_only);
        if rows.is_empty() {
            return self.say_off(msg::WHY_NO_META.get().to_string(), cx);
        }
        let selected = rows.iter().position(|r| r.cmd.is_some()).unwrap_or(0);
        let focus: FocusHandle = cx.focus_handle();
        let at = at.unwrap_or_else(|| Point::new(crate::zoom::zpx(260.0), crate::zoom::zpx(140.0)));
        self.menu = Some(CardMenu {
            rows,
            selected,
            at,
            focus: focus.clone(),
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn say_off(&mut self, text: String, cx: &mut Context<Self>) {
        self.say(text, cx);
    }

    pub fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub fn menu_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let n = menu.rows.len() as isize;
        let mut i = menu.selected as isize;
        for _ in 0..n {
            i = (i + delta).rem_euclid(n);
            if menu.rows[i as usize].cmd.is_some() {
                menu.selected = i as usize;
                break;
            }
        }
        cx.notify();
    }

    /// Runs the `ix`th row of the open menu (Enter, a click); a dimmed row says why.
    pub fn run_menu_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_ref() else {
            return;
        };
        let Some(row) = menu.rows.get(ix).cloned() else {
            return;
        };
        self.close_menu(window, cx);
        match row.cmd {
            Some(MenuCmd::Board(c)) => self.run_cmd(c, window, cx),
            Some(MenuCmd::Copy) => self.copy_reference(cx),
            None => {
                if let Some(why) = row.why {
                    self.say(why, cx);
                }
            }
        }
    }
}
