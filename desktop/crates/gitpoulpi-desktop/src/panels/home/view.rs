//! Drawing the Home tab: the buttons and search row, the sections with their rows, the message line and
//! the status line (the session's jobs with their cancel cross, and the last answer).

use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, input::Input, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, App, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::{KnownRepo, Row, Section};
use super::{HomeEvent, HomeOp, HomeView};
use crate::commands::status;
use crate::theme::Skin;

/// `path` with the home folder as `~`, for the row's last column.
pub fn short_path(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().into_owned();
    match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        Some(home) => {
            let home = home.to_string_lossy().into_owned();
            match text.strip_prefix(home.trim_end_matches(['/', '\\'])) {
                Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
                    format!("~{rest}")
                }
                _ => text,
            }
        }
        None => text,
    }
}

/// The footer's key hints, the terminal UI's: `Enter open  f favorite  x close/remove  . menu  / search
/// Space fold  Esc back to tab  q quit`; an unbound action has no key to advertise.
pub fn footer_hints() -> Vec<(String, String)> {
    let km = gitpoulpi_app::keymap::current();
    let mut hints: Vec<(String, String)> = vec![(
        "Enter".to_string(),
        msg::dialog::HINT_OPEN.get().to_string(),
    )];
    for (action, what) in [
        (Action::HomeFavorite, msg::home::HINT_FAVORITE.get()),
        (Action::HomeCloseRepo, msg::home::HINT_CLOSE_REMOVE.get()),
        (Action::GlobalContextMenu, msg::home::HINT_MENU.get()),
        (Action::HomeSearch, msg::home::HINT_SEARCH.get()),
    ] {
        let shown = km.shown(action);
        if !shown.is_empty() {
            hints.push((shown.to_string(), what.to_string()));
        }
    }
    hints.push(("Space".to_string(), msg::home::HINT_FOLD.get().to_string()));
    hints.push(("Esc".to_string(), msg::home::HINT_BACK.get().to_string()));
    let quit = km.shown(Action::GlobalQuit);
    if !quit.is_empty() {
        hints.push((quit.to_string(), msg::home::HINT_QUIT.get().to_string()));
    }
    hints
}

/// The footer's key hints while the search box has the keyboard, the terminal UI's: `type filter  Enter open
/// best match  Esc clear / leave search`.
pub fn search_footer_hints() -> Vec<(String, String)> {
    vec![
        (
            msg::home::HINT_TYPE.get().to_string(),
            msg::home::HINT_FILTER.get().to_string(),
        ),
        (
            "Enter".to_string(),
            msg::home::HINT_OPEN_BEST.get().to_string(),
        ),
        (
            "Esc".to_string(),
            msg::home::HINT_CLEAR_SEARCH.get().to_string(),
        ),
    ]
}

impl HomeView {
    fn button(
        &self,
        id: &'static str,
        label: String,
        key: &str,
        op: HomeOp,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, hover, muted) = (skin.border, skin.hover, skin.muted);
        h_flex()
            .id(id)
            .debug_selector(move || id.to_string())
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
                d.child(div().text_xs().text_color(muted).child(key.to_string()))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.run(op, window, cx)))
            .into_any_element()
    }

    fn toolbar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let km = gitpoulpi_app::keymap::current();
        let key = |a: Action| km.shown(a).to_string();
        // The terminal UI writes the key in the label: `Browse (b)`.
        let keyed = |label: &str, a: Action| {
            let k = key(a);
            if k.is_empty() {
                label.to_string()
            } else {
                format!("{label} ({k})")
            }
        };
        let browse = self.simple_button(
            "home-browse",
            keyed(msg::home::BTN_BROWSE.get(), Action::HomeBrowse),
            String::new(),
            HomeEvent::Browse,
            skin,
            cx,
        );
        let clone = self.simple_button(
            "home-clone",
            keyed(msg::home::BTN_CLONE.get(), Action::HomeClone),
            String::new(),
            HomeEvent::Clone,
            skin,
            cx,
        );
        let init = self.simple_button(
            "home-init",
            keyed(msg::home::BTN_INIT.get(), Action::HomeInit),
            String::new(),
            HomeEvent::Init,
            skin,
            cx,
        );
        let search = h_flex()
            .id("home-search-row")
            .debug_selector(|| "home-search-row".into())
            .flex_none()
            .px_2()
            .pb_2()
            .items_center()
            .child(
                div()
                    .id("home-search")
                    .debug_selector(|| "home-search".into())
                    .w_full()
                    .max_w(zpx(480.0))
                    .on_key_down(
                        cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "escape" {
                                if this.input.read(cx).value().is_empty() {
                                    this.focus.focus(window, cx);
                                    cx.emit(HomeEvent::Back);
                                } else {
                                    this.input
                                        .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                                }
                                cx.stop_propagation();
                            } else if ev.keystroke.key == "down" && !ev.keystroke.modifiers.shift {
                                // The list's first repository; with nothing found the search keeps the
                                // keyboard.
                                if let Some(first) = this.model.first_repo_row() {
                                    this.model.selected = first;
                                    this.focus.focus(window, cx);
                                    cx.notify();
                                }
                                cx.stop_propagation();
                            }
                        }),
                    )
                    .child(Input::new(&self.input).cleanable(true)),
            );
        // The terminal UI's header: the page title, the buttons (Browse, Clone, Init, then Collapse all and
        // Expand all at the far end), and the search on a line of its own.
        v_flex()
            .flex_none()
            .child(
                // The terminal UI's page title: bold in the text colour.
                crate::weight::set(div().id("home-title"), "home-title", true)
                    .px_3()
                    .pt_2()
                    .child(if self.new_tab {
                        msg::tab_bar::NEW_TAB.get()
                    } else {
                        msg::home::TITLE.get()
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .p_2()
                    .items_center()
                    .child(browse)
                    .child(clone)
                    .child(init)
                    .child(div().flex_1())
                    .child(self.button(
                        "home-collapse",
                        msg::home::COLLAPSE_ALL.get().to_string(),
                        "",
                        HomeOp::CollapseAll,
                        skin,
                        cx,
                    ))
                    .child(self.button(
                        "home-expand",
                        msg::home::EXPAND_ALL.get().to_string(),
                        "",
                        HomeOp::ExpandAll,
                        skin,
                        cx,
                    )),
            )
            .child(search)
            .into_any_element()
    }

    fn simple_button(
        &self,
        id: &'static str,
        label: String,
        key: String,
        event: HomeEvent,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, hover, muted) = (skin.border, skin.hover, skin.muted);
        h_flex()
            .id(id)
            .debug_selector(move || id.to_string())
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
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            .into_any_element()
    }

    fn header_row(
        &self,
        ix: usize,
        section: Section,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = self.model.section_repos(section).len();
        let folded = self.model.collapsed.contains(&section);
        let (sel, accent, muted, hover) = (skin.selection, skin.accent, skin.muted, skin.hover);
        h_flex()
            .id(("home-header", ix))
            .h(zpx(28.0))
            .px_3()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .text_color(accent)
                    .child(if folded { "\u{25B8}" } else { "\u{25BE}" }),
            )
            .child(
                crate::weight::set(div(), format!("home-section-title-{ix}"), true)
                    .child(section.title().to_uppercase()),
            )
            .child(div().text_xs().text_color(muted).child(format!("{count}")))
            .child(div().flex_1())
            .when_some(section.action_label(), |d, label| {
                d.child(
                    div()
                        .id(("home-section-action", ix))
                        .px_2()
                        .text_xs()
                        .text_color(accent)
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .child(label)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            let op = match section {
                                Section::Open => HomeOp::CloseAllTabs,
                                _ => HomeOp::RemoveAllRecent,
                            };
                            this.run(op, window, cx);
                        })),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.selected = ix;
                this.model.toggle_section(section);
                cx.notify();
            }))
            .into_any_element()
    }

    fn repo_row(
        &self,
        ix: usize,
        section: Section,
        known: &KnownRepo,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (sel, hover, text, muted, accent, warning, danger) = (
            skin.selection,
            skin.hover,
            skin.text,
            skin.muted,
            skin.accent,
            skin.warning,
            skin.danger,
        );
        let path = known.path.clone();
        let row = Row::Repo {
            section,
            repo: self
                .model
                .repos
                .iter()
                .position(|r| r.path == known.path)
                .unwrap_or(0),
        };
        let branch = if !known.exists {
            msg::home::GONE_FROM_DISK.get().to_string()
        } else if !known.is_repo {
            msg::home::NOT_A_REPOSITORY.get().to_string()
        } else {
            known
                .branch_label()
                .unwrap_or_else(|| msg::home::UNBORN.get().to_string())
        };
        // `↑1 ↓2 ✎ 4 + 1`, the terminal UI's spelling and colours; `...` while the probe is out.
        let success = skin.success;
        let mut counts: Vec<AnyElement> = Vec::new();
        let mut count = |text: String, color: gpui_kit::Hsla| {
            counts.push(div().text_color(color).child(text).into_any_element());
        };
        match &known.facts {
            Some(f) => {
                if f.ahead > 0 {
                    count(format!("\u{2191}{}", f.ahead), accent);
                }
                if f.behind > 0 {
                    count(format!("\u{2193}{}", f.behind), accent);
                }
                if f.modified > 0 {
                    count(format!("\u{270E} {}", f.modified), warning);
                }
                if f.added > 0 {
                    count(format!("+ {}", f.added), success);
                }
            }
            None if known.available() => count("\u{2026}".to_string(), muted),
            None => {}
        }
        let favorite = known.favorite.is_some();
        let open = known.tab.is_some();
        // The terminal UI's rule: Close on an open row, Remove on Recent and All, and on a Favorite only
        // when its folder is gone.
        let close_label = match section {
            Section::Open => Some(msg::home::ROW_CLOSE.get()),
            Section::Recent | Section::All => Some(msg::home::ROW_REMOVE.get()),
            Section::Favorites if !known.exists => Some(msg::home::ROW_REMOVE.get()),
            Section::Favorites => None,
        };
        let open_label = if open {
            msg::home::ROW_SWITCH.get()
        } else {
            msg::home::ROW_OPEN.get()
        };
        let small = |id: (&'static str, usize), label: &str| {
            div()
                .id(id)
                .debug_selector(move || format!("{}-{}", id.0, id.1))
                .px_2()
                .h(zpx(20.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_xs()
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(label.to_string())
        };
        let (p_star, p_open, p_close, p_menu, p_row) = (
            path.clone(),
            path.clone(),
            path.clone(),
            path.clone(),
            path.clone(),
        );
        h_flex()
            .id(("home-row", ix))
            .h(zpx(30.0))
            .px_3()
            .gap_3()
            .items_center()
            .cursor_pointer()
            .text_sm()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                let next = on.then_some(ix);
                if this.hover != next {
                    this.hover = next;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .id(("home-star", ix))
                    .w(zpx(16.0))
                    .text_color(if favorite { warning } else { muted })
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child(if favorite { "\u{2605}" } else { "\u{2606}" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_favorite(&p_star, cx);
                    })),
            )
            .child(
                div()
                    .debug_selector(move || format!("home-name-{ix}"))
                    .w(zpx(180.0))
                    .truncate()
                    .font_weight(if open {
                        gpui_kit::FontWeight::BOLD
                    } else {
                        gpui_kit::FontWeight::NORMAL
                    })
                    .text_color(if known.available() { text } else { danger })
                    .child(known.name.clone()),
            )
            .child(
                div()
                    .debug_selector(move || format!("home-owner-{ix}"))
                    .w(zpx(140.0))
                    .truncate()
                    .text_color(muted)
                    .child(known.owner_label()),
            )
            .child(
                h_flex()
                    .debug_selector(move || format!("home-branch-{ix}"))
                    .w(zpx(180.0))
                    .gap_1()
                    .items_center()
                    // The terminal UI's colours: a local branch's green, a placeholder (gone, not a
                    // repository, not probed yet) dimmed.
                    .text_color(crate::weight::note_color(
                        &format!("home-branch-{ix}"),
                        if known.available() && known.facts.is_some() {
                            skin.local
                        } else {
                            muted
                        },
                    ))
                    .when(known.available(), |d| {
                        d.child(
                            gpui_kit::component::Icon::new(gpui_kit::assets::IconName::GitBranch)
                                .size(zpx(12.0)),
                        )
                    })
                    .child(div().truncate().child(branch)),
            )
            .child(
                h_flex()
                    .debug_selector(move || format!("home-changes-{ix}"))
                    .w(zpx(140.0))
                    .gap_2()
                    .text_xs()
                    .children(counts),
            )
            .child(
                div()
                    .debug_selector(move || format!("home-path-{ix}"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(short_path(&known.path)),
            )
            // Every row carries its buttons (Switch or Open, Close or Remove, and the menu), as in the terminal
            // UI; a missing folder has no Open.
            .child(if known.available() {
                small(("home-open", ix), open_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.activate_row(row, cx);
                        let _ = &p_open;
                    }))
                    .into_any_element()
            } else {
                div().w(zpx(48.0)).into_any_element()
            })
            .children(close_label.map(|label| {
                small(("home-close", ix), label).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.model.selected = ix;
                    this.close_or_remove(row, cx);
                    let _ = &p_close;
                }))
            }))
            .child(small(("home-menu", ix), "\u{22EE}").on_click(cx.listener(
                move |_, ev: &gpui_kit::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(HomeEvent::Menu {
                        path: p_menu.clone(),
                        at: ev.position(),
                    });
                },
            )))
            .on_click(cx.listener(move |this, ev: &gpui_kit::ClickEvent, _, cx| {
                this.model.selected = ix;
                if ev.click_count() >= 2 {
                    this.activate_row(row, cx);
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    this.model.selected = ix;
                    cx.emit(HomeEvent::Menu {
                        path: p_row.clone(),
                        at: ev.position,
                    });
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// The footer's key hints, the terminal UI's: `Enter open  f favorite  x close/remove  . menu  / search
    /// Space fold  Esc back to tab  q quit` (an unbound action has no key to advertise).
    fn hints_line(&self, searching: bool, skin: &Skin, cx: &App) -> AnyElement {
        let (accent, muted) = (skin.accent, skin.muted);
        let hints = if searching {
            search_footer_hints()
        } else {
            footer_hints()
        };
        h_flex()
            .id("home-hints")
            .debug_selector(|| "home-hints".into())
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(12.0))
            .gap(zpx(14.0))
            .items_center()
            .text_xs()
            .children(hints.into_iter().map(|(key, what)| {
                h_flex()
                    .debug_selector({
                        let key = key.clone();
                        move || format!("home-hint-{key}")
                    })
                    .gap(zpx(4.0))
                    .child(div().text_color(accent).child(key))
                    .child(div().text_color(muted).child(what))
            }))
            // The terminal UI's footer ends with the Activity button on every page.
            .child(div().flex_1())
            .child(crate::panels::activity::status_button(
                "home-activity",
                self.backend.host().unread_errors(),
                cx,
            ))
            .into_any_element()
    }

    /// A running job or a notice, under the key hints; nothing at all otherwise (the terminal UI's page has
    /// no line of its own for the session).
    fn status_line(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (muted, text, warning, accent, border) = (
            skin.muted,
            skin.text,
            skin.warning,
            skin.accent,
            skin.border,
        );
        let live = self.backend.host().live_jobs();
        let notice = status::notice(cx);
        if live.is_empty() && notice.is_none() {
            return None;
        }
        let backend = self.backend.clone();
        let line = h_flex()
            .debug_selector(|| "home-status".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(10.0))
            .gap(zpx(8.0))
            .items_center()
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .when(!live.is_empty(), |d| {
                d.child(
                    h_flex()
                        .id("home-jobs")
                        .gap(zpx(6.0))
                        .items_center()
                        .text_color(text)
                        .child(msg::jobs::jobs_count(live.len() as u64))
                        .child(
                            div()
                                .id("home-jobs-cancel")
                                .text_color(accent)
                                .cursor_pointer()
                                .hover(|d| d.bg(skin.hover))
                                .child("\u{00D7}")
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    crate::panels::activity::jobs::cancel_oldest(&backend, cx);
                                }),
                        ),
                )
            })
            .when_some(notice, |d, n| {
                d.child(
                    div()
                        .text_color(if n.error { warning } else { text })
                        .child(n.text),
                )
            })
            .into_any_element();
        Some(line)
    }
}

impl Render for HomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let searching = self.search_focused(window, cx);
        let skin = cx.global::<Skin>().clone();
        let rows = self.model.rows();
        let selected = self.model.selected;
        let mut list = v_flex();
        for (ix, row) in rows.iter().enumerate() {
            let el = match *row {
                Row::Header(section) => self.header_row(ix, section, ix == selected, &skin, cx),
                Row::Empty(section) => div()
                    .id(("home-empty", ix))
                    .h(zpx(26.0))
                    .px(zpx(36.0))
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(section.empty_text()))
                    .into_any_element(),
                Row::Repo { section, repo } => match self.model.repos.get(repo) {
                    Some(known) => {
                        let known = known.clone();
                        self.repo_row(ix, section, &known, ix == selected, &skin, cx)
                    }
                    None => continue,
                },
            };
            list = list.child(el);
        }
        if self.follow {
            self.follow = false;
            self.scroll.scroll_to_item(selected);
        }
        v_flex()
            .id("home")
            .key_context("GpHome")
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
            .child(self.toolbar(&skin, cx))
            .child(
                div()
                    .id("home-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_t_1()
                    .border_color(skin.border)
                    .child(list),
            )
            .when_some(self.message.clone(), |d, m| {
                d.child(
                    div()
                        .flex_none()
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(m),
                )
            })
            .child(self.hints_line(searching, &skin, cx))
            .children(self.status_line(&skin, cx))
    }
}
