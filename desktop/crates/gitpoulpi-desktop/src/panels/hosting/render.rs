//! Drawing the PULL REQUESTS and ISSUES sections: the boxed list with a chevron header, its title and
//! count, and the rows (a state glyph and `!53 title` for an item; a chevron and a count for a group; a
//! search box, a chooser line for the filter, provider and repository).

use crate::zoom::zpx;
use std::ops::Range;

use gitpoulpi_hosting::{IssueState, PullRequestState};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::{provider_name, HostingList, HostingRow, PrGroup};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, input::Input, scroll::Scrollbar, v_flex, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, px, uniform_list, AnyElement, Context, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{
    Activate, Collapse, Cursor, Expand, HostingEvent, HostingSections, RowDown, RowUp, CONTEXT,
};
use crate::theme::Skin;
use crate::util::grab::Grab as _;

const ROW_H: f32 = 24.0;

/// What one row shows, computed before drawing so the list closure borrows nothing of the state.
#[derive(Clone)]
struct RowView {
    row: HostingRow,
    text: String,
    /// A state glyph and its colour, for an item.
    glyph: Option<(&'static str, Hsla)>,
    /// A trailing note (the checks of a request, the count of a group).
    note: String,
    /// A control row: drawn as a button line.
    control: bool,
    depth: u8,
    /// A combobox field (the filter, the provider, the repository): its value, or `placeholder` dimmed,
    /// and a `▾` (the terminal UI's `combo_line`).
    field: Option<super::FieldKind>,
    placeholder: bool,
    /// The request of the checked-out branch: bold in the accent (the terminal UI's `is_head`).
    head: bool,
}

fn pr_glyph(state: PullRequestState, skin: &Skin) -> (&'static str, Hsla) {
    match state {
        PullRequestState::Open => ("\u{25CF}", skin.local),
        PullRequestState::Draft => ("\u{25CB}", skin.muted),
        PullRequestState::Merged => ("\u{25C6}", skin.accent),
        PullRequestState::Closed => ("\u{2715}", skin.danger),
    }
}

fn issue_glyph(state: IssueState, skin: &Skin) -> (&'static str, Hsla) {
    match state {
        IssueState::Open => ("\u{25CF}", skin.local),
        _ => ("\u{2715}", skin.muted),
    }
}

impl HostingSections {
    /// `!53 Title` of an item row, `None` for any other row.
    pub(crate) fn item_text(&self, row: &HostingRow) -> Option<String> {
        let snap = self.ui.snapshot()?;
        match row {
            HostingRow::Pull(_, i) => snap
                .prs
                .get(*i)
                .map(|p| format!("{} {}", p.iid_label, p.title)),
            HostingRow::Issue(i) => snap
                .issues
                .get(*i)
                .map(|p| format!("{} {}", p.iid_label, p.title)),
            _ => None,
        }
    }

    fn row_view(&self, list: HostingList, row: &HostingRow, skin: &Skin) -> RowView {
        let snap = self.ui.snapshot();
        let plain = |text: String, control: bool| RowView {
            row: row.clone(),
            text,
            glyph: None,
            note: String::new(),
            control,
            depth: 0,
            field: None,
            placeholder: false,
            head: false,
        };
        let field = |text: Option<String>, placeholder: &str, kind: super::FieldKind| RowView {
            field: Some(kind),
            placeholder: text.is_none(),
            ..plain(text.unwrap_or_else(|| placeholder.to_string()), true)
        };
        match row {
            HostingRow::Reconnect => plain(
                msg::hosting_ui::reconnect(msg::hosting_ui::WHY_TOKEN.get()),
                true,
            ),
            HostingRow::Notice(text) => plain(text.clone(), false),
            HostingRow::Search => plain(String::new(), true),
            HostingRow::Filter => {
                let view = match list {
                    HostingList::Pulls => self.ui.pr_view().label(),
                    HostingList::Issues => self.ui.issue_view().label(),
                };
                field(Some(view.to_string()), "", super::FieldKind::Filter)
            }
            HostingRow::Group(g) => {
                let n = self.ui.view().group_members(*g).len();
                RowView {
                    note: n.to_string(),
                    glyph: Some((
                        if self.ui.is_folded(*g) {
                            "\u{25B8}"
                        } else {
                            "\u{25BE}"
                        },
                        skin.muted,
                    )),
                    ..plain(g.label().to_string(), true)
                }
            }
            HostingRow::Pull(_, i) => {
                let pr = snap.and_then(|s| s.prs.get(*i));
                let head = self.ui.head_pr().map(|h| h.number);
                // No checks mark at the end: that place is the edit pencil's (the terminal UI's row).
                RowView {
                    head: pr.is_some_and(|p| Some(p.number) == head),
                    glyph: pr.map(|p| pr_glyph(p.state, skin)),
                    depth: 1,
                    ..plain(self.item_text(row).unwrap_or_default(), false)
                }
            }
            HostingRow::Issue(i) => {
                let issue = snap.and_then(|s| s.issues.get(*i));
                RowView {
                    glyph: issue.map(|p| issue_glyph(p.state, skin)),
                    ..plain(self.item_text(row).unwrap_or_default(), false)
                }
            }
            HostingRow::PullProvider | HostingRow::IssueProvider => {
                let pulls = matches!(row, HostingRow::PullProvider);
                let target = snap.and_then(|s| {
                    if pulls {
                        s.pulls_target.as_ref()
                    } else {
                        s.issues_target.as_ref()
                    }
                });
                let value = target.map(|t| {
                    format!(
                        "{} \u{00B7} {}",
                        provider_name(t.profile.kind),
                        t.profile.label
                    )
                });
                field(
                    value,
                    msg::hosting_ui::SELECT_PROVIDER.get(),
                    super::FieldKind::Provider,
                )
            }
            HostingRow::PullRepo | HostingRow::IssueRepo => {
                let pulls = matches!(row, HostingRow::PullRepo);
                let project = snap
                    .and_then(|s| {
                        if pulls {
                            s.pulls_target.as_ref()
                        } else {
                            s.issues_target.as_ref()
                        }
                    })
                    .map(|t| t.project.clone())
                    .filter(|p| !p.is_empty());
                field(
                    project,
                    msg::hosting_ui::SELECT_REPOSITORY.get(),
                    super::FieldKind::Repo,
                )
            }
            HostingRow::IssueQuery => {
                let saved = self
                    .ui
                    .issues_source()
                    .and_then(|s| s.filter.clone())
                    .unwrap_or_default();
                let shown = if saved.is_empty() {
                    crate::hosting::issue_query_placeholder(self.ui.issues_family()).to_string()
                } else {
                    saved
                };
                plain(format!("\u{270E} {shown}"), true)
            }
        }
    }

    fn row_element(
        &self,
        list: HostingList,
        rv: &RowView,
        ix: usize,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (text, muted, hover, sel) = (skin.text, skin.muted, skin.hover, skin.selection);
        let row = rv.row.clone();
        let origin = self.row_origin.clone();
        let salt = if list == HostingList::Pulls {
            0
        } else {
            5_000_000
        };
        let group = SharedString::from(format!("hosting-row-g{}", salt + ix));
        let base = h_flex()
            .id(("hosting-row", salt + ix))
            .group(group.clone())
            .w_full()
            .h(px(crate::zoom::scale(ROW_H)))
            .flex_none()
            .items_center()
            .gap(zpx(5.0))
            .pl(px(crate::zoom::scale(8.0 + rv.depth as f32 * 12.0)))
            .pr(zpx(6.0))
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .when(selected, |d| {
                d.child(
                    canvas(
                        move |b, _, _| {
                            *origin.borrow_mut() = Some(b.origin);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            });
        if let Some(kind) = rv.field {
            return self.field_element(list, rv, kind, base, skin, cx);
        }
        if matches!(rv.row, HostingRow::Search) {
            let input = self.searches[&super::key(list)].clone();
            return base
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&input).small().cleanable(true)),
                )
                .into_any_element();
        }
        let (me, click_row) = (cx.entity().downgrade(), row.clone());
        base.when_some(rv.glyph, |d, (g, color)| {
            d.child(
                div()
                    .flex_none()
                    .w(zpx(12.0))
                    .text_xs()
                    .text_color(color)
                    .child(g),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(
                    if matches!(rv.row, HostingRow::Notice(_))
                        || rv.control && !matches!(rv.row, HostingRow::Group(_))
                    {
                        muted
                    } else {
                        text
                    },
                )
                // A group row is plain, the checked-out branch's request bold in the accent
                // (`hosting_ui/rows.rs`).
                .when(rv.head, |d| d.text_color(skin.accent))
                .map(|d| crate::weight::set(d, format!("hosting-row-text-{}", rv.text), rv.head))
                .child(SharedString::from(rv.text.clone())),
        )
        .when(!rv.note.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(rv.note.clone())),
            )
        })
        // The pencil at the end of a request row, shown while the row is hovered or selected: its edit page
        // on the host (the terminal UI's `HostingHit::EditRow`). Always clickable, as the terminal's.
        .when(matches!(rv.row, HostingRow::Pull(..)), |d| {
            let (me, row) = (me.clone(), row.clone());
            let (accent, button_hover, on_button) =
                (skin.accent, skin.button_hover, skin.on_button);
            d.child(
                div()
                    .id(("hosting-edit", salt + ix))
                    .debug_selector(move || format!("hosting-edit-{ix}"))
                    .flex_none()
                    .px(zpx(3.0))
                    .rounded(zpx(3.0))
                    .text_sm()
                    .text_color(accent)
                    .when(!selected, |d| {
                        d.opacity(0.0)
                            .group_hover(group.clone(), |s| s.opacity(1.0))
                    })
                    .hover(move |s| s.opacity(1.0).bg(button_hover).text_color(on_button))
                    .child("\u{270E}")
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = me.update(cx, |this, cx| {
                            window.focus(&this.focus, cx);
                            this.select(list, row.clone(), cx);
                            this.edit_here(cx);
                        });
                    }),
            )
        })
        .on_mouse_down(MouseButton::Right, {
            let (me, row) = (me.clone(), row.clone());
            move |ev, window, cx| {
                cx.stop_propagation();
                let at = ev.position;
                let _ = me.update(cx, |this, cx| {
                    window.focus(&this.focus, cx);
                    this.select(list, row.clone(), cx);
                    if let Some(menu) = this.selected_menu() {
                        cx.emit(HostingEvent::Menu { menu, at });
                    }
                });
            }
        })
        .on_click(move |_, window, cx| {
            let _ = me.update(cx, |this, cx| {
                window.focus(&this.focus, cx);
                this.select(list, click_row.clone(), cx);
                this.activate(window, cx);
            });
        })
        .into_any_element()
    }

    /// A combobox field: the value (or its placeholder, dimmed) on the input background and a `▾`; its
    /// place is kept so the list hangs from it.
    fn field_element(
        &self,
        list: HostingList,
        rv: &RowView,
        kind: super::FieldKind,
        base: gpui_kit::Stateful<gpui_kit::Div>,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self
            .combo
            .as_ref()
            .is_some_and(|o| o.target.0 == list && Some(o.target.1) == kind.field());
        let probe = self.fields.clone();
        let slot = kind.field().map(|f| (super::key(list), f));
        let (me, row) = (cx.entity().downgrade(), rv.row.clone());
        let input_bg = skin.input_bg;
        base.child(
            h_flex()
                .id((
                    "hosting-field",
                    super::key(list) as usize * 4 + kind as usize,
                ))
                .debug_selector(move || {
                    format!("hosting-field-{}-{}", list as usize, kind as usize)
                })
                .relative()
                .flex_1()
                .min_w_0()
                .h(zpx(20.0))
                .px(zpx(6.0))
                .gap(zpx(4.0))
                .items_center()
                .bg(input_bg)
                .when_some(slot, |d, slot| {
                    d.child(
                        canvas(
                            move |b, _, _| {
                                probe.borrow_mut().insert(slot, b);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(if rv.placeholder {
                            skin.muted
                        } else {
                            skin.text
                        })
                        .child(SharedString::from(rv.text.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .text_sm()
                        .text_color(if open { skin.accent } else { skin.muted })
                        .child("\u{25BE}"),
                ),
        )
        .on_click(move |_, window, cx| {
            let _ = me.update(cx, |this, cx| {
                if this.combo.take().is_some() {
                    cx.notify();
                    return;
                }
                window.focus(&this.focus, cx);
                this.select(list, row.clone(), cx);
                this.activate(window, cx);
            });
        })
        .into_any_element()
    }

    fn section_box(
        &mut self,
        list: HostingList,
        focused: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = !self.closed.contains(&super::key(list));
        let rows = self.rows(list);
        let views: Vec<RowView> = rows.iter().map(|r| self.row_view(list, r, skin)).collect();
        let title = {
            let v = self.ui.view();
            format!(
                "{} ({}){}",
                v.section_title(list),
                v.item_count(list),
                v.title_suffix(list)
            )
        };
        let n = views.len();
        // Its part of the Refs pane's height (`refs/fit.rs`): open with rows, it shares the pane.
        let slot = crate::panels::refs::fit::Slot::Hosting(super::key(list));
        let share = self.fitted.borrow().get(&slot).copied();
        let scroll = self.scrolls.entry(super::key(list)).or_default().clone();
        let cursor = self.cursor.clone().filter(|c| c.list == list);
        let me = cx.entity().downgrade();
        let skin_rows = skin.clone();
        let list_el = {
            let views = views.clone();
            let me = me.clone();
            uniform_list(
                SharedString::from(format!("hosting-{list:?}")),
                n,
                move |range: Range<usize>, _w, cx| {
                    let Some(this) = me.upgrade() else {
                        return Vec::new();
                    };
                    this.update(cx, |this, cx| {
                        range
                            .map(|ix| {
                                let selected =
                                    cursor.as_ref().is_some_and(|c| c.row == views[ix].row);
                                this.row_element(list, &views[ix], ix, selected, &skin_rows, cx)
                            })
                            .collect::<Vec<_>>()
                    })
                },
            )
            .size_full()
            .track_scroll(&scroll)
        };
        let plus: Option<&'static str> = match list {
            HostingList::Pulls => Some("refs.new_pull_request"),
            HostingList::Issues => Some("palette.hosting_create_issue"),
        };
        let board = list == HostingList::Issues
            && self
                .ui
                .issues_source()
                .is_some_and(|s| !s.project.is_empty());
        // The list the keys act on (the cursor's, else the first), while the lists have the keyboard.
        let marked = focused
            && self
                .cursor
                .as_ref()
                .map_or(self.visible_lists().first() == Some(&list), |c| {
                    c.list == list
                });
        // As the Refs sections' headers: the pointing hand, and the title span (chevron, icon, name) lit
        // while the pointer is on the header (the terminal UI's `hover_style`).
        let group: SharedString = format!("hosting-head-{}", list as usize).into();
        let title_hover = skin.hover;
        let header = h_flex()
            .id(("hosting-head", list as usize))
            .debug_selector(move || format!("hosting-head-{}", list as usize))
            .group(group.clone())
            .relative()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(4.0))
            .gap(zpx(6.0))
            .items_center()
            .point_hover()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(list, cx)))
            .child(
                h_flex()
                    .min_w_0()
                    .h(zpx(22.0))
                    .px(zpx(4.0))
                    .gap(zpx(6.0))
                    .items_center()
                    .rounded(zpx(3.0))
                    .group_hover(group, move |s| s.bg(title_hover))
                    .child(
                        Icon::new(if open {
                            AssetIcon::ChevronDown
                        } else {
                            AssetIcon::ChevronRight
                        })
                        .size(zpx(12.0))
                        .text_color(skin.muted),
                    )
                    .child(
                        Icon::new(if list == HostingList::Pulls {
                            AssetIcon::GitBranch
                        } else {
                            AssetIcon::Info
                        })
                        .size(zpx(15.0))
                        .text_color(skin.accent),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(title)),
                    ),
            )
            .child(div().flex_1())
            // The Board button, left of the ISSUES `+`, once a provider and a project are chosen (the terminal
            // UI's `HostingHit::Board`).
            .when(board, |d| {
                let hover = skin.hover;
                d.child(
                    div()
                        .id("hosting-board")
                        .debug_selector(|| "hosting-board".into())
                        .flex_none()
                        .px(zpx(4.0))
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(skin.muted)
                        .hover(move |s| s.bg(hover))
                        .tooltip(crate::util::tip::text(
                            msg::board::BUTTON_TIP.get().to_string(),
                        ))
                        .child(SharedString::from(msg::board::BUTTON.get()))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            crate::commands::run_id("palette.hosting_open_board", window, cx);
                        }),
                )
            })
            .when_some(plus, |d, command| {
                let hover = skin.hover;
                d.child(
                    div()
                        .id(("hosting-plus", list as usize))
                        .debug_selector(move || format!("hosting-plus-{}", list as usize))
                        .flex_none()
                        .p(zpx(3.0))
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(
                            Icon::new(AssetIcon::Plus)
                                .size(zpx(13.0))
                                .text_color(skin.muted),
                        )
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            // The `+` of a section creates in that section.
                            crate::commands::run_id(command, window, cx);
                        }),
                )
            });
        let mut boxed = v_flex().relative().w_full().overflow_hidden().child(header);
        if open && n > 0 {
            boxed = boxed.child(
                div()
                    .debug_selector(move || format!("hosting-body-{}", list as usize))
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list_el)
                    .child(Scrollbar::vertical(&scroll)),
            );
        }
        boxed = match share {
            Some(share) => boxed
                .flex_grow(share.weight)
                .flex_shrink_0()
                .flex_basis(px(0.0))
                .min_h(px(share.min)),
            None => boxed.flex_none(),
        };
        boxed = boxed.child(crate::panels::refs::probe(self.drawn.clone(), slot, cx));
        // The list the keys act on: the lines around the section lit (`util::focus_mark`), its
        // header as it always is.
        boxed
            .when(marked, |d| {
                d.child(crate::util::focus_mark::area(format!(
                    "hosting-sec-{}",
                    list as usize
                )))
            })
            .into_any_element()
    }
}

impl HostingSections {
    /// A list body's height for `n` rows when it has the room.
    fn natural_body(n: usize) -> f32 {
        (n.max(1) as f32 * crate::zoom::scale(ROW_H) + crate::zoom::scale(8.0))
            .min(crate::zoom::scale(260.0))
    }

    /// Shares the Refs pane's parts of the height and its lines (`refs/fit.rs`).
    pub(crate) fn with_fitted(
        mut self,
        fitted: crate::panels::refs::fit::Fitted,
        lines: crate::panels::refs::fit::SharedLines,
        drawn: crate::panels::refs::fit::Drawn,
    ) -> Self {
        self.fitted = fitted;
        self.lines = lines;
        self.drawn = drawn;
        self
    }

    /// Every list shown, in order: its key, whether it is open with rows, the body it asks for and the
    /// least it keeps (one row).
    pub(crate) fn stack_items(&self) -> Vec<(u8, bool, f32, f32)> {
        self.visible_lists()
            .into_iter()
            .map(|list| {
                let n = self.rows(list).len();
                let open = !self.closed.contains(&super::key(list)) && n > 0;
                (
                    super::key(list),
                    open,
                    Self::natural_body(n),
                    Self::natural_body(1),
                )
            })
            .collect()
    }

    /// The line above the list at `i` (over the lists shown): a splitter that moves space between the
    /// open sections around it when it can, else the plain hairline.
    fn line_above(&self, i: usize, list: HostingList, skin: &Skin) -> AnyElement {
        let (item, movable, held, pane) = {
            let lines = self.lines.borrow();
            let item = lines.first + i - 1;
            (
                item,
                lines.movable.get(item).copied().unwrap_or(false),
                lines.held == Some(item),
                lines.pane.clone(),
            )
        };
        if !movable {
            return crate::util::splitter::rule(format!("hosting-rule-{}", list as usize), skin)
                .into_any_element();
        }
        crate::util::splitter::grip_bounding(
            format!("hosting-split-{}", list as usize),
            crate::util::splitter::Line::Horizontal,
            held,
            Some(skin.border),
            skin,
        )
        .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
            cx.stop_propagation();
            if let Some(pane) = pane.as_ref() {
                let y = ev.position.y.as_f32();
                let _ = pane.update(cx, |p, cx| p.start_split(item, y, cx));
            }
        })
        .into_any_element()
    }

    /// The root's part of the pane: the sum of its open lists' parts, over the height of the rest.
    fn root_share(&self) -> Option<(f32, f32, f32)> {
        let fitted = self.fitted.borrow();
        let lists = self.visible_lists();
        let (mut weight, mut min, mut fixed) = (0.0, 0.0, 0.0);
        for (i, list) in lists.iter().enumerate() {
            if i > 0 {
                fixed += crate::zoom::scale(crate::util::splitter::GRIP);
            }
            let slot = crate::panels::refs::fit::Slot::Hosting(super::key(*list));
            match fitted.get(&slot) {
                Some(share) => {
                    weight += share.weight;
                    min += share.min;
                }
                None => fixed += crate::zoom::scale(crate::panels::refs::fit::HEAD),
            }
        }
        (weight > 0.0).then_some((weight, fixed, fixed + min))
    }
}

impl Render for HostingSections {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_hints(window, cx);
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        // A part of the Refs pane's stack (`refs/fit.rs`): grows by its open lists' sizes from the height of
        // its folded lists and lines.
        let share = self.root_share();
        let mut col = v_flex()
            .id("hosting-sections")
            .map(|d| match share {
                Some((weight, fixed, min)) => d
                    .flex_grow(weight)
                    .flex_shrink_0()
                    .flex_basis(px(fixed))
                    .min_h(px(min)),
                None => d.flex_none(),
            })
            .w_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &RowUp, _, cx| {
                let n = crate::commands::count::take(cx);
                this.move_selection(-n, cx)
            }))
            .on_action(cx.listener(|this, _: &RowDown, _, cx| {
                let n = crate::commands::count::take(cx);
                this.move_selection(n, cx)
            }))
            .on_action(cx.listener(|this, _: &Activate, window, cx| this.activate(window, cx)))
            .on_action(cx.listener(|this, _: &Collapse, _, cx| this.set_fold(true, cx)))
            .on_action(cx.listener(|this, _: &Expand, _, cx| this.set_fold(false, cx)));
        // No box around the lists: each spans the Refs pane under a hairline (the Refs sections' last
        // splitter is the line above the first one). The list the keys act on wears the focus mark.
        for (i, list) in self.visible_lists().into_iter().enumerate() {
            if i > 0 {
                col = col.child(self.line_above(i, list, &skin));
            }
            col = col.child(self.section_box(list, focused, &skin, cx));
        }
        col.children(
            self.combo
                .as_ref()
                .map(|o| crate::combo_popup::overlay(&o.view, window, cx)),
        )
    }
}

#[allow(dead_code)]
fn _unused(_: PrGroup, _: Cursor) {}
