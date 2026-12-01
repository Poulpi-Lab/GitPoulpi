//! The Keybindings page laid out as the terminal UI's (`keybindings_page`): a search field, the Context and
//! Show filters with `Reset all...`, the line of key hints, the notice line, the shortcuts grouped under
//! their context (label, `[key]` chips, a bullet when changed, a `!` for a clash, a Reset button on a
//! changed one) and the two detail lines of the selected one. The filters and the clash analysis are the
//! shared `gitpoulpi_app::settings::keybindings`.

use gitpoulpi_app::keymap::conflict::{Conflict, Level};
use gitpoulpi_app::keymap::{self, Action, Ctx, ACTIONS};
use gitpoulpi_app::settings::keybindings as shared;
use gitpoulpi_app::settings::keybindings::Show;
use gitpoulpi_i18n::msg::keys_page as msg;
use gpui_kit::component::{h_flex, input::Input, input::InputState, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::Focusable as _;
use gpui_kit::{
    deferred, div, AnyElement, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window,
};

use super::keys_page::{self, KeyRow};
use super::layout::cells;
use super::render::button;
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::theme::Skin;
use crate::zoom::zpx;

/// Which filter dropdown is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combo {
    Context,
    Show,
}

/// What the page keeps besides the shortcuts: the filters, the clashes, the notice.
pub struct KeysUi {
    pub context: Option<Ctx>,
    pub show: Show,
    /// Only this action and the ones its keys clash with (`c`; Esc leaves it).
    pub conflicts_of: Option<Action>,
    pub open: Option<Combo>,
    pub notice: Option<String>,
    pub query: String,
    pub conflicts: Vec<Conflict>,
    pub search: Entity<InputState>,
}

impl SettingsView {
    /// The indexes (into the page's rows) of the shortcuts the filters keep, grouped by context.
    pub(super) fn keys_visible(&self) -> Vec<usize> {
        let km = keymap::current();
        shared::visible(
            &km,
            &self.keys.conflicts,
            &shared::Filter {
                query: &self.keys.query,
                context: self.keys.context,
                show: self.keys.show,
                conflicts_of: self.keys.conflicts_of,
            },
        )
        .into_iter()
        .filter_map(|i| {
            self.bindings
                .iter()
                .position(|r| r.action == ACTIONS[i].action)
        })
        .collect()
    }

    /// Takes the clashes of the keymap in force again.
    pub(super) fn keys_refresh(&mut self) {
        self.keys.conflicts = keymap::current().conflicts();
    }

    /// The text typed in the search field.
    pub fn set_keys_query(&mut self, text: &str, cx: &mut Context<Self>) {
        self.keys.query = text.to_string();
        self.keys.notice = None;
        self.reselect_binding();
        cx.notify();
    }

    /// Picks `n` of the open Context or Show dropdown.
    pub fn keys_pick(&mut self, combo: Combo, n: usize, cx: &mut Context<Self>) {
        match combo {
            Combo::Context => {
                let options = shared::context_options();
                self.keys.context =
                    shared::context_from_slug(options.get(n).map(|(_, slug)| *slug));
            }
            Combo::Show => {
                self.keys.show = Show::ALL.get(n).copied().unwrap_or(Show::All);
            }
        }
        self.keys.open = None;
        self.keys.conflicts_of = None;
        self.reselect_binding();
        cx.notify();
    }

    /// Keeps the keyboard on a shortcut that is still listed.
    fn reselect_binding(&mut self) {
        let visible = self.visible();
        if !visible
            .get(self.selected)
            .is_some_and(|v| self.selectable(v))
        {
            if let Some(at) = visible.iter().position(|v| self.selectable(v)) {
                self.selected = at;
            }
        }
    }

    /// `c`: only the shortcut and the ones it clashes with, or the answer that it has no clash.
    pub fn keys_show_conflicts(&mut self, b: usize, cx: &mut Context<Self>) {
        let Some(row) = self.bindings.get(b) else {
            return;
        };
        let action = row.action;
        if shared::problem_level(&self.keys.conflicts, action).is_none() {
            self.keys.notice = Some(msg::NO_CONFLICTS.get().to_string());
        } else {
            self.keys.conflicts_of = Some(action);
            self.reselect_binding();
        }
        cx.notify();
    }

    /// The notice line under the hints.
    pub fn keys_notice(&self) -> Option<&str> {
        self.keys.notice.as_deref()
    }

    /// Whether the list shows only the clashes of one shortcut.
    pub fn keys_conflicts_shown(&self) -> bool {
        self.keys.conflicts_of.is_some()
    }

    /// The page's own keys on the selected shortcut: `a` one more key, Del the last key, `u` every key,
    /// `r` the shipped keys, `R` (after the question) every shortcut's, `/` the search, `c` the clashes.
    /// `true` when the key was one of them.
    pub fn keys_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.page() != gitpoulpi_app::settings::Page::Keybindings
            || self.sub_tab() != super::view::SubTab::List
        {
            return false;
        }
        self.keys.notice = None;
        let b = match self.selected() {
            Some(super::view::Vis::Binding(b)) => Some(b),
            _ => None,
        };
        match (key, b) {
            ("a", Some(b)) => keys_page::rebind_with(self, b, true, window, cx),
            ("delete" | "backspace", Some(b)) => self.keys_unbind(b, false, cx),
            ("u", Some(b)) => self.keys_unbind(b, true, cx),
            ("r", _) if shift => keys_page::ask_reset_all(window, cx),
            ("r", Some(b)) => self.keys_reset_row(b, window, cx),
            ("c", Some(b)) => self.keys_show_conflicts(b, cx),
            ("/", _) => {
                let handle = self.keys.search.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Esc on a list that shows only the clashes of one shortcut: every shortcut again.
    pub fn keys_leave_conflicts(&mut self, cx: &mut Context<Self>) -> bool {
        if self.keys.conflicts_of.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    /// Writes `chords` as the keys of `row`, with the notice for it.
    fn keys_write(
        &mut self,
        row: &KeyRow,
        chords: Vec<gitpoulpi_app::keymap::chord::KeyChord>,
        said: String,
        cx: &mut Context<Self>,
    ) {
        match keys_page::save(cx, row.action, &chords) {
            Ok(()) => {
                self.keys_refresh();
                self.keys.notice = Some(said);
            }
            Err(why) => self.say(Notice::error(why), cx),
        }
        cx.notify();
    }

    /// Del removes the last key of the shortcut, `u` every key.
    pub fn keys_unbind(&mut self, b: usize, all: bool, cx: &mut Context<Self>) {
        let Some(row) = self.bindings.get(b).cloned() else {
            return;
        };
        let mut chords = keymap::current().chords_of(row.action).to_vec();
        if chords.is_empty() {
            self.keys.notice = Some(msg::no_key(&row.label));
            cx.notify();
            return;
        }
        if all {
            chords.clear();
        } else {
            chords.pop();
        }
        let said = msg::unbound_done(&row.label);
        self.keys_write(&row, chords, said, cx);
    }

    /// `r`: the shipped keys of the shortcut.
    pub fn keys_reset_row(&mut self, b: usize, window: &mut Window, cx: &mut Context<Self>) {
        keys_page::reset(self, b, window, cx);
        self.keys_refresh();
    }

    /// The header: the search field, the filters with Reset all, the hints, the notice.
    pub(super) fn keys_header(&self, skin: &Skin, me: &WeakEntity<Self>) -> AnyElement {
        let band = |sel: &'static str, text: String, width: usize, combo: Combo| {
            let me = me.clone();
            div()
                .id(sel)
                .debug_selector(move || sel.to_string())
                .w(cells(width))
                .h(zpx(22.0))
                .px(cells(1))
                .flex()
                .items_center()
                .justify_between()
                .bg(skin.input_bg)
                .text_color(skin.accent)
                .cursor_pointer()
                .child(div().truncate().child(SharedString::from(text)))
                .child("\u{25BE}")
                .on_click(move |_, _, cx| {
                    let _ = me.update(cx, |v, cx| {
                        v.keys.open = if v.keys.open == Some(combo) {
                            None
                        } else {
                            Some(combo)
                        };
                        cx.notify();
                    });
                })
        };
        let context_text = self
            .keys
            .context
            .map(|c| c.title().get().to_string())
            .unwrap_or_else(|| msg::ALL_CONTEXTS.get().to_string());
        let popup = |combo: Combo| -> Option<AnyElement> {
            if self.keys.open != Some(combo) {
                return None;
            }
            let entries: Vec<(String, usize)> = match combo {
                Combo::Context => shared::context_options()
                    .iter()
                    .enumerate()
                    .map(|(n, (label, _))| (label.to_string(), n))
                    .collect(),
                Combo::Show => Show::ALL
                    .iter()
                    .enumerate()
                    .map(|(n, s)| (s.label().to_string(), n))
                    .collect(),
            };
            let mut list = v_flex()
                .id(("keys-popup", combo as usize))
                .debug_selector(move || format!("keys-popup-{}", combo as usize))
                .absolute()
                .top(zpx(24.0))
                .left(zpx(0.0))
                .min_w(cells(20))
                .max_h(zpx(300.0))
                .overflow_y_scroll()
                .occlude()
                .bg(skin.bg)
                .border_1()
                .border_color(skin.accent);
            for (label, n) in entries {
                let me = me.clone();
                list = list.child(
                    div()
                        .id(("keys-entry", n))
                        .debug_selector(move || format!("keys-entry-{}-{n}", combo as usize))
                        .px(cells(1))
                        .h(zpx(22.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .child(SharedString::from(label))
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |v, cx| v.keys_pick(combo, n, cx));
                        }),
                );
            }
            Some(deferred(list).into_any_element())
        };
        let notice = if let Some(action) = self.keys.conflicts_of {
            let label = ACTIONS
                .iter()
                .find(|d| d.action == action)
                .map(|d| d.display_label().into_owned())
                .unwrap_or_default();
            Some((msg::conflicts_of(&label), skin.danger))
        } else {
            self.keys.notice.clone().map(|n| (n, skin.accent))
        };
        let hints = [
            ("Enter", msg::HINT_REBIND.get()),
            ("a", msg::HINT_ADD.get()),
            ("Del", msg::HINT_REMOVE.get()),
            ("u", msg::HINT_UNBIND.get()),
            ("r", msg::HINT_RESET.get()),
            ("R", msg::HINT_RESET_ALL.get()),
            ("/", msg::HINT_SEARCH.get()),
            ("c", msg::HINT_CONFLICTS.get()),
            ("Tab", msg::HINT_CONTROLS.get()),
        ]
        .iter()
        .map(|(k, what)| format!("{k} {what}"))
        .collect::<Vec<_>>()
        .join("  ");
        v_flex()
            .debug_selector(|| "keys-header".into())
            .w_full()
            .px(cells(1))
            .pb(zpx(6.0))
            .gap(zpx(4.0))
            .text_sm()
            .child(
                h_flex()
                    .debug_selector(|| "keys-search-row".into())
                    .gap(cells(1))
                    .items_center()
                    .child(div().text_color(skin.muted).child(msg::SEARCH.get()))
                    .child(
                        div()
                            .debug_selector(|| "keys-search".into())
                            .w(cells(30))
                            .h(zpx(22.0))
                            .bg(skin.input_bg)
                            .child(
                                Input::new(&self.keys.search)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .debug_selector(|| "keys-filter-row".into())
                    .gap(cells(1))
                    .items_center()
                    .child(div().text_color(skin.muted).child(msg::CONTEXT.get()))
                    .child(
                        div()
                            .relative()
                            .child(band("keys-context", context_text, 22, Combo::Context))
                            .children(popup(Combo::Context)),
                    )
                    .child(div().w(cells(1)))
                    .child(div().text_color(skin.muted).child(msg::SHOW.get()))
                    .child(
                        div()
                            .relative()
                            .child(band(
                                "keys-show",
                                self.keys.show.label().to_string(),
                                12,
                                Combo::Show,
                            ))
                            .children(popup(Combo::Show)),
                    )
                    .child(
                        button(
                            "keys-reset-all",
                            msg::RESET_ALL_BUTTON.get().to_string(),
                            false,
                            skin,
                        )
                        .debug_selector(|| "keys-reset-all".into())
                        .on_click(move |_, window, cx| keys_page::ask_reset_all(window, cx)),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "keys-hints".into())
                    .text_color(skin.muted)
                    .child(SharedString::from(hints)),
            )
            .child(
                div()
                    .debug_selector(|| "keys-notice".into())
                    .h(zpx(16.0))
                    .when_some(notice, |d, (text, color)| {
                        d.text_color(color).child(SharedString::from(text))
                    }),
            )
            .into_any_element()
    }

    /// The two lines under the list: the id and the default keys of the selected shortcut, then what is
    /// wrong with its keys.
    pub(super) fn keys_details(&self, skin: &Skin) -> AnyElement {
        let Some(row) = (match self.selected() {
            Some(super::view::Vis::Binding(b)) => self.bindings.get(b),
            _ => None,
        }) else {
            return div().h(zpx(34.0)).into_any_element();
        };
        let def = ACTIONS.iter().find(|d| d.action == row.action);
        let defaults = def.map(|d| d.defaults.join(", ")).unwrap_or_default();
        let mut first = msg::detail(
            &row.id,
            if defaults.is_empty() {
                msg::NONE.get()
            } else {
                &defaults
            },
        );
        if let Some(hint) = def.and_then(|d| d.hint) {
            first.push_str(&format!("   ({hint})"));
        }
        let worst = self
            .keys
            .conflicts
            .iter()
            .find(|c| c.action == row.action || c.other == Some(row.action));
        v_flex()
            .debug_selector(|| "keys-details".into())
            .px(cells(1))
            .pt(zpx(6.0))
            .text_sm()
            .child(
                div()
                    .debug_selector(|| "keys-detail-1".into())
                    .text_color(skin.muted)
                    .child(SharedString::from(first)),
            )
            .children(worst.map(|c| {
                div()
                    .debug_selector(|| "keys-detail-2".into())
                    .text_color(match c.level {
                        Level::Error => skin.danger,
                        Level::Warning => skin.warning,
                        Level::Info => skin.muted,
                    })
                    .child(SharedString::from(c.message.clone()))
            }))
            .into_any_element()
    }

    /// One shortcut's line: its label, the keys as chips, a bullet when changed, `!` for a clash and a
    /// Reset button on a changed one.
    pub(super) fn keys_row_line(
        &self,
        ix: usize,
        b: usize,
        row: &KeyRow,
        selected: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let chips: Vec<String> = keymap::current()
            .shown_labels(row.action)
            .iter()
            .map(|c| format!("[{c}]"))
            .collect();
        let level = shared::problem_level(&self.keys.conflicts, row.action);
        let clash = !shared::clashing_with(&self.keys.conflicts, row.action).is_empty();
        let chip_color = if chips.is_empty() {
            skin.muted
        } else if clash || level == Some(Level::Error) {
            skin.danger
        } else if level.is_some() {
            skin.warning
        } else {
            skin.accent
        };
        let text = if chips.is_empty() {
            msg::UNBOUND.get().to_string()
        } else {
            chips.join(" ")
        };
        let (m_select, m_reset) = (me.clone(), me.clone());
        h_flex()
            .id(("set-bind", ix))
            .debug_selector(move || format!("set-bind-{ix}"))
            .w_full()
            .h(zpx(22.0))
            .px(cells(1))
            .gap(cells(1))
            .items_center()
            .text_sm()
            .text_color(skin.text)
            .when(selected, |d| d.bg(skin.selection))
            .hover(|d| d.bg(skin.hover))
            .child(
                div()
                    .w(cells(40))
                    .flex_none()
                    .truncate()
                    .child(SharedString::from(row.label.clone())),
            )
            .child(
                div()
                    .debug_selector(move || format!("set-bind-keys-{ix}"))
                    .flex_none()
                    .text_color(chip_color)
                    .child(SharedString::from(text)),
            )
            .when(row.modified, |d| {
                d.child(div().text_color(skin.warning).child("\u{2022}"))
            })
            .child(div().flex_1())
            .when(level.is_some(), |d| {
                d.child(
                    div()
                        .text_color(if clash || level == Some(Level::Error) {
                            skin.danger
                        } else {
                            skin.warning
                        })
                        .child("!"),
                )
            })
            .when(row.modified, |d| {
                d.child(
                    button(
                        ("set-reset", b),
                        msg::RESET_BUTTON.get().to_string(),
                        false,
                        skin,
                    )
                    .debug_selector(move || format!("set-bind-reset-{ix}"))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = m_reset.update(cx, |v, cx| v.keys_reset_row(b, window, cx));
                    }),
                )
            })
            .on_click(move |ev, window, cx| {
                let _ = m_select.update(cx, |v, cx| {
                    v.select(ix, cx);
                    if ev.click_count() >= 2 {
                        keys_page::rebind(v, b, window, cx);
                    }
                });
            })
            .into_any_element()
    }
}
