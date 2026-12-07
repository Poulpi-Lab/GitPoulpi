//! Drawing the pieces of the list pages: the master list with its buttons (a click selects, a drag
//! reorders), and the button and chip rows of the detail.

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_app::settings::lists::{AddKind, Mark};
use gitpoulpi_app::settings::Btn;
use gitpoulpi_i18n::msg::list_editor as t;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window,
};

use super::edit::Edit;
use super::layout::cells;
use super::own::ListCmd;
use super::render::button;
use super::view::SettingsView;
use crate::theme::Skin;

/// What a dragged list row carries.
#[derive(Clone)]
struct DragItem {
    from: usize,
    label: SharedString,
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

impl SettingsView {
    /// The master list of the shown page, with its buttons.
    pub(super) fn list_block(
        &self,
        ix: usize,
        cursor: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let Some(pane) = self.list_pane() else {
            return div().into_any_element();
        };
        let mut rows = v_flex().gap_0p5();
        if pane.spec.items.is_empty() {
            rows = rows.child(
                div()
                    .px_2()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(t::EMPTY.get()),
            );
        }
        for (i, item) in pane.spec.items.iter().enumerate() {
            let on = i == pane.selected;
            let sub = match &item.mark {
                Mark::Problem(why) => Some(why.clone()),
                _ => item.sub.clone(),
            };
            let tag = match item.mark {
                Mark::Default => "\u{2605} ",
                Mark::Active => "\u{25cf} ",
                _ => "",
            };
            let (m_click, m_drop) = (me.clone(), me.clone());
            let new_group = item
                .group
                .as_ref()
                .is_some_and(|g| i == 0 || pane.spec.items[i - 1].group.as_ref() != Some(g));
            if let (true, Some(group)) = (new_group, item.group.clone()) {
                // The terminal UI's group line (`list_editor.rs`): bold, dim.
                rows = rows.child(
                    crate::weight::set(div(), format!("set-list-group-{i}"), true)
                        .px_2()
                        .pt_1()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(SharedString::from(group)),
                );
            }
            let label = SharedString::from(format!("{tag}{}", item.label));
            let ghost = label.clone();
            rows = rows.child(
                h_flex()
                    // The list wears one badge, on its selected row (the terminal UI's `nav_hits`).
                    .when(on, |d| {
                        use crate::commands::dialog_badges::NavSpot as _;
                        d.nav_spot_ranked(crate::commands::dialog_badges::rank::LIST)
                    })
                    .id(("set-list-row", i))
                    .w_full()
                    .h(zpx(28.0))
                    .px_2()
                    .gap_2()
                    .items_center()
                    .rounded(zpx(3.0))
                    .text_sm()
                    .text_color(if matches!(item.mark, Mark::Problem(_)) {
                        skin.warning
                    } else {
                        skin.text
                    })
                    .cursor_pointer()
                    .when(on, |d| d.bg(skin.selection))
                    .hover(|d| d.bg(skin.hover))
                    .on_click(move |_, _, cx| {
                        let _ = m_click.update(cx, |v, cx| {
                            v.focus_list_line(cx);
                            v.select_list_item(i, cx);
                        });
                    })
                    .when(pane.spec.reorder, |d| {
                        let accent = skin.accent;
                        d.grab_drag(
                            DragItem {
                                from: i,
                                label: ghost.clone(),
                            },
                            |d, _, _, cx| {
                                let g = d.label.clone();
                                cx.new(|_| Ghost(g))
                            },
                        )
                        .drag_over::<DragItem>(move |s, _, _, _| {
                            s.border_t_2().border_color(accent)
                        })
                        .on_drop(move |d: &DragItem, window, cx| {
                            let (from, to) = (d.from, i);
                            let _ = m_drop.update(cx, |v, cx| {
                                v.move_list_item(from, to, window, cx);
                            });
                        })
                    })
                    .child(div().flex_1().truncate().child(label))
                    .when_some(sub, |d, text| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(SharedString::from(text)),
                        )
                    }),
            );
        }
        let cmd = |id: &'static str, label: String, cmd: ListCmd| {
            let enabled = self.list_can(cmd);
            let me = me.clone();
            // The list's buttons that can run wear badges after its row (the terminal UI's `nav_hits`).
            let rank = enabled.then_some(crate::commands::dialog_badges::rank::LIST);
            super::render::button_ranked((id, ix), label, false, skin, rank)
                .when(!enabled, |d| d.opacity(0.4).cursor_default())
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |v, cx| {
                        v.focus_list_line(cx);
                        v.list_command(cmd, window, cx)
                    });
                })
        };
        let spec = &pane.spec;
        v_flex()
            .id(("set-list", ix))
            .w_full()
            .h_full()
            .min_h_0()
            .pr_2()
            .pb_2()
            .gap_1()
            .child(
                // The list's title sits in the top border of its box, as the terminal draws it.
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .mt(zpx(10.0))
                    .child(
                        div()
                            .id(("set-list-box", ix))
                            .debug_selector(|| "set-list-box".into())
                            .size_full()
                            .overflow_y_scroll()
                            .p_1()
                            .pt(zpx(10.0))
                            .rounded(zpx(3.0))
                            // The room of the border, which the titled frame beside the box draws (so it
                            // does not scroll with the rows).
                            .border_1()
                            .border_color(gpui_kit::transparent_black())
                            .child(rows),
                    )
                    .child(crate::util::titled_frame::border(
                        "set-list-frame",
                        div()
                            .debug_selector(|| "set-list-title".into())
                            .h(zpx(18.0))
                            .px(cells(1))
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(spec.title.clone())),
                        zpx(18.0),
                        cells(1),
                        if cursor {
                            skin.border_focused
                        } else {
                            skin.muted
                        },
                        zpx(3.0),
                    )),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .flex_wrap()
                    .child(cmd(
                        "set-list-add",
                        match spec.add {
                            AddKind::Plain => t::ADD.get().to_string(),
                            AddKind::Menu(_) => format!("{} \u{25BE}", t::ADD.get()),
                        },
                        ListCmd::Add,
                    ))
                    .when(spec.duplicate, |d| {
                        d.child(cmd(
                            "set-list-dup",
                            t::DUPLICATE.get().to_string(),
                            ListCmd::Duplicate,
                        ))
                    })
                    .child(cmd(
                        "set-list-remove",
                        t::REMOVE.get().to_string(),
                        ListCmd::Remove,
                    ))
                    .when(spec.reorder, |d| {
                        d.child(cmd("set-list-up", "\u{2191}".to_string(), ListCmd::MoveUp))
                            .child(cmd(
                                "set-list-down",
                                "\u{2193}".to_string(),
                                ListCmd::MoveDown,
                            ))
                    }),
            )
            .into_any_element()
    }

    /// The inline buttons of a button row.
    pub(super) fn buttons_control(
        &self,
        ix: usize,
        key: &str,
        buttons: &[Btn],
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let mut group = h_flex().gap_1();
        for (j, btn) in buttons.iter().enumerate() {
            let (me, key, enabled) = (me.clone(), key.to_string(), btn.enabled);
            let selector = format!("set-btn-{ix}-{j}");
            group = group.child(
                button(("set-btn", ix * 100 + j), btn.label.clone(), false, skin)
                    .debug_selector(move || selector.clone())
                    .when(!enabled, |d| d.opacity(0.4).cursor_default())
                    .on_click(move |_, window, cx| {
                        if enabled {
                            let _ = me.update(cx, |v, cx| v.press_key(&key, j, window, cx));
                        }
                    }),
            );
        }
        group.into_any_element()
    }

    /// The quick-insert chips of a chips row.
    pub(super) fn chips_control(
        &self,
        ix: usize,
        key: &str,
        chips: &[String],
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let mut group = h_flex().gap_1().flex_wrap();
        for (j, chip) in chips.iter().enumerate() {
            let (me, key) = (me.clone(), key.to_string());
            group = group.child(
                button(("set-chip", ix * 100 + j), chip.clone(), false, skin).on_click(
                    move |_, window, cx| {
                        let key = key.clone();
                        let _ = me.update(cx, |v, cx| v.edit(&key, Edit::Chip(j), window, cx));
                    },
                ),
            );
        }
        group.into_any_element()
    }
}
