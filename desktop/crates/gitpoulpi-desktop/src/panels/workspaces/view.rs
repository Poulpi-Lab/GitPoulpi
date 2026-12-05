//! Drawing the Workspaces tab: the buttons, the hint, one row per workspace (folded or with its
//! repositories under it), the message line and the walk's progress with its cancel cross.

use crate::zoom::zpx;
use gitpoulpi_app::home_workspaces::{WsAction, WsEntry, WsRepo, WsRow};
use gitpoulpi_app::keymap::Action;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::workspaces as m;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{WorkspacesView, CONTEXT};
use crate::theme::Skin;

/// The colour a workspace's dot wears: a theme role by name (the accent for none or an unknown name).
pub fn color_of(skin: &Skin, name: Option<&str>) -> Hsla {
    match name.unwrap_or("accent") {
        "green" => skin.success,
        "yellow" => skin.warning,
        "red" => skin.danger,
        "blue" => skin.info,
        "purple" => skin.stash,
        _ => skin.accent,
    }
}

impl WorkspacesView {
    fn small(
        &self,
        id: (&'static str, usize),
        label: &str,
        skin: &Skin,
        on: impl Fn(&mut Self, &gpui_kit::ClickEvent, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (hover, border) = (skin.hover, skin.border);
        div()
            .id(id)
            .flex_none()
            .px_2()
            .h(zpx(20.0))
            .flex()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(border)
            .text_xs()
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(label.to_string())
            .on_click(cx.listener(move |this, ev, window, cx| {
                cx.stop_propagation();
                on(this, ev, window, cx)
            }))
            .into_any_element()
    }

    fn big_button(
        &self,
        id: &'static str,
        label: String,
        key: String,
        skin: &Skin,
        on: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, hover, muted) = (skin.border, skin.hover, skin.muted);
        h_flex()
            .id(id)
            .flex_none()
            .h(zpx(26.0))
            .px_2()
            .gap_2()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(border)
            .text_sm()
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(label)
            .when(!key.is_empty(), |d| {
                d.child(div().text_xs().text_color(muted).child(key))
            })
            .on_click(cx.listener(move |this, _, window, cx| on(this, window, cx)))
            .into_any_element()
    }

    fn toolbar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let km = gitpoulpi_app::keymap::current();
        let key = |a: Action| km.shown(a).to_string();
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap_2()
            .p_2()
            .items_center()
            .child(self.big_button(
                "ws-new",
                m::BTN_NEW.get().to_string(),
                key(Action::HomeWsNew),
                skin,
                |this, window, cx| this.form_new(window, cx),
                cx,
            ))
            .child(self.big_button(
                "ws-from-tabs",
                m::BTN_FROM_TABS.get().to_string(),
                key(Action::HomeWsFromTabs),
                skin,
                |this, window, cx| this.form_from_tabs(window, cx),
                cx,
            ))
            .child(div().flex_1())
            .child(self.big_button(
                "ws-collapse",
                msg::home::COLLAPSE_ALL.get().to_string(),
                key(Action::HomeCollapseAll),
                skin,
                |this, _, cx| {
                    this.page.set_all(false);
                    cx.notify();
                },
                cx,
            ))
            .child(self.big_button(
                "ws-expand",
                msg::home::EXPAND_ALL.get().to_string(),
                key(Action::HomeExpandAll),
                skin,
                |this, _, cx| {
                    this.page.set_all(true);
                    cx.notify();
                },
                cx,
            ))
            .into_any_element()
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.page.selected = ix;
        self.page.follow = true;
        cx.notify();
    }

    fn workspace_row(
        &self,
        ix: usize,
        entry: &WsEntry,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sel, hover, text, muted, accent, warning) = (
            skin.selection,
            skin.hover,
            skin.text,
            skin.muted,
            skin.accent,
            skin.warning,
        );
        let open = self.page.expanded.contains(&entry.id);
        let active = self.page.active.as_deref() == Some(entry.id.as_str());
        let missing = entry.missing().count();
        let id = entry.id.clone();
        let (id_open, id_edit, id_menu, id_click, id_right) =
            (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
        let hovered = self.hover == Some(ix);
        h_flex()
            .id(("ws-row", ix))
            .h(zpx(30.0))
            .px_3()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .text_sm()
            .when(selected, |d| d.bg(sel))
            .when(!selected && hovered, |d| d.bg(hover))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                let next = on.then_some(ix);
                if this.hover != next {
                    this.hover = next;
                    cx.notify();
                }
            }))
            .child(div().flex_none().text_color(accent).child(if open {
                "\u{25BE}"
            } else {
                "\u{25B8}"
            }))
            .child(
                div()
                    .flex_none()
                    .text_color(color_of(skin, entry.color.as_deref()))
                    .child("\u{25CF}"),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .items_center()
                    .overflow_hidden()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(text)
                            .child(entry.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(m::repo_count(entry.repos.len() as u64)),
                    )
                    .when(missing > 0, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(warning)
                                .child(m::missing_count(missing as u64)),
                        )
                    })
                    .when_some(entry.profile.clone(), |d, p| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(muted)
                                .child(m::profile_label(p)),
                        )
                    })
                    .when(active, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(m::ACTIVE.get()),
                        )
                    }),
            )
            .child(self.small(
                ("ws-open", ix),
                msg::home::ROW_OPEN.get(),
                skin,
                move |this, _, window, cx| {
                    this.select(ix, cx);
                    this.run_action(
                        WsAction::Open(id_open.clone()),
                        window.mouse_position(),
                        window,
                        cx,
                    )
                },
                cx,
            ))
            .child(self.small(
                ("ws-edit", ix),
                m::ROW_EDIT.get(),
                skin,
                move |this, _, window, cx| {
                    this.select(ix, cx);
                    this.run_action(
                        WsAction::Edit(id_edit.clone()),
                        window.mouse_position(),
                        window,
                        cx,
                    )
                },
                cx,
            ))
            .child(self.small(
                ("ws-menu", ix),
                "\u{22EE}",
                skin,
                move |this, ev, window, cx| {
                    this.select(ix, cx);
                    let action = WsAction::Menu {
                        id: id_menu.clone(),
                        repo: None,
                    };
                    this.run_action(action, ev.position(), window, cx)
                },
                cx,
            ))
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.select(ix, cx);
                    if ev.click_count() >= 2 {
                        this.activate_selected(window, cx);
                    } else {
                        // A click on a workspace's row folds it.
                        this.page.toggle(&id_click);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                    this.select(ix, cx);
                    let action = WsAction::Menu {
                        id: id_right.clone(),
                        repo: None,
                    };
                    this.run_action(action, ev.position, window, cx);
                }),
            )
            .into_any_element()
    }

    fn repo_row(
        &self,
        ix: usize,
        entry: &WsEntry,
        repo: &WsRepo,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sel, hover, text, muted, warning) = (
            skin.selection,
            skin.hover,
            skin.text,
            skin.muted,
            skin.warning,
        );
        let id = entry.id.clone();
        let path = repo.path.clone();
        let can_clone = !repo.present && repo.remote.is_some();
        let hovered = self.hover == Some(ix);
        let first = if repo.present {
            msg::home::ROW_OPEN.get()
        } else {
            m::ROW_LOCATE.get()
        };
        let (p_first, p_clone, p_remove, p_menu, p_right) = (
            path.clone(),
            path.clone(),
            path.clone(),
            path.clone(),
            path.clone(),
        );
        let (i_first, i_clone, i_remove, i_menu, i_right) =
            (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
        let present = repo.present;
        h_flex()
            .id(("ws-row", ix))
            .h(zpx(28.0))
            .pl(zpx(44.0))
            .pr_3()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .text_sm()
            .when(selected, |d| d.bg(sel))
            .when(!selected && hovered, |d| d.bg(hover))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                let next = on.then_some(ix);
                if this.hover != next {
                    this.hover = next;
                    cx.notify();
                }
            }))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .items_center()
                    .overflow_hidden()
                    .child(
                        div()
                            .w(zpx(150.0))
                            .flex_none()
                            .truncate()
                            .text_color(if repo.present { text } else { muted })
                            .child(repo.name.clone()),
                    )
                    .when(!repo.present, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(warning)
                                .child(m::MISSING.get()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(crate::panels::home::short_path(&repo.path)),
                    ),
            )
            .child(self.small(
                ("ws-first", ix),
                first,
                skin,
                move |this, _, window, cx| {
                    this.select(ix, cx);
                    let action = if present {
                        WsAction::OpenRepo(p_first.clone())
                    } else {
                        WsAction::Locate {
                            id: i_first.clone(),
                            path: p_first.clone(),
                        }
                    };
                    this.run_action(action, window.mouse_position(), window, cx)
                },
                cx,
            ))
            .when(can_clone, |d| {
                d.child(self.small(
                    ("ws-clone", ix),
                    m::ROW_CLONE.get(),
                    skin,
                    move |this, _, window, cx| {
                        this.select(ix, cx);
                        let action = WsAction::CloneRepo {
                            id: i_clone.clone(),
                            path: p_clone.clone(),
                        };
                        this.run_action(action, window.mouse_position(), window, cx)
                    },
                    cx,
                ))
            })
            .child(self.small(
                ("ws-remove", ix),
                msg::home::ROW_REMOVE.get(),
                skin,
                move |this, _, window, cx| {
                    this.select(ix, cx);
                    let action = WsAction::RemoveRepo {
                        id: i_remove.clone(),
                        path: p_remove.clone(),
                    };
                    this.run_action(action, window.mouse_position(), window, cx)
                },
                cx,
            ))
            .child(self.small(
                ("ws-menu", ix),
                "\u{22EE}",
                skin,
                move |this, ev, window, cx| {
                    this.select(ix, cx);
                    let action = WsAction::Menu {
                        id: i_menu.clone(),
                        repo: Some(p_menu.clone()),
                    };
                    this.run_action(action, ev.position(), window, cx)
                },
                cx,
            ))
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.select(ix, cx);
                    if ev.click_count() >= 2 {
                        this.activate_selected(window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                    this.select(ix, cx);
                    let action = WsAction::Menu {
                        id: i_right.clone(),
                        repo: Some(p_right.clone()),
                    };
                    this.run_action(action, ev.position, window, cx);
                }),
            )
            .into_any_element()
    }

    /// The footer, the terminal UI's (`workspaces::footer`): the walk's progress (with its cancel cross) or
    /// a message when there is one, else the keys (`Enter open  n new  e edit  x delete/remove  F fetch all
    /// P pull all  . menu  Esc back to tab`); the Activity button at its right end.
    fn status_line(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (muted, accent, warning, border) = (skin.muted, skin.accent, skin.warning, skin.border);
        let line = self.message.clone().or_else(|| self.page.progress.clone());
        let progress_only = self.message.is_none() && self.page.progress.is_some();
        h_flex()
            .id("ws-footer")
            .debug_selector(|| "ws-footer".into())
            .flex_none()
            .min_h(zpx(24.0))
            .px(zpx(12.0))
            .gap(zpx(14.0))
            .items_center()
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .map(|d| match line {
                Some(text) => d
                    .child(
                        div()
                            .text_color(if progress_only { accent } else { warning })
                            .child(text),
                    )
                    .when(self.page.progress.is_some(), |d| {
                        d.child(
                            div()
                                .id("ws-cancel")
                                .text_color(accent)
                                .cursor_pointer()
                                .child("\u{00D7}")
                                .on_click(cx.listener(|this, _, _, cx| this.cancel_job(cx))),
                        )
                    }),
                None => d.children(footer_hints().into_iter().map(|(key, what)| {
                    h_flex()
                        .debug_selector({
                            let key = key.clone();
                            move || format!("ws-hint-{key}")
                        })
                        .gap(zpx(4.0))
                        .child(div().text_color(accent).child(key))
                        .child(div().text_color(muted).child(what))
                })),
            })
            .child(div().flex_1())
            .child(crate::panels::activity::status_button(
                "ws-activity",
                crate::panels::activity::unread_errors(cx),
                cx,
            ))
            .into_any_element()
    }
}

/// The Workspaces footer's keys, the terminal UI's (an unbound action has no key to advertise).
pub fn footer_hints() -> Vec<(String, String)> {
    let km = gitpoulpi_app::keymap::current();
    let mut hints = vec![(
        "Enter".to_string(),
        msg::dialog::HINT_OPEN.get().to_string(),
    )];
    for (action, what) in [
        (Action::HomeWsNew, m::HINT_NEW.get()),
        (Action::HomeWsEdit, m::HINT_EDIT.get()),
        (Action::HomeCloseRepo, m::HINT_DELETE_REMOVE.get()),
        (Action::HomeWsFetch, m::HINT_FETCH.get()),
        (Action::HomeWsPull, m::HINT_PULL.get()),
        (Action::GlobalContextMenu, msg::home::HINT_MENU.get()),
    ] {
        let shown = km.shown(action);
        if !shown.is_empty() {
            hints.push((shown.to_string(), what.to_string()));
        }
    }
    hints.push(("Esc".to_string(), msg::home::HINT_BACK.get().to_string()));
    hints
}

impl Render for WorkspacesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let rows = self.page.rows();
        let selected = self.page.selected;
        let mut list = v_flex();
        if self.page.entries.is_empty() {
            list = list.child(
                div()
                    .px_3()
                    .py_2()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(m::EMPTY.get())),
            );
        }
        for (ix, row) in rows.iter().enumerate() {
            let el = match *row {
                WsRow::Workspace(i) => {
                    let entry = self.page.entries[i].clone();
                    self.workspace_row(ix, &entry, ix == selected, &skin, cx)
                }
                WsRow::Empty(_) => div()
                    .id(("ws-empty", ix))
                    .h(zpx(26.0))
                    .pl(zpx(44.0))
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(m::EMPTY_WORKSPACE.get()))
                    .into_any_element(),
                WsRow::Repo { ws, repo } => {
                    let entry = self.page.entries[ws].clone();
                    let r = entry.repos[repo].clone();
                    self.repo_row(ix, &entry, &r, ix == selected, &skin, cx)
                }
            };
            list = list.child(el);
        }
        if self.page.follow {
            self.page.follow = false;
            self.scroll.scroll_to_item(selected);
        }
        // Rows the list has room for, for the paging keys.
        self.page.list_height =
            ((window.viewport_size().height.as_f32() - 140.0) / 30.0).max(3.0) as usize;
        v_flex()
            .id("workspaces")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let ks = &ev.keystroke;
                    if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                        return;
                    }
                    if this.key(ks.key.as_str(), window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            // The terminal UI's page title row.
            .child(
                div()
                    .id("ws-title")
                    .debug_selector(|| "ws-title".into())
                    .flex_none()
                    .px_3()
                    .pt_2()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(m::PAGE_WORKSPACES.get()),
            )
            .child(self.toolbar(&skin, cx))
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(m::PAGE_HINT.get())),
            )
            .child(
                div()
                    .id("ws-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_t_1()
                    .border_color(skin.border)
                    .child(list),
            )
            .child(self.status_line(&skin, cx))
    }
}
