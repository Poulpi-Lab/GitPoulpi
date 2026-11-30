//! Drawing the Settings view: the page list, the search field, the rows with their controls.

use crate::zoom::zpx;
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_i18n::msg::{keys_page, settings_screen as screen};
use gpui_kit::component::{checkbox::Checkbox, h_flex, input::Input, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::edit::Edit;
use super::keys_page::KeyRow;
use super::model::Item;
use super::view::{SettingsView, Vis, CONTEXT};
use crate::theme::Skin;

/// A small bordered button.
pub(super) fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    on: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .px_2()
        .h(zpx(24.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .border_1()
        .border_color(if on { skin.accent } else { skin.border })
        .text_sm()
        .text_color(skin.text)
        .cursor_pointer()
        .when(on, |d| d.bg(skin.selection))
        .hover(|d| d.bg(skin.hover))
        .child(label)
}

impl SettingsView {
    fn control(&self, ix: usize, item: &Item, skin: &Skin, me: &WeakEntity<Self>) -> AnyElement {
        let Some(key) = item.key.clone() else {
            return match &item.row.control {
                Control::Info(text) => muted(text.clone(), skin),
                _ => div().into_any_element(),
            };
        };
        let row = &item.row;
        if row.coming.is_some() {
            return muted(row.value_text(|t| t.to_string()), skin);
        }
        match &row.control {
            Control::Toggle(on) => {
                let (me, key, on) = (me.clone(), key, *on);
                Checkbox::new(("set-toggle", ix))
                    .checked(on)
                    .on_click(move |_, window, cx| {
                        let key = key.clone();
                        let _ = me.update(cx, |v, cx| v.edit(&key, Edit::Toggle(!on), window, cx));
                    })
                    .into_any_element()
            }
            Control::Choice { options, index } if options.len() <= 4 => {
                let mut group = h_flex().gap_1();
                for (j, raw) in options.iter().enumerate() {
                    let (me, key) = (me.clone(), key.clone());
                    group = group.child(
                        button(
                            ("set-seg", ix * 100 + j),
                            row.option_label(raw),
                            j == *index,
                            skin,
                        )
                        .on_click(move |_, window, cx| {
                            let key = key.clone();
                            let _ = me.update(cx, |v, cx| v.edit(&key, Edit::Index(j), window, cx));
                        }),
                    );
                }
                group.into_any_element()
            }
            Control::Choice { .. } | Control::Combo { .. } => {
                let (me, key) = (me.clone(), key.clone());
                let shown = row.value_text(|t| t.to_string());
                let typed = self
                    .inputs
                    .get(&key)
                    .filter(|_| matches!(row.control, Control::Combo { custom: true, .. }));
                h_flex()
                    .gap_1()
                    .when_some(typed, |d, input| {
                        d.child(div().w(zpx(180.0)).child(Input::new(input)))
                    })
                    .child(
                        button(("set-pick", ix), format!("{shown} \u{25BE}"), false, skin)
                            .on_click(move |_, window, cx| {
                                let key = key.clone();
                                let _ = me.update(cx, |v, cx| v.open_picker(&key, window, cx));
                            }),
                    )
                    .into_any_element()
            }
            Control::Area(text) if super::workflow_page::hook_target(item).is_some() => {
                let (me, key) = (me.clone(), key.clone());
                let first = text.lines().next().unwrap_or_default();
                let shown = if first.is_empty() {
                    screen::NOT_SET.get().to_string()
                } else {
                    first.to_string()
                };
                button(("set-hook", ix), shown, false, skin)
                    .on_click(move |_, window, cx| {
                        let key = key.clone();
                        let _ = me.update(cx, |v, cx| {
                            if let Some(t) = v
                                .item_of(&key)
                                .and_then(|(p, i)| v.item(p, i))
                                .and_then(super::workflow_page::hook_target)
                            {
                                v.open_hook_editor(t, window, cx);
                            }
                        });
                    })
                    .into_any_element()
            }
            Control::Text(status) if super::view::is_secret_row(item) => {
                // The key is typed in a masked form and never shown: the row says whether one is stored.
                let me = me.clone();
                button(("set-secret", ix), status.clone(), false, skin)
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| {
                            #[cfg(feature = "ai")]
                            v.open_ai_key_form(window, cx);
                            #[cfg(not(feature = "ai"))]
                            let _ = (v, window, cx);
                        });
                    })
                    .into_any_element()
            }
            Control::Number { .. } | Control::Text(_) | Control::Area(_) => {
                let Some(input) = self.inputs.get(&key) else {
                    return muted(row.value_text(|t| t.to_string()), skin);
                };
                let width = if matches!(row.control, Control::Number { .. }) {
                    110.0
                } else {
                    280.0
                };
                div()
                    .w(px(width))
                    .child(Input::new(input))
                    .into_any_element()
            }
            Control::Quantity { unit, units, .. } => {
                let (me, key) = (me.clone(), key.clone());
                let label = units
                    .get(*unit)
                    .map(|u| u.label.clone())
                    .unwrap_or_default();
                h_flex()
                    .gap_1()
                    .when_some(self.inputs.get(&key), |d, input| {
                        d.child(div().w(zpx(80.0)).child(Input::new(input)))
                    })
                    .child(
                        button(("set-unit", ix), format!("{label} \u{25BE}"), false, skin)
                            .on_click(move |_, window, cx| {
                                let key = key.clone();
                                let _ = me.update(cx, |v, cx| v.open_picker(&key, window, cx));
                            }),
                    )
                    .into_any_element()
            }
            Control::Info(text) => muted(text.clone(), skin),
            Control::Buttons(buttons) => self.buttons_control(ix, &key, buttons, skin, me),
            Control::Chips(chips) => self.chips_control(ix, &key, chips, skin, me),
            _ => muted(row.value_text(|t| t.to_string()), skin),
        }
    }

    fn item_line(
        &self,
        ix: usize,
        item: &Item,
        selected: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let row = &item.row;
        if matches!(row.control, Control::Heading) {
            return div()
                .px_3()
                .pt(zpx(14.0))
                .pb_1()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(skin.accent)
                .child(SharedString::from(row.label.clone()))
                .into_any_element();
        }
        let select = {
            let me = me.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |v, cx| v.select(ix, cx));
            }
        };
        let mut notes = v_flex().gap_0p5();
        if let Some(help) = &row.help {
            notes = notes.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(help.clone())),
            );
        }
        if let Some(warn) = &row.warning {
            notes = notes.child(
                div()
                    .text_xs()
                    .text_color(if row.danger {
                        skin.danger
                    } else {
                        skin.warning
                    })
                    .child(SharedString::from(warn.clone())),
            );
        }
        if !row.live {
            notes = notes.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(screen::NOT_WIRED.get()),
            );
        }
        h_flex()
            .id(("set-row", ix))
            .w_full()
            .px_3()
            .py_1()
            .gap_3()
            .items_start()
            .text_sm()
            .text_color(skin.text)
            .when(selected, |d| d.bg(skin.selection))
            .hover(|d| d.bg(skin.hover))
            .child(
                v_flex()
                    .w(zpx(330.0))
                    .flex_none()
                    .gap_0p5()
                    .child(div().child(SharedString::from(row.label.clone())))
                    .child(notes),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .child(self.control(ix, item, skin, me)),
            )
            .on_click(select)
            .into_any_element()
    }

    fn binding_line(
        &self,
        ix: usize,
        b: usize,
        row: &KeyRow,
        selected: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let keys = if row.keys.is_empty() {
            keys_page::UNBOUND.get().to_string()
        } else {
            row.keys.clone()
        };
        let (m1, m2, m3) = (me.clone(), me.clone(), me.clone());
        h_flex()
            .id(("set-bind", ix))
            .w_full()
            .h(zpx(28.0))
            .px_3()
            .gap_3()
            .items_center()
            .text_sm()
            .text_color(skin.text)
            .when(selected, |d| d.bg(skin.selection))
            .hover(|d| d.bg(skin.hover))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(SharedString::from(row.label.clone())),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(row.id.clone())),
            )
            .child(
                div()
                    .flex_none()
                    .w(zpx(170.0))
                    .truncate()
                    .text_right()
                    .when(row.modified, |d| d.text_color(skin.accent))
                    .child(SharedString::from(keys)),
            )
            .when(selected, |d| {
                d.child(
                    button(
                        ("set-rebind", b),
                        keys_page::HINT_REBIND.get().to_string(),
                        false,
                        skin,
                    )
                    .on_click(move |_, window, cx| {
                        let _ = m1.update(cx, |v, cx| super::keys_page::rebind(v, b, window, cx));
                    }),
                )
                .child(
                    button(
                        ("set-reset", b),
                        keys_page::RESET_BUTTON.get().to_string(),
                        false,
                        skin,
                    )
                    .on_click(move |_, window, cx| {
                        let _ = m2.update(cx, |v, cx| super::keys_page::reset(v, b, window, cx));
                    }),
                )
            })
            .on_click(move |ev, window, cx| {
                let _ = m3.update(cx, |v, cx| {
                    v.select(ix, cx);
                    if ev.click_count() >= 2 {
                        super::keys_page::rebind(v, b, window, cx);
                    }
                });
            })
            .into_any_element()
    }
}

fn muted(text: String, skin: &Skin) -> AnyElement {
    div()
        .text_sm()
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_if_stale(window, cx);
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let vis = self.visible();

        // The section menu is a plain list as in the terminal UI: group headers, then one row per
        // page, the selected one highlighted (no frames around the items).
        let mut sidebar = v_flex().debug_selector(|| "settings-pages".into()).pb_2();
        sidebar = sidebar.child(
            div()
                .debug_selector(|| "settings-group-global".into())
                .child(group_header(screen::PREFERENCES.get(), &skin, false)),
        );
        let mut in_repo_group = false;
        for (n, page) in self.pages().into_iter().enumerate() {
            // The repository's pages sit under their own header (as in the terminal UI): the global AI
            // page and the repository's one carry the same title.
            if page.is_repo_scoped() && !in_repo_group {
                in_repo_group = true;
                // A separator and room set the two groups apart; the repository's name sits under
                // its header, as in the terminal UI.
                let label = self.repo_label().map(|l| screen::repo_line(l).to_string());
                sidebar = sidebar.child(
                    v_flex()
                        .debug_selector(|| "settings-group-repo".into())
                        .mt_3()
                        .border_t_1()
                        .border_color(skin.border)
                        .child(group_header(screen::REPO_SPECIFIC.get(), &skin, true))
                        .children(label.map(|l| {
                            div()
                                .px_5()
                                .pb_1()
                                .text_xs()
                                .truncate()
                                .text_color(skin.text)
                                .child(SharedString::from(l))
                        })),
                );
            }
            let me = me.clone();
            let on = self.query().is_empty() && page == self.page();
            sidebar = sidebar.child(
                div()
                    .id(("set-page", n))
                    .debug_selector(move || format!("settings-page-{n}"))
                    .w_full()
                    .h(zpx(26.0))
                    .pl_6()
                    .pr_3()
                    .flex()
                    .items_center()
                    .truncate()
                    .text_sm()
                    .cursor_pointer()
                    .text_color(if on { skin.text } else { skin.muted })
                    .when(on, |d| d.bg(skin.selection))
                    .hover(|d| d.bg(skin.hover).text_color(skin.text))
                    .child(page_title(page))
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| v.set_page(page, window, cx));
                    }),
            );
        }

        let mut list = v_flex()
            .id("settings-rows")
            .debug_selector(|| "settings-rows".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pb_3();
        for (ix, v) in vis.iter().enumerate() {
            let selected = ix == self.selected;
            list = list.child(match v {
                Vis::Tag(page) => div()
                    .px_3()
                    .pt(zpx(12.0))
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(skin.accent)
                    .child(if page.is_repo_scoped() {
                        screen::page_title_repo(page.title())
                    } else {
                        page_title(*page)
                    })
                    .into_any_element(),
                Vis::Item(p, i) => match self.item(*p, *i) {
                    Some(item) => self.item_line(ix, item, selected, &skin, &me),
                    None => div().into_any_element(),
                },
                Vis::List(_) => self.list_block(ix, selected, &skin, &me),
                Vis::Binding(b) => match self.bindings.get(*b) {
                    Some(row) => self.binding_line(ix, *b, row, selected, &skin, &me),
                    None => div().into_any_element(),
                },
            });
        }
        if vis.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(screen::SEARCH_NONE.get()),
            );
        }

        let message = self.message().cloned();
        let results = self.auth_results().to_vec();
        let results_panel = (!results.is_empty() && self.page() == Page::RepoAuth).then(|| {
            let me = me.clone();
            let mut lines = v_flex().gap_0p5().flex_1().min_w_0();
            lines = lines.child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(gitpoulpi_i18n::msg::repo_auth::RESULTS_TITLE.get()),
            );
            for line in results {
                lines = lines.child(div().text_xs().child(SharedString::from(line)));
            }
            h_flex()
                .id("auth-results")
                .w_full()
                .max_h(zpx(200.0))
                .overflow_y_scroll()
                .px_3()
                .py_2()
                .gap_2()
                .items_start()
                .border_t_1()
                .border_color(skin.border)
                .child(lines)
                .child(
                    button("auth-results-close", "\u{2715}".to_string(), false, &skin).on_click(
                        move |_, _, cx| {
                            let _ = me.update(cx, |v, cx| v.close_auth_results(cx));
                        },
                    ),
                )
        });
        v_flex()
            .debug_selector(|| "settings-root".into())
            .overflow_hidden()
            .key_context(CONTEXT)
            .track_focus(&gpui_kit::Focusable::focus_handle(self, cx))
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .child(
                h_flex()
                    .px_3()
                    .h(zpx(34.0))
                    .flex_none()
                    .gap_3()
                    .items_center()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .flex_1()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(screen::PREFERENCES.get()),
                    )
                    .child(
                        div()
                            .id("settings-close")
                            .debug_selector(|| "settings-close".into())
                            .px_2()
                            .rounded(zpx(3.0))
                            .cursor_pointer()
                            .hover(|d| d.bg(skin.hover))
                            .child("\u{2715}")
                            .on_click(|_, window, cx| {
                                super::request_close(window, cx);
                            }),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .debug_selector(|| "settings-left".into())
                            .w(zpx(230.0))
                            .flex_none()
                            .h_full()
                            .bg(skin.side_bg)
                            .border_r_1()
                            .border_color(skin.border)
                            .child(
                                div()
                                    .debug_selector(|| "settings-search".into())
                                    .flex_none()
                                    .p_2()
                                    .child(Input::new(&self.search).cleanable(true)),
                            )
                            .child(
                                div()
                                    .id("settings-sidebar")
                                    .debug_selector(|| "settings-sidebar".into())
                                    .overflow_y_scroll()
                                    .flex_1()
                                    .min_h_0()
                                    .child(sidebar),
                            ),
                    )
                    .child(list),
            )
            .children(results_panel)
            .child(
                div()
                    .debug_selector(|| "settings-hint".into())
                    .h(zpx(26.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(skin.border)
                    .text_xs()
                    .text_color(match &message {
                        Some(m) if m.error => skin.danger,
                        _ => skin.muted,
                    })
                    .child(SharedString::from(
                        message
                            .map(|m| m.text)
                            .unwrap_or_else(|| screen::SEARCH_HINT.get().to_string()),
                    )),
            )
    }
}

/// A group header of the section menu (muted, bold, as the terminal UI draws it).
fn group_header(text: &str, skin: &Skin, repo: bool) -> gpui_kit::Div {
    div()
        .px_3()
        .pt(zpx(10.0))
        .pb_1()
        .text_xs()
        .font_weight(gpui_kit::FontWeight::BOLD)
        .text_color(if repo { skin.accent } else { skin.text })
        .child(SharedString::from(text.to_string()))
}

fn page_title(page: Page) -> String {
    page.title().to_string()
}
