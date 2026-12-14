//! Drawing the Radar and its keyboard and mouse, laid out like the terminal UI's `radar/render.rs`: the title
//! with its Back and Refresh buttons, the four comboboxes (Scope, View, Show, Profile) with their labels, the
//! filter line with the two checkboxes, the status line, the column titles, the grouped list, the footer.
//! Columns sit at the cells `geo::Geo` gives them (the same arithmetic as the terminal's), a cell being
//! `CELL_PX` pixels. Every click is the twin of a key and of a palette command (`RadarView::command`,
//! `RadarView::act`).

use crate::zoom::{scale, zpx};
use gitpoulpi_app::palette::vocab::radar::{Act, ColumnCmd, RadarCommand};
use gitpoulpi_hosting::ChecksState;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::age_label;
use gitpoulpi_link::radar::item_rules::{self, Slot};
use gitpoulpi_link::radar::model::{iso_to_unix, Heading, Item, ItemKind, Row};
use gpui_kit::component::{input::Input, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    anchored, deferred, div, px, Anchor, AnyElement, App, Context, Div, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::columns::{Col, CELL_PX};
use super::combo::{Combo, Outcome as ComboOutcome, Target};
use super::geo::{self, display_width, Geo, Measured};
use super::labels::{act_label, heading_title, row_title, status_words};
use super::menu::Entry;
use super::{NavSpot, Pick, RadarEvent, RadarView, CONTEXT};
use crate::theme::Skin;

/// The height of one line of the Radar (a terminal row).
const ROW_H: f32 = 26.0;
/// Rows above the list (title, blank, combos, filter, status, column titles) and below it (the footer).
const CHROME_ROWS: f32 = 7.0;

const STAR: &str = "\u{2605}";
const MORE: &str = "\u{22EE}";
const PR_ICON: &str = "\u{21C4}";
const ISSUE_ICON: &str = "\u{25CF}";
const WIP_ICON: &str = "\u{270E}";

/// `n` cells in pixels.
fn cell(n: f32) -> Pixels {
    zpx(CELL_PX * n)
}

/// Where cell `x` starts, snapped to a device pixel (`zoom::snap`): every column edge, the cells' sides,
/// the titles' separators and the lit line down the list, derive from it, so at a fractional display
/// scale they meet the same device pixel instead of each being rounded on its own.
fn edge(x: f32) -> f32 {
    crate::zoom::snap(f32::from(cell(x)))
}

/// A line of the Radar: `ROW_H` high, its children placed by cell.
/// Cells the footer leaves at its right end for the Activity button.
const ACTIVITY_CELLS: f32 = 10.0;

/// The boundaries that can be dragged, at their cell: after the repository, the branches and the number,
/// before the author and the age.
fn column_edges(m: &Measured) -> Vec<(Col, f32)> {
    let g = &m.geo;
    let mut edges: Vec<(Col, f32)> = vec![(Col::Repo, (g.repo_x as usize + g.chip_w) as f32 + 0.5)];
    if let Some((x, w)) = g.branch {
        edges.push((Col::Branches, (x as usize + w) as f32 + 0.5));
    }
    if let Some(x) = g.label_x {
        edges.push((Col::Num, (x as usize + g.num_w) as f32 + 0.5));
    }
    if let Some((x, _)) = g.author {
        edges.push((Col::Author, x as f32 - 0.5));
    }
    if let Some((x, _)) = g.age {
        edges.push((Col::Age, x as f32 - 0.5));
    }
    edges
}

fn line() -> Div {
    div().relative().flex_none().w_full().h(zpx(ROW_H))
}

/// A child of a line at cell `x`, `w` cells wide, its content vertically centred.
fn at(x: f32, w: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .h(zpx(ROW_H))
        .left(px(edge(x)))
        .w(px(edge(x + w) - edge(x)))
        .flex()
        .items_center()
}

impl RadarView {
    /// What a click on a column title picks (the keyboard's `C`).
    #[allow(clippy::too_many_arguments)]
    fn title_button(
        &self,
        id: &'static str,
        text: String,
        x: f32,
        w: f32,
        cmd: RadarCommand,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (bg, hover, fg) = (skin.button, skin.button_hover, skin.on_button);
        let spot = if cmd == RadarCommand::Back {
            NavSpot::Back
        } else {
            NavSpot::Refresh
        };
        at(x, w)
            .id(id)
            .debug_selector(move || id.to_string())
            .justify_center()
            .bg(bg)
            .text_color(fg)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(SharedString::from(text))
            .children(self.badge(spot, skin, cx))
            .on_click(cx.listener(move |this, _, window, cx| this.command(cmd, window, cx)))
            .into_any_element()
    }

    /// The title line: the title at the left, Back and Refresh at the right when the window is wide enough.
    fn title_line(&self, width: f32, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let back = format!(" {} ", msg::radar::BTN_BACK.get());
        let refresh = format!(" {} ", msg::radar::BTN_REFRESH.get());
        let (back_w, refresh_w) = (display_width(&back) as f32, display_width(&refresh) as f32);
        let mut row = line().child(
            at(1.0, (width - 2.0).max(0.0))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .child(msg::radar::TITLE.get()),
        );
        if Self::title_buttons_fit(width) {
            let back_x = width - back_w - 1.0;
            let refresh_x = back_x - refresh_w - 1.0;
            row = row
                .child(self.title_button(
                    "radar-refresh",
                    refresh,
                    refresh_x,
                    refresh_w,
                    RadarCommand::Refresh,
                    skin,
                    cx,
                ))
                .child(self.title_button(
                    "radar-back",
                    back,
                    back_x,
                    back_w,
                    RadarCommand::Back,
                    skin,
                    cx,
                ));
        }
        row.into_any_element()
    }

    /// One combobox field: its current choice and a chevron, the list hanging under it while it is open.
    fn combo_field(
        &self,
        id: &'static str,
        which: Pick,
        x: f32,
        w: f32,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target = match which {
            Pick::Scope => Target::Scope,
            Pick::View => Target::View,
            Pick::Who => Target::Who,
            Pick::Profile => Target::Profile,
        };
        let open = self.combo.as_ref().is_some_and(|c| c.target == target);
        let (muted, accent, hover, input_bg) = (skin.muted, skin.accent, skin.hover, skin.input_bg);
        let mut field = at(x, w)
            .id(id)
            .debug_selector(move || id.to_string())
            .bg(input_bg)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .absolute()
                    .left(cell(1.0))
                    .right(cell(3.0))
                    .truncate()
                    .child(SharedString::from(self.current_label(which))),
            )
            .child(
                div()
                    .absolute()
                    .right(cell(2.0))
                    .text_color(if open { accent } else { muted })
                    .child("\u{25BE}"),
            )
            .children(self.badge(
                match which {
                    Pick::Scope => NavSpot::Scope,
                    Pick::View => NavSpot::View,
                    Pick::Who => NavSpot::Who,
                    Pick::Profile => NavSpot::Profile,
                },
                skin,
                cx,
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.combo_recently_closed() {
                    return;
                }
                this.pick(which, window, cx);
            }));
        if open {
            if let Some(combo) = &self.combo {
                field = field.child(self.combo_list(combo, w, ROW_H, skin, cx));
            }
        }
        field.into_any_element()
    }

    /// The list of an open combobox, under its field: a search line above a long list, the current choice
    /// marked, the highlighted row banded.
    fn combo_list(
        &self,
        combo: &Combo,
        field_w: f32,
        field_h: f32,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = cx.weak_entity();
        let m_out = me.clone();
        let row_h = ROW_H - 4.0;
        let widest = combo
            .shown()
            .iter()
            .map(|i| display_width(&combo.rows[*i].label))
            .max()
            .unwrap_or(0) as f32
            + 4.0;
        let width = field_w.max(widest.min(60.0)).max(16.0);
        let mut list = v_flex()
            .id("radar-combo-list")
            .debug_selector(|| "radar-combo-list".into())
            .absolute()
            .top(zpx(field_h))
            .left_0()
            .w(cell(width))
            .occlude()
            .bg(skin.side_bg)
            .border_1()
            .border_color(skin.accent)
            .text_color(skin.text)
            .on_mouse_down_out(move |_, _, cx| {
                let _ = m_out.update(cx, |v, cx| v.close_combo(cx));
            });
        if combo.searchable() {
            let (text, color) = if combo.filter.is_empty() {
                (
                    format!("\u{2315} {}", msg::combo::TYPE_TO_SEARCH.get()),
                    skin.muted,
                )
            } else {
                (format!("\u{2315} {}\u{2588}", combo.filter), skin.text)
            };
            list = list.child(
                div()
                    .debug_selector(|| "radar-combo-search".into())
                    .h(zpx(row_h))
                    .flex_none()
                    .px(cell(0.5))
                    .flex()
                    .items_center()
                    .bg(skin.input_bg)
                    .text_color(color)
                    .child(SharedString::from(text)),
            );
        }
        let shown = combo.shown();
        if shown.is_empty() {
            list = list.child(
                div()
                    .h(zpx(row_h))
                    .px(cell(0.5))
                    .flex()
                    .items_center()
                    .text_color(skin.disabled)
                    .child(msg::combo::NO_MATCH.get()),
            );
        }
        for (n, i) in shown.into_iter().enumerate() {
            let row = &combo.rows[i];
            let mark = if row.current { "\u{2713} " } else { "  " };
            let me = me.clone();
            let (sel, hover) = (skin.selection, skin.hover);
            let highlighted = n == combo.cursor;
            list = list.child(
                div()
                    .id(("radar-combo-row", n))
                    .debug_selector(move || format!("radar-combo-row-{n}"))
                    .h(zpx(row_h))
                    .flex_none()
                    .px(cell(0.5))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .text_color(if row.greyed { skin.disabled } else { skin.text })
                    .when(highlighted, |d| {
                        d.bg(sel).font_weight(gpui_kit::FontWeight::BOLD)
                    })
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(format!("{mark}{}", row.label)))
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| v.combo_click(n, window, cx));
                    }),
            );
        }
        deferred(list).with_priority(3).into_any_element()
    }

    /// The four comboboxes with their labels. A narrow window shrinks them (and, below a readable width,
    /// their labels); none ever vanishes.
    fn combos_line(&self, width: f32, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let labels = [
            msg::radar::LABEL_SCOPE.get(),
            msg::radar::LABEL_VIEW.get(),
            msg::radar::LABEL_SHOW.get(),
            msg::radar::LABEL_PROFILE.get(),
        ]
        .map(|l| format!("{l} "));
        let label_w = labels.clone().map(|l| display_width(&l));
        let ids = [
            ("radar-scope", Pick::Scope),
            ("radar-view", Pick::View),
            ("radar-who", Pick::Who),
            ("radar-profile", Pick::Profile),
        ];
        let mut x = 1usize;
        let right = width as usize;
        let room = right.saturating_sub(x + 1);
        let gaps = 2 * (ids.len() - 1);
        let with_labels = room.saturating_sub(gaps + label_w.iter().sum::<usize>());
        let (shown, total) = if with_labels >= ids.len() * 9 {
            (true, with_labels)
        } else {
            (false, room.saturating_sub(gaps))
        };
        let widths = [32usize, 22, 22, 24].map(|pct| (total * pct / 100).clamp(3, 30));
        let mut row = line();
        for (i, (id, which)) in ids.into_iter().enumerate() {
            if x >= right {
                break;
            }
            if shown {
                row = row.child(
                    at(x as f32, label_w[i] as f32)
                        .text_color(skin.muted)
                        .child(SharedString::from(labels[i].clone())),
                );
                x += label_w[i];
            }
            let w = widths[i].min(right - x);
            row = row.child(self.combo_field(id, which, x as f32, w as f32, skin, cx));
            x += w + 2;
        }
        row.into_any_element()
    }

    /// The `Ctrl+N` badge `spot` wears now, drawn on the part's first cell.
    pub(super) fn badge(&self, spot: NavSpot, skin: &Skin, cx: &App) -> Option<AnyElement> {
        let c = self.badge_of(spot, cx)?;
        Some(crate::commands::nav_badges::chip(c, skin).into_any_element())
    }

    /// Notes which parts this frame draws, for the `Ctrl+N` badges: the title buttons, the check boxes, the
    /// list rows on screen and the first `[Turn on]` button among them.
    fn note_shown(&mut self, width: f32, row_px: f32) {
        let (_, boxes) = self.filter_layout(width);
        let first = (-f32::from(self.scroll.offset().y) / row_px)
            .floor()
            .max(0.0) as usize;
        let end = (first + self.list_rows).min(self.model.rows.len());
        let turn_on_w = display_width(&format!(" {} ", msg::radar::ACT_TURN_ON.get())) as f32;
        let turn_on_row = (first..end)
            .find(|ix| matches!(self.model.rows.get(*ix), Some(Row::Hint(_))))
            .filter(|_| width - 1.0 > turn_on_w + 8.0);
        self.shown = super::badges::Shown {
            title_buttons: Self::title_buttons_fit(width),
            not_cloned: boxes.iter().any(|b| b.2 == RadarCommand::NotCloned),
            drafts: boxes.iter().any(|b| b.2 == RadarCommand::Drafts),
            rows: first..end,
            turn_on_row,
        };
    }

    /// Whether Back and Refresh fit on the title line of a window `width` cells wide.
    fn title_buttons_fit(width: f32) -> bool {
        let back = format!(" {} ", msg::radar::BTN_BACK.get());
        let refresh = format!(" {} ", msg::radar::BTN_REFRESH.get());
        width > display_width(&back) as f32 + display_width(&refresh) as f32 + 24.0
    }

    /// The filter field's width and the account check boxes that fit after it, with their first cells.
    #[allow(clippy::type_complexity)]
    fn filter_layout(&self, width: f32) -> (f32, Vec<(&'static str, String, RadarCommand, f32)>) {
        let boxes: Vec<(&'static str, String, RadarCommand)> = if self.model.active.is_empty() {
            Vec::new()
        } else {
            let mark = |on: bool| if on { "[x]" } else { "[ ]" };
            vec![
                (
                    "radar-not-cloned",
                    format!(
                        "{} {}",
                        mark(self.model.state.show_not_cloned),
                        msg::radar::NOT_CLONED.get()
                    ),
                    RadarCommand::NotCloned,
                ),
                (
                    "radar-drafts",
                    format!(
                        "{} {}",
                        mark(self.model.state.show_drafts),
                        msg::radar::CHECK_DRAFTS.get()
                    ),
                    RadarCommand::Drafts,
                ),
            ]
        };
        let boxes_w: f32 = boxes
            .iter()
            .map(|(_, t, _)| display_width(t) as f32 + 2.0)
            .sum();
        let fw = (width - 4.0 - boxes_w)
            .min(64.0)
            .max(10f32.min(width - 4.0));
        let mut bx = 3.0 + fw + 2.0;
        let mut placed = Vec::new();
        for (id, text, cmd) in boxes {
            let w = display_width(&text) as f32;
            if bx + w > width {
                break;
            }
            placed.push((id, text, cmd, bx));
            bx += w + 2.0;
        }
        (fw, placed)
    }

    /// The filter line: `/ `, the field, then the two account checkboxes when an account-wide list is asked.
    fn filter_line(&self, width: f32, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (fw, boxes) = self.filter_layout(width);
        let focused = self.input_focused;
        let (muted, accent, hover) = (skin.muted, skin.accent, skin.hover);
        let mut row = line()
            .child(
                at(1.0, 2.0)
                    .text_color(if focused { accent } else { muted })
                    .child("/ "),
            )
            .child(
                at(3.0, fw)
                    .id("radar-filter")
                    .debug_selector(|| "radar-filter".into())
                    .bg(skin.input_bg)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        let key = ev.keystroke.key.as_str();
                        if key == "escape" {
                            // Esc gives the keyboard back to the list and clears what was typed.
                            if !this.input.read(cx).value().is_empty() {
                                this.input
                                    .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                            }
                            this.focus_list(window, cx);
                            cx.stop_propagation();
                        } else if key == "down" {
                            // The list's first row; with nothing listed the filter keeps the keyboard.
                            if let Some(first) = this.model.first_stop() {
                                this.model.selected = first;
                                this.focus_list(window, cx);
                                cx.notify();
                            }
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .size_full()
                            .child(Input::new(&self.input).appearance(false).bordered(false)),
                    )
                    .children(self.badge(NavSpot::Filter, skin, cx)),
            );
        for (id, text, cmd, bx) in boxes {
            let w = display_width(&text) as f32;
            let spot = if cmd == RadarCommand::NotCloned {
                NavSpot::NotCloned
            } else {
                NavSpot::Drafts
            };
            row = row.child(
                at(bx, w)
                    .id(id)
                    .debug_selector(move || id.to_string())
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(text))
                    .children(self.badge(spot, skin, cx))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.command(cmd, window, cx)),
                    ),
            );
        }
        row.into_any_element()
    }

    /// The column titles, at the cells the rows use; a click picks the column, a right click opens its fit
    /// menu, a drag on the boundary after it sizes it, a double click fits it.
    fn titles_line(&self, m: &Measured, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let g = &m.geo;
        let picked = self.col_pick;
        let (muted, accent) = (skin.muted, skin.accent);
        let mut row = line();
        let put = |row: Div, x: f32, w: usize, text: &str, col: Option<Col>| -> Div {
            if w == 0 {
                return row;
            }
            let lit = col.is_some() && picked == col;
            let el = at(x, w as f32 + 1.0)
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(if lit { accent } else { muted })
                .truncate()
                .child(SharedString::from(text.to_string()));
            if let Some(col) = col {
                return row.child(
                    el.id(("radar-col", col as usize))
                        .debug_selector(move || format!("radar-col-{}", col as usize))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.col_pick = Some(col);
                            let text = msg::radar::column_picked(
                                col.name(),
                                this.model.width_of(col) as u64,
                            );
                            this.say(text, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                this.open_header_menu(Some(col), ev.position, cx);
                            }),
                        ),
                );
            }
            row.child(el)
        };
        row = put(
            row,
            g.repo_x as f32,
            g.chip_w,
            msg::radar::COLUMN_REPOSITORY.get(),
            Some(Col::Repo),
        );
        if let Some((x, w)) = g.branch {
            row = put(
                row,
                x as f32,
                w,
                msg::radar::COLUMN_BRANCHES.get(),
                Some(Col::Branches),
            );
        }
        if let Some(x) = g.label_x {
            row = put(row, x as f32, g.num_w, "#", Some(Col::Num));
        }
        row = put(
            row,
            g.title_x as f32,
            g.title_w,
            msg::radar::COLUMN_TITLE.get(),
            None,
        );
        if let Some((x, w)) = g.author {
            row = put(
                row,
                x as f32,
                w,
                msg::radar::COLUMN_AUTHOR.get(),
                Some(Col::Author),
            );
        }
        if let Some((x, w)) = g.age {
            row = put(
                row,
                x as f32,
                w,
                msg::radar::COLUMN_AGE.get(),
                Some(Col::Age),
            );
        }
        if let Some((x, w, _)) = g.actions {
            row = put(row, x as f32, w, msg::radar::COLUMN_ACTIONS.get(), None);
        }
        for (col, x) in column_edges(m) {
            let sizing = self.edge_lit(col);
            let name = format!("radar-divider-{}", col as usize);
            // Its line is on the snapped edge: at rest it starts there, lit it ends there, as the lit line
            // down the list does (`edge_line`).
            let grip = crate::util::splitter::edge_grip(
                name,
                sizing,
                // Drawn at rest, as the terminal UI's `│` between the titles.
                Some(skin.border),
                skin,
            )
            .absolute()
            .top_0()
            .h(zpx(ROW_H))
            .left(px(edge(x) - crate::util::splitter::edge_half()));
            row = row.child(
                grip.on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    let now = if *over {
                        Some(col)
                    } else {
                        this.col_hover.filter(|c| *c != col)
                    };
                    if this.col_hover != now {
                        this.col_hover = now;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                        this.divider_press(col, f32::from(ev.position.x), ev.click_count >= 2, cx);
                        cx.stop_propagation();
                    }),
                ),
            );
        }
        row.id("radar-columns")
            .debug_selector(|| "radar-columns".into())
            .into_any_element()
    }

    /// Whether separator `col` is lit: under the pointer, dragged, or picked for the keyboard (`C`).
    fn edge_lit(&self, col: Col) -> bool {
        self.col_drag.is_some_and(|d| d.0 == col)
            || self.col_pick == Some(col)
            || self.col_hover == Some(col)
    }

    /// The lit separator's accent line down the titles and the whole list (the terminal UI's
    /// `column_resize::paint_grab`); at rest only the titles' tick shows.
    fn edge_line(&self, m: &Measured, skin: &Skin) -> Option<AnyElement> {
        let (col, x) = column_edges(m)
            .into_iter()
            .find(|(col, _)| self.edge_lit(*col))?;
        Some(
            div()
                .debug_selector(move || format!("radar-divider-line-{}", col as usize))
                .absolute()
                .top_0()
                .bottom_0()
                // Ends on the edge, over the last pixels of the cell left of it (and any row band there),
                // drawn after the list: the titles' lit line does the same (`splitter::edge_grip`).
                .left(px(edge(x) - crate::util::splitter::edge_lit_width()))
                .w(px(crate::util::splitter::edge_lit_width()))
                .bg(skin.accent)
                .into_any_element(),
        )
    }

    fn heading_row(
        &self,
        ix: usize,
        heading: Heading,
        count: usize,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = ix == self.model.selected;
        let folded = self.model.folded.contains(&heading);
        let (sel, accent, muted, hover) = (skin.selection, skin.accent, skin.muted, skin.hover);
        let title = heading_title(heading).to_uppercase();
        let title_w = display_width(&title) as f32;
        line()
            .id(("radar-heading", ix))
            .cursor_pointer()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                at(0.0, 3.0)
                    .justify_center()
                    .text_color(accent)
                    .child(if folded { "\u{25B8}" } else { "\u{25BE}" }),
            )
            // The count follows the title's drawn end: a bold capital is wider than a cell, so a count
            // placed by cells would sit on the title's last letters.
            .child(
                at(3.0, title_w + 12.0)
                    .child(
                        div()
                            .debug_selector(move || format!("radar-heading-name-{ix}"))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("radar-heading-count-{ix}"))
                            .ml(cell(2.0))
                            .text_color(muted)
                            .child(SharedString::from(count.to_string())),
                    ),
            )
            .children(self.badge(NavSpot::Heading(ix), skin, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.selected = ix;
                this.model.toggle_fold();
                cx.notify();
            }))
            .into_any_element()
    }

    /// A button of the Actions column: its word or glyph on the button's fill, grayed when a host button
    /// cannot run now; the tooltip says what it does and its key (and why not).
    #[allow(clippy::too_many_arguments)]
    fn action_button(
        &self,
        ix: usize,
        item: &Item,
        b: &item_rules::ActionButton,
        x: f32,
        w: f32,
        icons: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = if b.slot == Slot::Primary && !icons {
            format!(" {} ", b.label)
        } else {
            format!(" {} ", geo::glyph_of(b.slot, b.act == Act::Review))
        };
        let gray = b.slot.is_host() && super::acts::why_not(item, b.act).is_some();
        let (bg, hover, fg, muted) = (skin.button, skin.button_hover, skin.on_button, skin.muted);
        let tip = item_rules::button_tip(b, item);
        let (act, slot) = (b.act, b.slot);
        let slot_ix = slot as usize;
        // Centered in its cell, so a short word sits like the others.
        let used = display_width(&text) as f32;
        let pad = ((w - used).max(0.0) / 2.0).floor();
        at(x + pad, used.min(w))
            .id(("radar-act", ix * 16 + slot_ix))
            .debug_selector(move || format!("radar-act-{ix}-{slot_ix}"))
            .justify_center()
            .when(gray, move |d| d.text_color(muted).bg(bg))
            .when(!gray, move |d| {
                d.bg(bg).text_color(fg).hover(move |d| d.bg(hover))
            })
            .cursor_pointer()
            .whitespace_nowrap()
            .tooltip(move |window, cx| {
                crate::util::tip::guard(
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx),
                    window,
                    cx,
                )
            })
            .child(SharedString::from(text))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.model.selected = ix;
                this.follow = false;
                this.act(act, window, cx);
            }))
            .into_any_element()
    }

    /// A cell of a row whose text may be cut by its column: the full text is its tooltip when it is.
    fn cut_cell(
        &self,
        id: (&'static str, usize),
        x: f32,
        w: usize,
        text: String,
        full: String,
        color: gpui_kit::Hsla,
    ) -> gpui_kit::Stateful<Div> {
        let cut = display_width(&text) > w;
        // The text is cut by cells; a proportional glyph run is a little wider than its cells, so the box
        // takes the gap cell every column keeps after it rather than clip the last character.
        let mut el = at(x, w as f32 + 1.0)
            .id(id)
            .debug_selector(move || format!("{}-{}", id.0, id.1))
            .text_color(color)
            .truncate();
        if cut {
            el = el.tooltip(move |window, cx| {
                crate::util::tip::guard(
                    gpui_kit::component::tooltip::Tooltip::new(full.clone()).build(window, cx),
                    window,
                    cx,
                )
            });
        }
        el.child(SharedString::from(text))
    }

    fn item_row(
        &self,
        ix: usize,
        board_ix: usize,
        item: &Item,
        m: &Measured,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let g: &Geo = &m.geo;
        let selected = ix == self.model.selected && !self.input_focused;
        let (sel, hover, text, muted, accent, warning, success, danger) = (
            skin.selection,
            skin.hover,
            skin.text,
            skin.muted,
            skin.accent,
            skin.warning,
            skin.success,
            skin.danger,
        );
        let pinned = self.model.state.is_pinned(&item.key);
        let now = self.model.now();
        let age = iso_to_unix(&item.updated_at)
            .map(|t| age_label(now, t))
            .unwrap_or_default();
        let title = row_title(item);
        let branches = item.branches_text();
        let full_repo = if item.project.is_empty() {
            item.repo_name.clone()
        } else {
            item.project.clone()
        };
        let (icon, icon_color) = match item.kind {
            ItemKind::Pr => (PR_ICON, if item.draft { muted } else { skin.local }),
            ItemKind::Issue => (ISSUE_ICON, skin.local),
            ItemKind::Wip => (WIP_ICON, warning),
        };
        let repo_color = match item.repo.as_deref() {
            Some(path) => self.repo_color(path, skin),
            None => muted,
        };
        let mut row = line()
            .id(("radar-row", ix))
            .debug_selector(move || format!("radar-row-{ix}"))
            .cursor_pointer()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                at(1.0, 1.0)
                    .id(("radar-pin", ix))
                    .debug_selector(move || format!("radar-pin-{ix}"))
                    .justify_center()
                    .text_color(warning)
                    .hover(move |d| d.text_color(accent))
                    .child(if pinned { STAR } else { " " })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.act(Act::Pin, window, cx);
                    })),
            )
            .child(
                at(3.0, 1.0)
                    .justify_center()
                    .text_color(icon_color)
                    .child(icon),
            )
            .child(self.cut_cell(
                ("radar-repo", ix),
                g.repo_x as f32,
                g.chip_w,
                item.repo_name.clone(),
                full_repo,
                repo_color,
            ));
        if let Some((bx, bw)) = g.branch {
            // A request's `source -> target`; an issue's cell stays empty.
            if let Some((source, target)) = item.branches_parts() {
                let cut = geo::fit_branches(&source, target.as_deref(), bw);
                row = row.child(self.cut_cell(
                    ("radar-branches", ix),
                    bx as f32,
                    bw,
                    cut.trim_end().to_string(),
                    branches.clone(),
                    muted,
                ));
            }
        }
        if let Some(lx) = g.label_x {
            let label_area = g.num_w - g.status_w;
            row = row.child(self.cut_cell(
                ("radar-num", ix),
                lx as f32,
                label_area,
                item.label.clone(),
                item.label.clone(),
                muted,
            ));
            if g.status_w > 0 && geo::has_status(item) {
                let x = lx as f32 + label_area as f32 + 1.0;
                let (glyph, color) = match item.checks {
                    Some(ChecksState::Passing) => ("\u{2713}", success),
                    Some(ChecksState::Failing) => ("\u{2717}", danger),
                    Some(ChecksState::Pending) => ("\u{25CF}", warning),
                    None => (" ", muted),
                };
                let tip = status_words(item).join("\n");
                row = row.child(
                    at(x, 2.0)
                        .id(("radar-status", ix))
                        .debug_selector(move || format!("radar-status-{ix}"))
                        .tooltip(move |window, cx| {
                            crate::util::tip::guard(
                                gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                    .build(window, cx),
                                window,
                                cx,
                            )
                        })
                        .child(div().text_color(color).child(glyph))
                        .when(item.has_conflicts == Some(true), |d| {
                            d.child(
                                div()
                                    .text_color(danger)
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .child("!"),
                            )
                        }),
                );
            }
        }
        // The title, and the labels after it when there is room.
        let shown = display_width(&title).min(g.title_w);
        let cut_title =
            display_width(&title) > g.title_w || (g.branch.is_none() && !branches.is_empty());
        let full_title = if branches.is_empty() {
            title.clone()
        } else {
            format!("{title} ({branches})")
        };
        let mut title_el = at(g.title_x as f32, shown as f32)
            .id(("radar-title", ix))
            .debug_selector(move || format!("radar-title-{ix}"))
            .text_color(text)
            .truncate();
        if cut_title {
            title_el = title_el.tooltip(move |window, cx| {
                crate::util::tip::guard(
                    gpui_kit::component::tooltip::Tooltip::new(full_title.clone())
                        .build(window, cx),
                    window,
                    cx,
                )
            });
        }
        row = row.child(title_el.child(SharedString::from(title.clone())));
        if !item.labels.is_empty() {
            let left = g.title_w.saturating_sub(shown + 2);
            if left > 6 {
                let labels = item.labels.join(" \u{00B7} ");
                row = row.child(self.cut_cell(
                    ("radar-labels", ix),
                    (g.title_x as usize + shown + 2) as f32,
                    left,
                    labels.clone(),
                    labels,
                    muted,
                ));
            }
        }
        if let Some((tx, w)) = g.state {
            row = row.child(
                at(tx as f32, w as f32)
                    .text_color(warning)
                    .child(SharedString::from(geo::state_chip(item))),
            );
        }
        if let Some((tx, w)) = g.author {
            row = row.child(self.cut_cell(
                ("radar-author", ix),
                tx as f32,
                w,
                item.author.clone(),
                item.author.clone(),
                muted,
            ));
        }
        if let Some((tx, w)) = g.age {
            row = row.child(self.cut_cell(
                ("radar-age", ix),
                tx as f32,
                w,
                age,
                item.updated_at.clone(),
                muted,
            ));
        }
        if let Some((ax, _, icons)) = g.actions {
            let mine = item_rules::action_buttons(item);
            let mut x = ax as f32;
            for slot in g.spec.slots() {
                let w = g.spec.slot_width(slot, icons) as f32;
                if let Some(b) = mine.iter().find(|b| b.slot == slot) {
                    row = row.child(self.action_button(ix, item, b, x, w, icons, skin, cx));
                }
                x += w + 1.0;
            }
        }
        row = row.child(
            at(g.edge as f32 - 0.5, 2.0)
                .id(("radar-menu-btn", ix))
                .debug_selector(move || format!("radar-menu-btn-{ix}"))
                .justify_center()
                .text_color(muted)
                .cursor_pointer()
                .hover(move |d| d.text_color(accent))
                .child(MORE)
                .on_click(cx.listener(move |this, ev: &gpui_kit::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.model.selected = ix;
                    this.open_menu(ev.position(), cx);
                })),
        );
        // The snooze durations hang under the row when it asked (`z`).
        if let Some(combo) = self
            .combo
            .as_ref()
            .filter(|c| c.target == Target::Snooze(board_ix))
        {
            row = row.child(at(4.0, 22.0).child(self.combo_list(combo, 22.0, ROW_H, skin, cx)));
        }
        row.on_click(
            cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                this.model.selected = ix;
                this.follow = false;
                this.menu = None;
                if ev.click_count() >= 2 {
                    this.activate(window, cx);
                }
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                this.model.selected = ix;
                this.open_menu(ev.position, cx);
            }),
        )
        .into_any_element()
    }

    fn note_row(&self, ix: usize, note: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(n) = self.model.notes.get(note).cloned() else {
            return div().into_any_element();
        };
        let width = self.cells_wide;
        let (sel, hover, warning) = (skin.selection, skin.hover, skin.warning);
        let color = self.repo_color(&n.path, skin);
        let name_w = 18.0f32;
        let mut right = width - 1.0;
        let mut row = line()
            .id(("radar-note", ix))
            .cursor_pointer()
            .when(ix == self.model.selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                at(3.0, name_w)
                    .text_color(color)
                    .truncate()
                    .child(SharedString::from(n.name.clone())),
            );
        if let Some((act, _)) = &n.act {
            let label = format!(" {} ", act_label(*act));
            let w = display_width(&label) as f32;
            if right > 3.0 + name_w + w + 4.0 {
                right -= w;
                let (bg, bh, fg) = (skin.button, skin.button_hover, skin.on_button);
                let act = *act;
                row = row.child(
                    at(right, w)
                        .id(("radar-note-act", ix))
                        .justify_center()
                        .bg(bg)
                        .text_color(fg)
                        .cursor_pointer()
                        .hover(move |d| d.bg(bh))
                        .child(SharedString::from(label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.model.selected = ix;
                            this.act(Act::Link, window, cx);
                            let _ = act;
                        })),
                );
            }
        }
        row = row.child(
            at(3.0 + name_w + 2.0, (right - (3.0 + name_w + 3.0)).max(0.0))
                .text_color(warning)
                .truncate()
                .child(SharedString::from(n.text.clone())),
        );
        row.on_click(
            cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                this.model.selected = ix;
                if ev.click_count() >= 2 {
                    this.activate(window, cx);
                }
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                this.model.selected = ix;
                this.open_menu(ev.position, cx);
            }),
        )
        .into_any_element()
    }

    /// The code host offering its account-wide review requests, with the `[Turn on]` button.
    fn hint_row(&self, ix: usize, offer: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(o) = self.model.offers.get(offer).cloned() else {
            return div().into_any_element();
        };
        let width = self.cells_wide;
        let (sel, hover, muted) = (skin.selection, skin.hover, skin.muted);
        let label = format!(" {} ", msg::radar::ACT_TURN_ON.get());
        let w = display_width(&label) as f32;
        let mut right = width - 1.0;
        let mut row = line()
            .id(("radar-hint", ix))
            .when(ix == self.model.selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover));
        if right > w + 8.0 {
            right -= w;
            let (bg, bh, fg) = (skin.button, skin.button_hover, skin.on_button);
            row = row.child(
                at(right, w)
                    .id(("radar-turn-on", ix))
                    .justify_center()
                    .bg(bg)
                    .text_color(fg)
                    .cursor_pointer()
                    .hover(move |d| d.bg(bh))
                    .child(SharedString::from(label))
                    .children(
                        self.badge(NavSpot::TurnOn, skin, cx)
                            .filter(|_| self.shown.turn_on_row == Some(ix)),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.act(Act::TurnOn, window, cx);
                    })),
            );
        }
        row.child(
            at(3.0, (right - 4.0).max(0.0))
                .text_color(muted)
                .truncate()
                .child(SharedString::from(msg::radar::offer(o.label))),
        )
        .on_click(
            cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                this.model.selected = ix;
                if ev.click_count() >= 2 {
                    this.activate(window, cx);
                }
                cx.notify();
            }),
        )
        .into_any_element()
    }

    fn menu_overlay(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let (bg, accent, text, sel, hover, danger, disabled) = (
            skin.side_bg,
            skin.accent,
            skin.text,
            skin.selection,
            skin.hover,
            skin.danger,
            skin.disabled,
        );
        let mut list = v_flex()
            .id("radar-menu")
            .debug_selector(|| "radar-menu".into())
            .min_w(zpx(260.0))
            .max_w(zpx(460.0))
            .py(zpx(4.0))
            .bg(bg)
            .border_1()
            .border_color(accent)
            .rounded(zpx(4.0))
            .shadow_md()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(
                div()
                    .px_3()
                    .pb(zpx(3.0))
                    .text_color(accent)
                    .child(SharedString::from(menu.title.clone())),
            );
        for (ix, entry) in menu.entries.iter().enumerate() {
            list = list.child(match entry {
                Entry::Separator => div().h(zpx(1.0)).my(zpx(3.0)).bg(accent).into_any_element(),
                Entry::Act {
                    label, danger: bad, ..
                } => div()
                    .id(("radar-menu-row", ix))
                    .h(zpx(ROW_H))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_color(if *bad { danger } else { text })
                    .cursor_pointer()
                    .when(ix == menu.selected, |d| d.bg(sel))
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(label.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.menu_run(ix, window, cx)))
                    .into_any_element(),
                // Never highlighted (it cannot be selected, a hover band would say "clickable"); a click
                // on it is consumed and its reason goes to the status line.
                Entry::Disabled { label, why } => {
                    let why = why.clone();
                    div()
                        .id(("radar-menu-row", ix))
                        .h(zpx(ROW_H))
                        .px_3()
                        .flex()
                        .items_center()
                        .text_color(disabled)
                        .child(SharedString::from(label.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let why = why.clone();
                            this.say(why, cx);
                        }))
                        .into_any_element()
                }
            });
        }
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(div().occlude().child(list)),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    // ---- the keyboard ----------------------------------------------------------------------------------

    fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "up" | "k" => {
                if let Some(m) = self.menu.as_mut() {
                    m.step(-1)
                }
            }
            "down" | "j" => {
                if let Some(m) = self.menu.as_mut() {
                    m.step(1)
                }
            }
            "enter" | "right" => {
                let ix = self.menu.as_ref().map(|m| m.selected).unwrap_or(0);
                self.menu_run(ix, window, cx);
            }
            "escape" | "left" => self.menu = None,
            _ => {}
        }
        cx.notify();
    }

    /// The Radar's keys (the terminal UI's table). `true` when the key was taken.
    pub fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ks = &ev.keystroke;
        // `Cmd+V` is a paste on macOS (the platform modifier), as `Ctrl+V` elsewhere.
        let paste = crate::paste::is_paste_key(ks);
        if ks.modifiers.alt || (ks.modifiers.platform && !paste) {
            return false;
        }
        // Any key ends the message of the moment, as the terminal UI's `on_key` (a key that says something
        // says it again).
        self.model.message = None;
        let key = ks.key.as_str();
        // The question is modal (a Cmd+V on it is no key of the question).
        if self.asking.is_some() && !(paste && ks.modifiers.platform) {
            let typed = ks.key_char.as_deref();
            self.ask_key(key, typed, ks.modifiers.shift, window, cx);
            return true;
        }
        // A combobox popup is modal; a paste goes to its search line.
        if self.combo.is_some() && crate::paste::is_paste_key(ks) {
            if let (Some(text), Some(combo)) =
                (crate::paste::clipboard_text(cx), self.combo.as_mut())
            {
                combo.paste(&text);
                cx.notify();
            }
            return true;
        }
        // Elsewhere in the view the platform paste chord is no command key (`v` is the View menu).
        if paste && ks.modifiers.platform {
            return false;
        }
        if self.combo.is_some() {
            let typed = ks.key_char.as_deref();
            self.combo_key(key, typed, ks.modifiers.control, window, cx);
            return true;
        }
        if self.menu.is_some() {
            self.menu_key(key, window, cx);
            return true;
        }
        if ks.modifiers.control {
            if key == "f" {
                self.command(RadarCommand::Search, window, cx);
                return true;
            }
            return false;
        }
        if key == "menu" || (key == "f10" && ks.modifiers.shift) {
            self.command(RadarCommand::Menu, window, cx);
            return true;
        }
        if self.col_pick.is_some() {
            let typed = ks.key_char.as_deref().unwrap_or(key);
            let cmd = match typed {
                "[" => Some(ColumnCmd::Narrower),
                "]" => Some(ColumnCmd::Wider),
                "0" => Some(ColumnCmd::Reset),
                "=" => Some(ColumnCmd::Fit),
                "+" => Some(ColumnCmd::FitAll),
                _ if key == "tab" => Some(ColumnCmd::Pick),
                _ => None,
            };
            if let Some(cmd) = cmd {
                return self.take(window, cx, move |t, w, cx| {
                    t.command(RadarCommand::Column(cmd), w, cx)
                });
            }
            if key == "escape" || key == "enter" {
                self.col_pick = None;
                cx.notify();
                return true;
            }
        }
        let page = self.list_rows as isize;
        match key {
            "escape" => return self.escape(cx),
            // Up on the first row goes back to the filter, its text selected so typing replaces it.
            "up" if self.model.first_stop() == Some(self.model.selected) => {
                self.focus_filter(window, cx);
                self.input.update(cx, |i, cx| i.select_all(window, cx));
                cx.notify();
                return true;
            }
            "up" => self.model.step(-1),
            "down" => self.model.step(1),
            "pageup" => self.model.step(-page),
            "pagedown" => self.model.step(page),
            "home" => self.model.step(isize::MIN / 2),
            "end" => self.model.step(isize::MAX / 2),
            "enter" => return self.take(window, cx, |this, w, cx| this.activate(w, cx)),
            "space" => self.model.toggle_fold(),
            "f5" => {
                return self.take(window, cx, |t, w, cx| {
                    t.command(RadarCommand::Refresh, w, cx)
                })
            }
            _ => {
                // What the key types: a capital for Shift+letter even when the platform sent no text.
                let typed = match ks.key_char.as_deref() {
                    Some(text) => text.to_string(),
                    None if ks.modifiers.shift && key.chars().count() == 1 => key.to_uppercase(),
                    None => key.to_string(),
                };
                match typed.as_str() {
                    "k" => self.model.step(-1),
                    "j" => self.model.step(1),
                    _ => {
                        let Some(cmd) = command_of(&typed) else {
                            return false;
                        };
                        return self.take(window, cx, move |t, w, cx| match cmd {
                            Keyed::Cmd(c) => t.command(c, w, cx),
                            Keyed::Quit => {
                                crate::commands::exec::run_id_later("global.quit", w, cx);
                            }
                            Keyed::Help => {
                                crate::commands::exec::run_id_later("global.help", w, cx);
                            }
                        });
                    }
                }
            }
        }
        self.follow = true;
        cx.notify();
        true
    }

    fn take(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
    ) -> bool {
        f(self, window, cx);
        true
    }

    fn escape(&mut self, cx: &mut Context<Self>) -> bool {
        cx.emit(RadarEvent::Back);
        true
    }

    /// A combobox's key: moves, picks, closes or types into its search line.
    fn combo_key(
        &mut self,
        key: &str,
        typed: Option<&str>,
        ctrl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(combo) = self.combo.as_mut() else {
            return;
        };
        match combo.key(key, typed, ctrl) {
            ComboOutcome::Stay => cx.notify(),
            ComboOutcome::Closed => self.close_combo(cx),
            ComboOutcome::Picked(value) => self.combo_picked(value, window, cx),
        }
    }
}

/// What a typed character does.
enum Keyed {
    Cmd(RadarCommand),
    Quit,
    Help,
}

fn command_of(typed: &str) -> Option<Keyed> {
    use RadarCommand as C;
    let act = |a| Keyed::Cmd(C::Act(a));
    Some(match typed {
        "o" => act(Act::OpenBrowser),
        "a" => Keyed::Cmd(C::NotCloned),
        "d" => Keyed::Cmd(C::Drafts),
        "T" => act(Act::TurnOn),
        "c" => act(Act::Checkout),
        "e" => act(Act::Review),
        "i" => act(Act::Conversation),
        "t" => act(Act::Worktree),
        "s" => act(Act::Show),
        "n" => act(Act::StartWork),
        "m" => act(Act::Merge),
        "x" => act(Act::CloseItem),
        "y" => act(Act::Ready),
        "g" => act(Act::CloneRepo),
        "p" => act(Act::Pin),
        "z" => act(Act::Snooze),
        "u" => act(Act::Unsnooze),
        "r" => Keyed::Cmd(C::Refresh),
        "w" => Keyed::Cmd(C::Scope),
        "v" => Keyed::Cmd(C::View),
        "f" => Keyed::Cmd(C::Filter),
        "P" => Keyed::Cmd(C::Profile),
        "C" => Keyed::Cmd(C::Column(ColumnCmd::Pick)),
        "/" => Keyed::Cmd(C::Search),
        "." => Keyed::Cmd(C::Menu),
        "q" => Keyed::Quit,
        "?" => Keyed::Help,
        _ => return None,
    })
}

impl Render for RadarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The column edges are snapped to this window's device pixels (`edge`).
        crate::zoom::sync_device(window);
        if let Some(view) = self.review() {
            return view.clone().into_any_element();
        }
        let skin = cx.global::<Skin>().clone();
        let size = window.viewport_size();
        let cell_px = f32::from(zpx(CELL_PX));
        let width = (f32::from(size.width) / cell_px).floor().max(1.0);
        self.cells_wide = width;
        if let Some(view) = self.item().cloned() {
            // The terminal UI hosts the conversation of a row inside the Radar: the Radar's title line and
            // its footer stay, the conversation is a framed panel between them.
            return v_flex()
                .id("radar")
                .debug_selector(|| "radar".into())
                .size_full()
                .bg(skin.bg)
                .text_color(skin.text)
                .text_sm()
                .child(self.title_line(width, &skin, cx))
                .child(
                    div()
                        .id("radar-item-frame")
                        .debug_selector(|| "radar-item-frame".into())
                        .flex_1()
                        .min_h_0()
                        .mx(cell(1.0))
                        .border_1()
                        .border_color(skin.accent)
                        .rounded(zpx(4.0))
                        .overflow_hidden()
                        .child(view),
                )
                .child(self.footer_line(width, &skin, cx))
                .into_any_element();
        }
        let row_px = scale(ROW_H);
        self.list_rows = (((f32::from(size.height) / row_px) - CHROME_ROWS)
            .floor()
            .max(1.0)) as usize;
        self.input_focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        self.note_shown(width, row_px);

        // The columns' widths measured over every item, so they do not jump while scrolling.
        let items = self.model.board.items.clone();
        let m = geo::measure(
            &items,
            &self.model.state.columns,
            width as u16,
            self.model.now(),
            row_title,
        );
        self.model.col_eff = m.eff;
        self.model.col_auto = m.auto;
        self.model.col_content = m.content;
        self.model.repo_max = m.repo_max;

        let mut list = v_flex();
        let rows = self.model.rows.clone();
        for (ix, row) in rows.iter().enumerate() {
            let el = match row {
                Row::Heading(h, count) => self.heading_row(ix, *h, *count, &skin, cx),
                Row::Item(i) => match items.get(*i) {
                    Some(item) => self.item_row(ix, *i, item, &m, &skin, cx),
                    None => continue,
                },
                Row::Note(i) => self.note_row(ix, *i, &skin, cx),
                Row::Hint(i) => self.hint_row(ix, *i, &skin, cx),
                Row::Blank => div().h(zpx(ROW_H)).into_any_element(),
                Row::Empty => {
                    let text = if self.model.repos.is_empty() {
                        msg::radar::EMPTY_SCOPE.get()
                    } else if !self.model.profile.is_empty() {
                        msg::radar::EMPTY_PROFILE.get()
                    } else {
                        msg::radar::EMPTY.get()
                    };
                    line()
                        .id(("radar-empty", ix))
                        .child(
                            at(3.0, (width - 4.0).max(0.0))
                                .italic()
                                .text_color(skin.muted)
                                .truncate()
                                .child(text),
                        )
                        .into_any_element()
                }
            };
            list = list.child(el);
        }
        if self.follow {
            self.follow = false;
            self.scroll.scroll_to_item(self.model.selected);
        }
        // The status line: the spinner after 150 ms, else the counts.
        let slow = self
            .model
            .started
            .map(|t| t.elapsed())
            .filter(|e| self.model.in_flight && *e >= std::time::Duration::from_millis(150));
        let status = match slow {
            Some(elapsed) => {
                msg::radar::status_loading(gitpoulpi_link::activity::spinner_frame(elapsed))
            }
            None => self.model.status_line(),
        };
        let overlay = self.menu_overlay(&skin, cx);
        let ask = self.ask_overlay(&skin, cx);
        v_flex()
            .id("radar")
            .debug_selector(|| "radar".into())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // So does any click, before what is clicked has its say (the terminal UI's `click`).
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                if this.model.message.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                if ev.dragging() {
                    this.divider_drag(f32::from(ev.position.x), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.divider_release(cx)),
            )
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .text_sm()
            .child(self.title_line(width, &skin, cx))
            .child(line())
            .child(self.combos_line(width, &skin, cx))
            .child(self.filter_line(width, &skin, cx))
            .child(
                line().child(
                    at(1.0, (width - 2.0).max(0.0))
                        .text_color(skin.muted)
                        .truncate()
                        .child(SharedString::from(status)),
                ),
            )
            .child(
                v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.titles_line(&m, &skin, cx))
                    .child(
                        div()
                            .id("radar-list")
                            .debug_selector(|| "radar-list".into())
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(list),
                    )
                    .children(self.edge_line(&m, &skin)),
            )
            .child(self.footer_line(width, &skin, cx))
            .children(overlay)
            .children(ask)
            .into_any_element()
    }
}

impl RadarView {
    /// The last line: the pending key prefix's hint (`Ctrl+N` ...), else the message of the moment, else the
    /// keys; the Activity button at its right end.
    fn footer_line(&self, width: f32, skin: &Skin, cx: &mut Context<Self>) -> Div {
        let (footer, said) = self.footer_text(cx);
        let footer = format!(" {footer}");
        let footer_color = if said { skin.warning } else { skin.muted };
        line()
            .child(
                at(0.0, (width - ACTIVITY_CELLS).max(0.0))
                    .text_color(footer_color)
                    .truncate()
                    .child(SharedString::from(footer)),
            )
            // The terminal UI's footer ends with the Activity button on every page.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right(cell(1.0))
                    .h(zpx(ROW_H))
                    .flex()
                    .items_center()
                    .child(crate::panels::activity::status_button(
                        "radar-activity",
                        crate::panels::activity::unread_errors(cx),
                        cx,
                    )),
            )
    }

    /// What the last line says, and whether it is news (the pending prefix's hint or a message, in the
    /// warning colour) rather than the keys.
    pub fn footer_text(&self, cx: &App) -> (String, bool) {
        match crate::commands::keys::pending_hint(cx).or_else(|| self.model.message.clone()) {
            Some(message) => (message, true),
            None => (msg::radar::HINT.get().to_string(), false),
        }
    }

    /// A workspace colour name or `#rrggbb` as the chip colour of a repository; the accent when unknown.
    fn repo_color(&self, path: &std::path::Path, skin: &Skin) -> gpui_kit::Hsla {
        let name = self
            .model
            .repos
            .iter()
            .find(|r| r.path == path)
            .and_then(|r| r.color.as_deref());
        chip_color(name, skin)
    }
}

/// A workspace's colour name or `#rrggbb` as a chip colour; the accent when it names nothing known (the
/// terminal UI's `chip_color`, the same values).
pub fn chip_color(name: Option<&str>, skin: &Skin) -> gpui_kit::Hsla {
    let Some(name) = name else {
        return skin.accent;
    };
    let hex = name.trim().trim_start_matches('#');
    if hex.len() == 6 && name.trim().starts_with('#') {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return gpui_kit::rgb(v).into();
        }
    }
    let v = match name.trim().to_ascii_lowercase().as_str() {
        "red" => 0xE06C75,
        "orange" => 0xD19A66,
        "yellow" => 0xE5C07B,
        "green" => 0x98C379,
        "teal" => 0x56B6C2,
        "blue" => 0x61AFEF,
        "purple" => 0xC678DD,
        "pink" => 0xE08FC0,
        _ => return skin.accent,
    };
    gpui_kit::rgb(v).into()
}
