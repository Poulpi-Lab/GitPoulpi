//! Drawing the board: the bar (close, title, new, columns, refresh, clear), the filter row, the columns of
//! cards and the card menu.

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::board::BoardCmd;
use gitpoulpi_hosting::IssueState;
use gitpoulpi_hosting::IssueSummary;
use gitpoulpi_i18n::msg::board as msg;
use gitpoulpi_link::hosting_rows::provider_name;
use gpui_kit::component::{h_flex, input::Input, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::AppContext as _;
use gpui_kit::{
    anchored, deferred, div, px, Anchor, AnyElement, Context, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::FilterKind;
use super::{
    BoardView, Clear, Close, Columns, Down, EditMenu, End, FilterAssignee, FilterLabel,
    FilterMilestone, Home, Left, Menu, MenuDown, MenuRun, MenuUp, MoveLeft, MoveRight, MoveTo,
    NewCard, Open, PageDown, PageUp, Refresh, Right, Search, Up, CONTEXT, MENU_CONTEXT,
};
use crate::theme::Skin;

/// The width of a column.
const COLUMN_W: f32 = 270.0;

/// A dragged card: what to move and what to show under the pointer.
#[derive(Clone)]
pub struct DraggedCard {
    pub number: u64,
}

struct Ghost(SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        div()
            .px_2()
            .py_1()
            .rounded(zpx(3.0))
            .bg(skin.selection)
            .border_1()
            .border_color(skin.accent)
            .text_sm()
            .text_color(skin.text)
            .child(self.0.clone())
    }
}

fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = skin.hover;
    div()
        .id(id)
        .flex_none()
        .px(zpx(8.0))
        .h(zpx(24.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .border_1()
        .border_color(skin.border)
        .text_xs()
        .text_color(skin.text)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(SharedString::from(label))
}

impl BoardView {
    fn bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let provider = provider_name(self.target.seed.integration.kind);
        let shown: usize = self.model.cards.iter().map(Vec::len).sum();
        let info = msg::info(self.target.project_label(), self.model.issues.len(), shown);
        h_flex()
            .flex_none()
            .h(zpx(34.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(
                button(
                    "board-back",
                    gitpoulpi_i18n::msg::item_view::BTN_BACK.get().to_string(),
                    skin,
                )
                .on_click(
                    cx.listener(|this, _, window, cx| this.run_cmd(BoardCmd::Close, window, cx)),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(msg::title(provider))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(info)),
            )
            .child(
                button("board-new", msg::NEW.get().to_string(), skin).on_click(
                    cx.listener(|this, _, window, cx| this.run_cmd(BoardCmd::NewCard, window, cx)),
                ),
            )
            .when(self.model.label_columns(), |d| {
                d.child(
                    button("board-columns", msg::COLUMNS.get().to_string(), skin).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.run_cmd(BoardCmd::SetColumnLabels, window, cx)
                        }),
                    ),
                )
            })
            .child(
                button("board-refresh", msg::REFRESH.get().to_string(), skin).on_click(
                    cx.listener(|this, _, window, cx| this.run_cmd(BoardCmd::Refresh, window, cx)),
                ),
            )
            // The close cross: the same as Back and Esc.
            .child(
                button("board-close", "\u{2715}".to_string(), skin).on_click(
                    cx.listener(|this, _, window, cx| this.run_cmd(BoardCmd::Close, window, cx)),
                ),
            )
            .into_any_element()
    }

    fn filters(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let chip = |kind: FilterKind, current: &Option<String>, id: &'static str, cmd: BoardCmd| {
            let label = current
                .clone()
                .unwrap_or_else(|| kind.placeholder().to_string());
            button(id, label, skin)
                .when(current.is_some(), |d| d.border_color(skin.accent))
                .on_click(cx.listener(move |this, _, window, cx| this.run_cmd(cmd, window, cx)))
        };
        let f = &self.model.filter;
        h_flex()
            .flex_none()
            .h(zpx(36.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(chip(
                FilterKind::Assignee,
                &f.assignee,
                "board-f-assignee",
                BoardCmd::FilterAssignee,
            ))
            .child(chip(
                FilterKind::Label,
                &f.label,
                "board-f-label",
                BoardCmd::FilterLabel,
            ))
            .child(chip(
                FilterKind::Milestone,
                &f.milestone,
                "board-f-milestone",
                BoardCmd::FilterMilestone,
            ))
            .child(
                div()
                    .w(zpx(220.0))
                    .child(Input::new(&self.search).small().cleanable(true)),
            )
            .when(!self.model.filter.is_empty(), |d| {
                d.child(
                    button("board-clear", msg::CLEAR.get().to_string(), skin).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.run_cmd(BoardCmd::ClearFilters, window, cx)
                        }),
                    ),
                )
            })
            .into_any_element()
    }

    fn card(
        &self,
        col: usize,
        row: usize,
        issue: &IssueSummary,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let number = issue.number;
        let selected = self.model.sel_number == Some(number);
        let pending = self.model.pending(number).is_some();
        let caption = SharedString::from(format!("{} {}", issue.iid_label, issue.title));
        let drag_caption = caption.clone();
        let closed = issue.state == IssueState::Closed;
        let meta = {
            let mut parts: Vec<String> = Vec::new();
            if !issue.assignees.is_empty() {
                parts.push(format!("@{}", issue.assignees.join(", @")));
            }
            if !issue.labels.is_empty() {
                parts.push(issue.labels.join(", "));
            }
            if let Some(m) = issue.milestone.as_ref().filter(|m| !m.is_empty()) {
                parts.push(m.clone());
            }
            parts.join("  ")
        };
        let (hover, sel, text, muted, accent) = (
            skin.hover,
            skin.selection,
            skin.text,
            skin.muted,
            skin.accent,
        );
        v_flex()
            .id(("board-card", number as usize))
            .flex_none()
            .w_full()
            .gap(zpx(2.0))
            .p(zpx(6.0))
            .rounded(zpx(3.0))
            .border_1()
            .border_color(if selected {
                skin.border_focused
            } else {
                skin.border
            })
            .when(selected, |d| d.bg(sel))
            .when(pending, |d| d.opacity(0.6))
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .text_sm()
                    .text_color(if closed { muted } else { text })
                    .child(SharedString::from(format!(
                        "{}{}",
                        if pending { "\u{2026} " } else { "" },
                        caption
                    ))),
            )
            .when(!meta.is_empty(), |d| {
                d.child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(accent)
                        .child(SharedString::from(meta)),
                )
            })
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.model.select(col, Some(row));
                    this.focus.focus(window, cx);
                    if ev.click_count() >= 2 {
                        this.run_cmd(BoardCmd::OpenCard, window, cx);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                    this.model.select(col, Some(row));
                    this.open_menu(false, Some(ev.position), window, cx);
                }),
            )
            .grab_drag(DraggedCard { number }, move |_, _, _, cx| {
                let g = drag_caption.clone();
                cx.new(|_| Ghost(g))
            })
            .into_any_element()
    }

    fn column(&self, col: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let accent = skin.accent;
        let cards = self.model.cards.get(col).cloned().unwrap_or_default();
        let selected_col = self.model.sel_col == col;
        let mut list = v_flex()
            .id(("board-col-cards", col))
            .gap(zpx(6.0))
            .p(zpx(6.0))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if let Some(h) = self.col_scrolls.get(col) {
            list = list.track_scroll(h);
        }
        if cards.is_empty() {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::NO_CARDS.get()),
            );
        }
        for (row, &i) in cards.iter().enumerate() {
            list = list.child(self.card(col, row, &self.model.issues[i], skin, cx));
        }
        v_flex()
            .id(("board-col", col))
            .flex_none()
            .w(px(crate::zoom::scale(COLUMN_W)))
            .h_full()
            .rounded(zpx(4.0))
            .border_1()
            .border_color(if selected_col {
                skin.border_focused
            } else {
                skin.border
            })
            .drag_over::<DraggedCard>(move |s, _, _, _| s.border_color(accent))
            .on_drop(
                cx.listener(move |this, d: &DraggedCard, _, cx| this.move_card(d.number, col, cx)),
            )
            .child(
                h_flex()
                    .id(("board-col-head", col))
                    .flex_none()
                    .h(zpx(26.0))
                    .px(zpx(8.0))
                    .gap(zpx(6.0))
                    .items_center()
                    .border_b_1()
                    .border_color(skin.border)
                    .bg(skin.side_bg)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(self.model.column_title(col))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(cards.len().to_string())),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.model.select(col, Some(0));
                        this.focus.focus(window, cx);
                        cx.notify();
                    })),
            )
            .child(list)
            .into_any_element()
    }

    fn body(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        if let Some(why) = &self.load_err {
            return v_flex()
                .p(zpx(12.0))
                .gap(zpx(6.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(skin.danger)
                        .child(SharedString::from(why.clone())),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(msg::RETRY_HINT.get()),
                )
                .into_any_element();
        }
        if !self.model.loaded {
            return div()
                .p(zpx(12.0))
                .text_sm()
                .text_color(skin.muted)
                .child(msg::LOADING.get())
                .into_any_element();
        }
        let mut columns = h_flex()
            .id("board-columns")
            .debug_selector(|| "board-scroll".into())
            .track_scroll(&self.h_scroll)
            .overflow_x_scroll()
            .size_full()
            .gap(zpx(8.0))
            .p(zpx(8.0));
        for col in 0..self.model.columns.len() {
            columns = columns.child(self.column(col, skin, cx));
        }
        v_flex()
            .size_full()
            .when(!self.model.can_move(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .px(zpx(8.0))
                        .pt(zpx(4.0))
                        .text_xs()
                        .text_color(skin.muted)
                        .child(msg::READ_ONLY_NOTE.get()),
                )
            })
            .child(div().flex_1().min_h_0().child(columns))
            .into_any_element()
    }

    fn menu_overlay(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let mut col = v_flex()
            .id("board-menu")
            .key_context(MENU_CONTEXT)
            .track_focus(&menu.focus)
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.menu_step(-1, cx)))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.menu_step(1, cx)))
            .on_action(cx.listener(|this, _: &MenuRun, window, cx| {
                let ix = this.menu.as_ref().map_or(0, |m| m.selected);
                this.run_menu_row(ix, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close_menu(window, cx)))
            .min_w(zpx(200.0))
            .py(zpx(4.0))
            .rounded(zpx(4.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.bg)
            .shadow_md();
        for (ix, row) in menu.rows.iter().enumerate() {
            let (hover, sel) = (skin.hover, skin.selection);
            let dim = row.cmd.is_none();
            let label = if dim {
                format!("{} ({})", row.label, row.why.clone().unwrap_or_default())
            } else {
                row.label.clone()
            };
            col = col.child(
                div()
                    .id(("board-menu-row", ix))
                    .h(zpx(26.0))
                    .px(zpx(12.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .text_color(if dim { skin.muted } else { skin.text })
                    .cursor_pointer()
                    .when(ix == menu.selected, |d| d.bg(sel))
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(label))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.run_menu_row(ix, window, cx)),
                    ),
            );
        }
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .anchor(Anchor::TopLeft)
                    .child(col),
            )
            .into_any_element(),
        )
    }
}

impl Render for BoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        let bar = self.bar(&skin, cx);
        let filters = self.filters(&skin, cx);
        let body = self.body(&skin, cx);
        let menu = self.menu_overlay(&skin, cx);
        let status = self.message.clone();
        // The keys of the board live on the cards' area only: the filter field above it keeps its letters.
        let keyed = div()
            .flex_1()
            .min_h_0()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Up, _, cx| this.nav(|m| m.step_card(-1), cx)))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.nav(|m| m.step_card(1), cx)))
            .on_action(cx.listener(|this, _: &Left, _, cx| this.nav(|m| m.step_column(-1), cx)))
            .on_action(cx.listener(|this, _: &Right, _, cx| this.nav(|m| m.step_column(1), cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.nav(|m| m.step_card(-5), cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.nav(|m| m.step_card(5), cx)))
            .on_action(
                cx.listener(|this, _: &Home, _, cx| this.nav(|m| m.step_card(isize::MIN / 2), cx)),
            )
            .on_action(
                cx.listener(|this, _: &End, _, cx| this.nav(|m| m.step_card(isize::MAX / 2), cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveLeft, w, cx| this.run_cmd(BoardCmd::MoveLeft, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveRight, w, cx| this.run_cmd(BoardCmd::MoveRight, w, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveTo, w, cx| this.run_cmd(BoardCmd::MoveTo, w, cx)))
            .on_action(cx.listener(|this, _: &Open, w, cx| this.run_cmd(BoardCmd::OpenCard, w, cx)))
            .on_action(cx.listener(|this, _: &Menu, w, cx| this.open_menu(false, None, w, cx)))
            .on_action(cx.listener(|this, _: &EditMenu, w, cx| this.open_menu(true, None, w, cx)))
            .on_action(
                cx.listener(|this, _: &NewCard, w, cx| this.run_cmd(BoardCmd::NewCard, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &Search, w, cx| this.run_cmd(BoardCmd::FilterText, w, cx)),
            )
            .on_action(cx.listener(|this, _: &FilterAssignee, w, cx| {
                this.run_cmd(BoardCmd::FilterAssignee, w, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterLabel, w, cx| {
                this.run_cmd(BoardCmd::FilterLabel, w, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterMilestone, w, cx| {
                this.run_cmd(BoardCmd::FilterMilestone, w, cx)
            }))
            .on_action(
                cx.listener(|this, _: &Clear, w, cx| this.run_cmd(BoardCmd::ClearFilters, w, cx)),
            )
            .on_action(cx.listener(|this, _: &Columns, w, cx| {
                this.run_cmd(BoardCmd::SetColumnLabels, w, cx)
            }))
            .on_action(
                cx.listener(|this, _: &Refresh, w, cx| this.run_cmd(BoardCmd::Refresh, w, cx)),
            )
            .on_action(cx.listener(|this, _: &Close, w, cx| this.run_cmd(BoardCmd::Close, w, cx)))
            .border_1()
            .border_color(if focused {
                skin.border_focused
            } else {
                gpui_kit::transparent_black()
            })
            .child(body);
        v_flex()
            .size_full()
            .bg(skin.bg)
            .child(bar)
            .child(filters)
            .when_some(status, |d, text| {
                d.child(
                    div()
                        .flex_none()
                        .px(zpx(8.0))
                        .py(zpx(2.0))
                        .text_xs()
                        .text_color(skin.muted)
                        .child(SharedString::from(text)),
                )
            })
            .child(keyed)
            .child(self.footer(&skin))
            .children(menu)
    }
}

impl BoardView {
    /// The keys of the board, in the terminal's order and words (`board_view/draw.rs` `footer`).
    pub fn footer_pairs(&self) -> Vec<(String, String)> {
        let t = |k: &str, w: &str| (k.to_string(), w.to_string());
        vec![
            t(msg::KEY_SHIFT_ARROWS.get(), msg::HINT_MOVE.get()),
            t("Enter", msg::HINT_OPEN.get()),
            t("e", msg::HINT_EDIT.get()),
            t("n", msg::HINT_NEW.get()),
            t("/", msg::HINT_FILTER.get()),
            t(msg::KEY_ESC.get(), msg::HINT_CLOSE.get()),
        ]
    }

    fn footer(&self, skin: &Skin) -> AnyElement {
        let (accent, muted) = (skin.accent, skin.muted);
        let mut row = h_flex()
            .id("board-footer")
            .debug_selector(|| "board-footer".into())
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(15.0))
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap();
        for (i, (key, what)) in self.footer_pairs().into_iter().enumerate() {
            let sep = if i == 0 { "" } else { " \u{00b7} " };
            row = row
                .child(div().text_color(muted).child(sep))
                .child(
                    div()
                        .text_color(accent)
                        .child(SharedString::from(format!("{key} "))),
                )
                .child(div().text_color(muted).child(SharedString::from(what)));
        }
        row.into_any_element()
    }
}
