//! Drawing what moves between the settings: the sub-tab strip under a page's title (the terminal's
//! `sub_tabs.rs`: `General | Profiles  Alt+Left / Alt+Right`) and the search popup under the search box.

use crate::commands::dialog_badges::NavSpot as _;
use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    deferred, div, AnyElement, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
};

use super::layout::{cells, CELL};
use super::search_popup::VISIBLE_ROWS;
use super::view::{SettingsView, SubTab};
use crate::theme::Skin;

/// The width of the popup in cells (the terminal's 76).
const POPUP_CELLS: usize = 76;

impl SettingsView {
    /// The tab labels of the page in front: General, then the list's name (none when the page shows no
    /// strip: a sub-section with no rows is not listed, and one tab alone is no choice).
    pub(super) fn tab_labels(&self) -> Vec<(SubTab, String)> {
        if !self.shows_tabs() {
            return Vec::new();
        }
        vec![
            (SubTab::General, screen::SECTION_GENERAL.get().to_string()),
            (SubTab::List, self.page().list_tab_title()),
        ]
    }

    /// The strip: the tabs as buttons (the one in front filled with the accent) and the keys muted
    /// after them.
    pub(super) fn tab_strip(&self, skin: &Skin, me: &WeakEntity<Self>) -> AnyElement {
        let front = self.sub_tab();
        let km = gitpoulpi_app::keymap::current();
        let hint = format!(
            "{} / {}",
            km.label(Action::PreferencesPrevTab),
            km.label(Action::PreferencesNextTab)
        );
        let mut row = h_flex()
            .debug_selector(|| "settings-tabs".into())
            .flex_none()
            .h(zpx(24.0))
            .px(cells(1))
            .gap(cells(1))
            .items_center();
        for (n, (tab, label)) in self.tab_labels().into_iter().enumerate() {
            let me = me.clone();
            let on = tab == front;
            row = row.child(
                div()
                    .nav_spot_ranked(crate::commands::dialog_badges::rank::LIST)
                    .id(("set-tab", n))
                    .debug_selector(move || format!("set-tab-{n}"))
                    .px(zpx(CELL))
                    .h(zpx(20.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(skin.accent)
                            .text_color(skin.bg)
                            .font_weight(gpui_kit::FontWeight::BOLD)
                    })
                    .when(!on, |d| {
                        d.bg(skin.side_bg)
                            .text_color(skin.text)
                            .hover(|d| d.bg(skin.hover))
                    })
                    .child(SharedString::from(label))
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| v.set_sub_tab(tab, window, cx));
                    }),
            );
        }
        row.child(
            div()
                .debug_selector(|| "settings-tab-keys".into())
                .text_sm()
                .text_color(skin.muted)
                .child(SharedString::from(hint)),
        )
        .into_any_element()
    }

    /// The right-hand view's first line: the product in bold, what it offers muted (the terminal's
    /// `render_right`).
    pub(super) fn kind_header(&self, skin: &Skin) -> AnyElement {
        use gitpoulpi_config::IntegrationCategory as Cat;
        use gitpoulpi_i18n::msg::integrations as msg;
        let kind = self.integration_kind();
        let blurb = match kind.category() {
            Cat::Hosting => msg::HOSTING_BLURB,
            Cat::IssueTracker => msg::ISSUE_TRACKING_BLURB,
        }
        .get();
        h_flex()
            .debug_selector(|| "settings-kind-header".into())
            .gap(cells(1))
            .items_baseline()
            .text_sm()
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(kind.label().to_string())),
            )
            .child(
                div()
                    .text_color(skin.muted)
                    .child(SharedString::from(blurb.to_string())),
            )
            .into_any_element()
    }

    /// The products' list of the Integrations page: Hosting then Issue trackers, each product with a
    /// dot (filled when a profile is connected) and a count.
    pub(super) fn kind_list(
        &self,
        config: &[gitpoulpi_config::Integration],
        cursor: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        use gitpoulpi_config::IntegrationCategory as Cat;
        use gitpoulpi_i18n::msg::integrations as msg;

        let selected = self.integration_kind();
        let mut col = v_flex()
            .id("settings-kinds")
            .debug_selector(|| "settings-kinds".into())
            .w(cells(28))
            // One cell in from the divider, as the terminal UI's area: the headings there, the rows' band
            // from there, their dot one cell further.
            .pl(cells(1))
            .flex_none();
        let mut prev: Option<Cat> = None;
        for (n, kind) in self.integration_kinds().into_iter().enumerate() {
            let cat = kind.category();
            if prev != Some(cat) {
                let head_id = match cat {
                    Cat::Hosting => "settings-kinds-head-hosting",
                    Cat::IssueTracker => "settings-kinds-head-issues",
                };
                col = col.child(
                    h_flex()
                        .pt(if prev.is_some() { zpx(14.0) } else { zpx(0.0) })
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(skin.muted)
                        .child(
                            div()
                                .debug_selector(move || head_id.into())
                                .child(match cat {
                                    Cat::Hosting => msg::HOSTING_HEAD.get(),
                                    Cat::IssueTracker => msg::ISSUE_TRACKERS_HEAD.get(),
                                }),
                        ),
                );
                prev = Some(cat);
            }
            let mine: Vec<_> = config.iter().filter(|i| i.kind == kind).collect();
            let connected = mine.iter().any(|i| i.user.is_some());
            let badge = if mine.is_empty() {
                String::new()
            } else {
                mine.len().to_string()
            };
            let on = kind == selected;
            let me = me.clone();
            col = col.child(
                h_flex()
                    .nav_spot_ranked(crate::commands::dialog_badges::rank::CONTROL)
                    .id(("set-kind", n))
                    .debug_selector(move || format!("set-kind-{n}"))
                    .h(zpx(22.0))
                    .px(cells(1))
                    .gap(cells(1))
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .text_color(skin.text)
                    .when(on && cursor, |d| d.bg(skin.selection))
                    .when(on && !cursor, |d| d.bg(skin.hover))
                    .hover(|d| d.bg(skin.hover))
                    .child(
                        div()
                            .flex_none()
                            .text_color(if connected { skin.local } else { skin.muted })
                            .child(if connected { "\u{25CF}" } else { "\u{25CB}" }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(SharedString::from(kind.label().to_string())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(skin.muted)
                            .child(SharedString::from(badge)),
                    )
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| {
                            v.focus_list_line(cx);
                            v.select_kind(kind, cx);
                            let _ = window;
                        });
                    }),
            );
        }
        col.into_any_element()
    }

    /// The search popup under the search box while it is open.
    pub(super) fn search_popup_view(
        &self,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> Option<AnyElement> {
        let popup = self.popup()?;
        let mut rows = v_flex()
            .id("settings-popup-rows")
            .max_h(zpx(22.0 * VISIBLE_ROWS as f32))
            .overflow_y_scroll()
            .track_scroll(&self.popup_scroll);
        if popup.hits.is_empty() {
            rows = rows.child(
                div()
                    .h(zpx(22.0))
                    .px(zpx(CELL))
                    .flex()
                    .items_center()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(if self.query().trim().is_empty() {
                        screen::SEARCH_HINT.get()
                    } else {
                        screen::SEARCH_NONE.get()
                    }),
            );
        }
        for (i, hit) in popup.hits.iter().enumerate() {
            let on = i == popup.selected;
            let (m_move, m_click) = (me.clone(), me.clone());
            rows = rows.child(
                h_flex()
                    .id(("set-popup-row", i))
                    .debug_selector(move || format!("set-popup-row-{i}"))
                    .h(zpx(22.0))
                    .flex_none()
                    .px(zpx(CELL))
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .when(on, |d| d.bg(skin.selection))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(hit.label.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(skin.muted)
                            .child(SharedString::from(hit.tail())),
                    )
                    .on_mouse_move(move |_, _, cx| {
                        let _ = m_move.update(cx, |v, cx| v.popup_select(i, cx));
                    })
                    .on_click(move |ev, window, cx| {
                        let _ = m_click.update(cx, |v, cx| {
                            v.popup_select(i, cx);
                            // A click selects; the second click (a double click) jumps, as in the
                            // terminal.
                            if ev.click_count() >= 2 {
                                v.popup_commit(window, cx);
                            }
                        });
                    }),
            );
        }
        let (m_close, m_out) = (me.clone(), me.clone());
        let bounds = self.search_bounds.clone();
        let frame = v_flex()
            .id("settings-popup")
            .debug_selector(|| "settings-popup".into())
            .absolute()
            .top(zpx(34.0))
            .left(zpx(8.0))
            .w(cells(POPUP_CELLS))
            .occlude()
            .bg(skin.bg)
            .border_1()
            .border_color(skin.accent)
            .rounded(zpx(4.0))
            .on_mouse_down_out(move |ev, window, cx| {
                // A click on the search box itself keeps it open.
                if bounds.get().contains(&ev.position) {
                    return;
                }
                let _ = m_out.update(cx, |v, cx| v.close_popup(window, cx));
            })
            .child(
                h_flex()
                    .h(zpx(22.0))
                    .px(zpx(CELL))
                    .justify_between()
                    .items_center()
                    .text_sm()
                    .text_color(skin.text)
                    .child(screen::SEARCH_TITLE.get())
                    .child(
                        div()
                            .id("settings-popup-close")
                            .debug_selector(|| "settings-popup-close".into())
                            .px_1()
                            .cursor_pointer()
                            .hover(|d| d.bg(skin.hover))
                            .child("\u{2715}")
                            .on_click(move |_, window, cx| {
                                let _ = m_close.update(cx, |v, cx| v.close_popup(window, cx));
                            }),
                    ),
            )
            .child(rows);
        Some(deferred(frame).into_any_element())
    }
}
