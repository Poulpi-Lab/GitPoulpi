//! Drawing the Settings view: the page list, the search field, the rows with their controls.

use crate::zoom::zpx;
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::component::{
    h_flex,
    input::{Input, Textarea},
    scroll::{Scrollbar, ScrollbarMode},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    deferred, div, px, AnyElement, App, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window,
};

/// Below this body width (cells) a list page stacks its list above the rows.
const NARROW_CELLS: usize = 72;

use super::layout::{
    cells, cells_in, number_band, pick_only_cells, width_of, Geo, CELL, HELP_CAP, QUANTITY_NUMBER,
    SIDEBAR_CELLS,
};

use super::edit::Edit;
use super::model::Item;
use super::view::{SettingsView, Vis, Zone, CONTEXT};
use crate::commands::dialog_badges::{rank as badge_rank, NavSpot as _};
use crate::prefs::PrefsStore;
use crate::theme::Skin;

/// A small bordered button.
pub(super) fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    on: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    // `Ctrl+N` badges every button of the screen (the terminal UI's `btn_rects`).
    button_ranked(id, label, on, skin, Some(badge_rank::CONTROL))
}

/// [`button`] with its place in the `Ctrl+N` order, `None`: no badge (a list command that cannot run).
pub(super) fn button_ranked(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    on: bool,
    skin: &Skin,
    rank: Option<i8>,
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
        .when_some(rank, |d, r| d.nav_spot_ranked(r))
}

/// A value band: the input background, the accent ink, the text clipped to the band.
fn band(width: gpui_kit::Pixels, skin: &Skin) -> gpui_kit::Div {
    div()
        .w(width)
        .flex_none()
        .h(zpx(22.0))
        .px(zpx(CELL))
        .flex()
        .items_center()
        .bg(skin.input_bg)
        .text_color(skin.accent)
        .text_sm()
}

/// The colour a swatch stands for.
fn swatch_color(s: &gitpoulpi_app::settings::Swatch) -> gpui_kit::Hsla {
    use gitpoulpi_app::settings::Swatch;
    const ANSI: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 49, 49),
        (13, 188, 121),
        (229, 229, 16),
        (36, 114, 200),
        (188, 63, 188),
        (17, 168, 205),
        (229, 229, 229),
        (102, 102, 102),
        (241, 76, 76),
        (35, 209, 139),
        (245, 245, 67),
        (59, 142, 234),
        (214, 112, 214),
        (41, 184, 219),
        (255, 255, 255),
    ];
    let (r, g, b) = match s {
        Swatch::Rgb(r, g, b) => (*r, *g, *b),
        Swatch::Ansi(i) | Swatch::Indexed(i) => ANSI[usize::from(*i).min(15)],
        Swatch::Reset => (0, 0, 0),
    };
    let rgba = gpui_kit::rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b));
    rgba.into()
}

impl SettingsView {
    /// `line` (the selected row of a profile's block) with a probe that, once laid out after a keyboard
    /// move, scrolls the rows just enough to show it whole.
    fn revealing(&self, line: AnyElement) -> AnyElement {
        let scroll = self.scroll.clone();
        let pending = self.reveal.clone();
        div()
            .debug_selector(|| "settings-block-selected".into())
            .relative()
            .w_full()
            .child(line)
            .child(
                gpui_kit::canvas(
                    move |row, window, _| {
                        if !pending.replace(false) {
                            return;
                        }
                        let view = scroll.bounds();
                        let off = scroll.offset();
                        let max = scroll.max_offset().y;
                        let shift = if row.bottom() > view.bottom() {
                            -(row.bottom() - view.bottom()).min(row.top() - view.top())
                        } else if row.top() < view.top() {
                            view.top() - row.top()
                        } else {
                            return;
                        };
                        let y = (off.y + shift).clamp(-max, px(0.0));
                        scroll.set_offset(gpui_kit::point(off.x, y));
                        window.refresh();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()
    }

    /// A dropdown band `value v` with its list under it while it is open.
    pub(super) fn dropdown_band(
        &self,
        ix: usize,
        key: &str,
        text: String,
        cells_wide: usize,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let open = self.dropdown().is_some_and(|d| d.key == key);
        let width = cells(cells_wide);
        // A band with no text is the arrow at the end of a typed field (a font family, a custom combo):
        // its list hangs to the left, under the field, so it never runs out of the window's right edge.
        let from_right = text.is_empty();
        let (m_click, m_out) = (me.clone(), me.clone());
        let k = key.to_string();
        // Where the band is, every frame: the list knows on its first frame whether it fits below.
        let (anchors, anchor_key) = (self.dropdown_anchor.clone(), key.to_string());
        let mut shell = div()
            .id(("set-pick", ix))
            .debug_selector(move || format!("set-pick-{ix}"))
            .relative()
            .w(width)
            .flex_none()
            .cursor_pointer()
            .child(
                band(width, skin)
                    .justify_between()
                    .child(div().truncate().child(SharedString::from(text)))
                    .child(div().flex_none().child("\u{25BE}")),
            )
            .child(
                gpui_kit::canvas(
                    move |b, window, _| {
                        anchors
                            .borrow_mut()
                            .insert(anchor_key.clone(), (b, window.viewport_size().height));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_click(move |_, window, cx| {
                let k = k.clone();
                let _ = m_click.update(cx, |v, cx| {
                    if v.dropdown_just_closed() {
                        return;
                    }
                    v.open_dropdown(&k, window, cx);
                });
            });
        if let (true, Some(d)) = (open, self.dropdown()) {
            let me2 = me.clone();
            let max_h = zpx(22.0 * (super::dropdown::VISIBLE_ROWS + 1) as f32);

            let mut list = v_flex()
                .id("set-dropdown-rows")
                .w_full()
                .max_h(max_h)
                .overflow_y_scroll()
                .track_scroll(&self.dropdown_scroll);
            // A long (or editable) list opens with its search line: what is typed narrows the rows.
            if d.searchable() {
                let hint = if d.custom {
                    gitpoulpi_i18n::msg::combo::TYPE_TO_USE_OWN.get()
                } else {
                    gitpoulpi_i18n::msg::combo::TYPE_TO_SEARCH.get()
                };
                list = list.child(
                    div()
                        .debug_selector(|| "set-dd-search".into())
                        .h(zpx(22.0))
                        .flex_none()
                        .px(zpx(CELL))
                        .flex()
                        .items_center()
                        .text_sm()
                        .bg(skin.input_bg)
                        .child(crate::util::caret::search_line(
                            "set-dd-search",
                            &self.focus,
                            &d.filter,
                            hint,
                            skin,
                        )),
                );
            }
            let mut rows: Vec<usize> = d.shown();
            if d.custom_row().is_some() {
                rows.push(d.custom_at());
            }
            if rows.is_empty() {
                list = list.child(
                    div()
                        .h(zpx(22.0))
                        .px(zpx(CELL))
                        .flex()
                        .items_center()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(gitpoulpi_i18n::msg::combo::NO_MATCH.get()),
                );
            }
            // More lines than the list shows: its scrollbar stays drawn, so the overflow is plain.
            let lines = rows.len().max(1) + usize::from(d.searchable());
            let overflow = lines > super::dropdown::VISIBLE_ROWS + 1;
            // Under the band when it fits in the window, else above it (a row near the bottom).
            let tall = zpx(22.0 * lines.min(super::dropdown::VISIBLE_ROWS + 1) as f32) + px(2.0);
            let above =
                self.dropdown_anchor
                    .borrow()
                    .get(key)
                    .is_some_and(|(band_at, window_h)| {
                        band_at.bottom() + tall > *window_h && band_at.top() - tall >= px(0.0)
                    });
            for i in rows {
                let me = me2.clone();
                let label = match d.entries.get(i) {
                    Some(e) => e.label.clone(),
                    None => gitpoulpi_i18n::msg::combo::use_value(d.filter.trim()),
                };
                list = list.child(
                    div()
                        .id(("set-dd-entry", i))
                        .debug_selector(move || format!("set-dd-entry-{i}"))
                        .h(zpx(22.0))
                        .flex_none()
                        .px(zpx(CELL))
                        .flex()
                        .items_center()
                        .text_sm()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .text_color(if i == d.current {
                            skin.accent
                        } else {
                            skin.text
                        })
                        .when(i == d.highlight, |d| d.bg(skin.selection))
                        .hover(|d| d.bg(skin.hover))
                        .child(SharedString::from(label))
                        .on_mouse_move({
                            let me = me.clone();
                            move |_, _, cx| {
                                let _ = me.update(cx, |v, cx| v.dropdown_highlight(i, cx));
                            }
                        })
                        // One click picks the entry and applies it, as a desktop list does.
                        .on_click(move |_, window, cx| {
                            let _ = me.update(cx, |v, cx| {
                                v.dropdown_highlight(i, cx);
                                v.dropdown_commit(window, cx);
                            });
                        }),
                );
            }
            let frame = div()
                .id("set-dropdown")
                .debug_selector(|| "set-dropdown".into())
                .absolute()
                .when(!above, |d| d.top(zpx(22.0)))
                .when(above, |d| d.bottom(zpx(22.0)))
                .when(!from_right, |d| d.left_0())
                .when(from_right, |d| d.right_0())
                .min_w(width)
                .max_h(max_h + px(2.0))
                .occlude()
                .bg(skin.bg)
                .border_1()
                .border_color(skin.accent)
                .on_mouse_down_out(move |_, _, cx| {
                    let _ = m_out.update(cx, |v, cx| v.dropdown_dismiss(cx));
                })
                .child(list)
                .when(overflow, |d| {
                    d.child(
                        div()
                            .debug_selector(|| "set-dd-scrollbar".into())
                            .absolute()
                            .inset_0()
                            .child(
                                Scrollbar::vertical(&self.dropdown_scroll)
                                    .mode(ScrollbarMode::Always),
                            ),
                    )
                });
            shell = shell.child(deferred(frame));
        }
        shell.into_any_element()
    }

    /// What an empty field means, over it in the accent colour while it does not have the keyboard. It
    /// has no hitbox: a click goes to the field under it.
    fn blank_text(&self, key: &str, item: &Item, skin: &Skin) -> Option<AnyElement> {
        if !self.blank_inputs.contains(key) {
            return None;
        }
        let text = super::view::empty_text(&item.row);
        Some(
            div()
                .debug_selector(|| "set-blank".into())
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .pl(zpx(11.0))
                .flex()
                .items_center()
                .text_sm()
                .text_color(skin.accent)
                .child(SharedString::from(text))
                .into_any_element(),
        )
    }

    fn control(
        &self,
        ix: usize,
        item: &Item,
        geo: &Geo,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let Some(key) = item.key.clone() else {
            return match &item.row.control {
                // A read-only line that stands for something only another program does (the Git
                // backend's "System git only" families): its reason in italics, as the terminal UI.
                Control::Info(_) if item.row.coming.is_some() => div()
                    .text_sm()
                    .italic()
                    .text_color(skin.muted)
                    .child(SharedString::from(item.row.value_text(|t| t.to_string())))
                    .into_any_element(),
                Control::Info(text) => muted(text.clone(), skin),
                Control::Swatches(chips) => {
                    let mut group = h_flex()
                        .debug_selector(|| "set-swatches".into())
                        .gap(cells(1));
                    for c in chips {
                        group = group.child(div().w(cells(2)).h(zpx(16.0)).bg(swatch_color(c)));
                    }
                    group.into_any_element()
                }
                _ => div().into_any_element(),
            };
        };
        let row = &item.row;
        if row.coming.is_some() {
            let reason = div()
                .text_sm()
                .italic()
                .text_color(skin.muted)
                .child(SharedString::from(row.value_text(|t| t.to_string())));
            // The terminal UI draws a greyed button row's buttons after the reason, disabled ("enter at
            // least one directory above  Start sparse checkout"): nothing vanishes.
            if let Control::Buttons(buttons) = &row.control {
                let off: Vec<_> = buttons
                    .iter()
                    .cloned()
                    .map(|mut b| {
                        b.enabled = false;
                        b
                    })
                    .collect();
                return h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(reason)
                    .child(self.buttons_control(ix, &key, &off, skin, me))
                    .into_any_element();
            }
            return reason.into_any_element();
        }
        let room = geo.room();
        match &row.control {
            Control::Toggle(on) => {
                let (me, key, on) = (me.clone(), key, *on);
                // The shared box (`crate::check`): its edge shows in every theme, unticked included.
                crate::check::mark(on, skin)
                    .nav_spot_ranked(badge_rank::CONTROL)
                    .id(("set-toggle", ix))
                    .debug_selector(move || format!("set-toggle-{ix}"))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        let key = key.clone();
                        let _ = me.update(cx, |v, cx| v.edit(&key, Edit::Toggle(!on), window, cx));
                    })
                    .into_any_element()
            }
            Control::Choice { options, .. } => {
                let labels: Vec<String> = options.iter().map(|o| row.option_label(o)).collect();
                let text = row.value_text(|t| t.to_string());
                let cells_wide = pick_only_cells(&labels, &text).min(room);
                div()
                    .nav_spot_ranked(badge_rank::CONTROL)
                    .child(self.dropdown_band(ix, &key, text, cells_wide, skin, me))
                    .into_any_element()
            }
            Control::Combo {
                options, custom, ..
            } => {
                let text = row.value_text(|t| t.to_string());
                let typed = self.inputs.get(&key).filter(|_| *custom);
                match typed {
                    Some(input) => {
                        let arrow = 4;
                        h_flex()
                            .nav_spot_ranked(badge_rank::CONTROL)
                            .child(
                                div()
                                    .relative()
                                    .w(cells(room.saturating_sub(arrow)))
                                    .h(zpx(22.0))
                                    .bg(skin.input_bg)
                                    .child(crate::util::flat_input::flat(Input::new(input)))
                                    .children(self.blank_text(&key, item, skin)),
                            )
                            .child(self.dropdown_band(ix, &key, String::new(), arrow, skin, me))
                            .into_any_element()
                    }
                    None => {
                        let labels: Vec<String> = options.iter().map(|(l, _)| l.clone()).collect();
                        let cells_wide = if *custom {
                            room
                        } else {
                            pick_only_cells(&labels, &text).min(room)
                        };
                        div()
                            .nav_spot_ranked(badge_rank::CONTROL)
                            .child(self.dropdown_band(ix, &key, text, cells_wide, skin, me))
                            .into_any_element()
                    }
                }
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
                let number = matches!(row.control, Control::Number { .. });
                let wide = if number {
                    number_band(&key).min(room)
                } else {
                    room
                };
                let selector = format!("set-number-{key}");
                let switch = row.control.number_switch();
                let off = switch.is_some_and(|s| !s.on);
                let field = div()
                    .when(number, |d| d.debug_selector(move || selector.clone()))
                    .relative()
                    .w(cells(wide))
                    .h(zpx(22.0))
                    .bg(if off {
                        skin.tb_disabled_bg
                    } else {
                        skin.input_bg
                    })
                    .child(crate::util::flat_input::flat(
                        Input::new(input).disabled(off),
                    ))
                    .children(self.blank_text(&key, item, skin));
                let Some(switch) = switch else {
                    return field
                        .nav_spot_ranked(badge_rank::CONTROL)
                        .into_any_element();
                };
                // The checkbox just before the box (the AI limits): unticked, the box is greyed out and
                // the number is kept.
                let (me, toggle_key, on) = (me.clone(), key.clone(), switch.on);
                let check_selector = format!("set-switch-{key}");
                h_flex()
                    .gap(cells(1))
                    .items_center()
                    .child(
                        crate::check::mark(on, skin)
                            .nav_spot_ranked(badge_rank::CONTROL)
                            .id(SharedString::from(format!("set-switch-{key}")))
                            .debug_selector(move || check_selector.clone())
                            .cursor_pointer()
                            .on_click(move |_, window, cx| {
                                let key = toggle_key.clone();
                                let _ = me.update(cx, |v, cx| {
                                    v.edit(&key, Edit::Toggle(!on), window, cx)
                                });
                            }),
                    )
                    .child(field.when(!off, |d| d.nav_spot_ranked(badge_rank::CONTROL)))
                    .into_any_element()
            }
            Control::Quantity { unit, units, .. } => {
                let label = units
                    .get(*unit)
                    .map(|u| u.label.clone())
                    .unwrap_or_default();
                let labels: Vec<String> = units.iter().map(|u| u.label.clone()).collect();
                h_flex()
                    .gap_1()
                    .nav_spot_ranked(badge_rank::CONTROL)
                    .when_some(self.inputs.get(&key), |d, input| {
                        d.child(
                            div()
                                .w(cells(QUANTITY_NUMBER))
                                .h(zpx(22.0))
                                .bg(skin.input_bg)
                                .child(crate::util::flat_input::flat(Input::new(input))),
                        )
                    })
                    .child(self.dropdown_band(
                        ix,
                        &key,
                        label.clone(),
                        pick_only_cells(&labels, &label).min(room),
                        skin,
                        me,
                    ))
                    .into_any_element()
            }
            Control::Info(text) => muted(text.clone(), skin),
            Control::Buttons(buttons) => self.buttons_control(ix, &key, buttons, skin, me),
            Control::Chips(chips) => self.chips_control(ix, &key, chips, skin, me),
            _ => muted(row.value_text(|t| t.to_string()), skin),
        }
    }

    /// One row, laid out as the terminal UI lays it out (`layout.rs`).
    fn item_line(
        &self,
        ix: usize,
        item: &Item,
        selected: bool,
        geo: &Geo,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let row = &item.row;
        if matches!(row.control, Control::Heading) {
            // A blank line, then the title in the accent, a rule to the right edge.
            return h_flex()
                .debug_selector(move || format!("set-heading-{ix}"))
                .px(cells(1))
                .pt(zpx(14.0))
                .pb_1()
                .gap(cells(1))
                .items_center()
                .child(
                    div()
                        .flex_none()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(skin.accent)
                        .child(SharedString::from(
                            crate::terminology::tr(&row.label).into_owned(),
                        )),
                )
                .child(div().flex_1().h(px(1.0)).bg(skin.border))
                .into_any_element();
        }
        let select = {
            let me = me.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |v, cx| v.select_row(ix, cx));
            }
        };
        // A sentence: an info row with no value takes the whole width and wraps.
        if matches!(&row.control, Control::Info(t) if t.is_empty()) && row.coming.is_none() {
            return div()
                .id(("set-row", ix))
                .px(cells(1))
                .py_1()
                .text_sm()
                .text_color(skin.muted)
                .max_w(cells(geo.width.min(HELP_CAP) + 2))
                .child(SharedString::from(
                    crate::terminology::tr(&row.label).into_owned(),
                ))
                .on_click(select)
                .into_any_element();
        }
        let mut notes = v_flex().gap_0p5().max_w(cells(geo.help_width()));
        if let Some(help) = &row.help {
            notes = notes.child(
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(
                        crate::terminology::tr(help).into_owned(),
                    )),
            );
        }
        // A several-line row shows its text and its help, no warning (the terminal UI's `area_lines`).
        if let Some(warn) = row
            .warning
            .as_ref()
            .filter(|_| !matches!(row.control, Control::Area(_)))
        {
            notes = notes.child(
                div()
                    .text_sm()
                    .text_color(if row.danger {
                        skin.danger
                    } else {
                        skin.warning
                    })
                    .child(SharedString::from(format!("\u{26A0} {warn}"))),
            );
        }
        if !row.live && row.coming.is_none() {
            notes = notes.child(
                div()
                    .text_sm()
                    .italic()
                    .text_color(skin.muted)
                    .child(screen::NOT_WIRED.get()),
            );
        }
        // A Workflow hook: the label on its own line, then its commands behind a gutter (at most 5 lines,
        // "(empty)" when none), then the help, all indented, as the terminal UI's `area_lines`. A click
        // opens the hook's editor.
        if let (Control::Area(text), Some(target)) =
            (&row.control, super::workflow_page::hook_target(item))
        {
            const MAX: usize = 5;
            let mut body: Vec<String> = text.lines().map(str::to_string).collect();
            let empty = body.iter().all(|l| l.trim().is_empty());
            if empty {
                body = vec![screen::EMPTY.get().to_string()];
            }
            let more = body.len().saturating_sub(MAX);
            body.truncate(MAX);
            if more > 0 {
                body.push(format!("... (+{more})"));
            }
            let flashing = self.flash == Some(ix) && !selected;
            let open = {
                let me = me.clone();
                move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                    let _ = me.update(cx, |v, cx| {
                        v.select_row(ix, cx);
                        v.open_hook_editor(target, window, cx);
                    });
                }
            };
            let text_color = if empty {
                skin.muted
            } else if selected {
                skin.text
            } else {
                skin.accent
            };
            return div()
                .id(("set-row", ix))
                .debug_selector(move || format!("set-row-{ix}"))
                .w_full()
                .px(cells(1))
                .pt(zpx(3.0))
                // The blank line the terminal UI leaves under each row's help.
                .pb(zpx(3.0 + 20.0))
                .text_sm()
                .text_color(skin.text)
                .on_click(select)
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap(cells(1))
                                .child(
                                    div()
                                        .debug_selector(move || format!("set-label-{ix}"))
                                        .when(flashing, |d| d.bg(skin.hover))
                                        .when(selected, |d| d.bg(skin.selection))
                                        .child(SharedString::from(
                                            crate::terminology::tr(&row.label).into_owned(),
                                        )),
                                )
                                .when(selected, |d| {
                                    d.child(
                                        div()
                                            .text_color(skin.muted)
                                            .child(screen::ENTER_EDIT.get()),
                                    )
                                }),
                        )
                        .child(
                            div().pl(cells(2)).child(
                                v_flex()
                                    .nav_spot_ranked(badge_rank::CONTROL)
                                    .id(("set-hook", ix))
                                    .debug_selector(move || format!("set-hook-{ix}"))
                                    .cursor_pointer()
                                    .pl(cells(1))
                                    .border_l_1()
                                    .border_color(if selected { skin.accent } else { skin.muted })
                                    .text_color(text_color)
                                    .hover(|d| d.bg(skin.hover))
                                    .children(body.into_iter().map(SharedString::from))
                                    .on_click(open),
                            ),
                        )
                        .child(div().pl(cells(2)).child(notes)),
                )
                .into_any_element();
        }
        // A several-line row (the AI instructions and the like): the label, then the framed text rows under
        // it, as the terminal's `area_lines` and the Radar's Namespaces row.
        if let (Control::Area(_), Some(key)) = (&row.control, item.key.as_ref()) {
            if let Some(area) = self.areas.get(key) {
                let flashing = self.flash == Some(ix) && !selected;
                return div()
                    .id(("set-row", ix))
                    .debug_selector(move || format!("set-row-{ix}"))
                    .w_full()
                    .px(cells(1))
                    .py(zpx(3.0))
                    .text_sm()
                    .text_color(skin.text)
                    .on_click(select)
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .gap(cells(1))
                                    .child(
                                        div()
                                            .debug_selector(move || format!("set-label-{ix}"))
                                            .when(flashing, |d| d.bg(skin.hover))
                                            .when(selected, |d| d.bg(skin.selection))
                                            .child(SharedString::from(
                                                crate::terminology::tr(&row.label).into_owned(),
                                            )),
                                    )
                                    .when(selected, |d| {
                                        d.child(
                                            div()
                                                .text_color(skin.muted)
                                                .child(screen::ENTER_EDIT.get()),
                                        )
                                    }),
                            )
                            // The text first, then the notes, as the terminal UI's `area_lines`.
                            .child(
                                div()
                                    .nav_spot_ranked(badge_rank::CONTROL)
                                    .debug_selector(move || format!("set-area-{ix}"))
                                    .w(cells(geo.width.saturating_sub(2).clamp(8, 80)))
                                    .bg(skin.input_bg)
                                    .child(Textarea::new(area).appearance(false).bordered(false)),
                            )
                            .child(notes),
                    )
                    .into_any_element();
            }
        }
        let muted_label =
            row.coming.is_some() || matches!(row.control, Control::Info(_) | Control::Swatches(_));
        // A line a jump landed on while the keyboard is elsewhere: the label on the hover colour.
        let flashing = self.flash == Some(ix) && !selected;
        let label = div()
            .debug_selector(move || format!("set-label-{ix}"))
            .flex_none()
            .text_sm()
            .text_color(if muted_label { skin.muted } else { skin.text })
            .when(flashing, |d| d.bg(skin.hover).text_color(skin.text))
            .when(selected, |d| d.bg(skin.selection).text_color(skin.text))
            .child(SharedString::from(
                crate::terminology::tr(&row.label).into_owned(),
            ));
        let self_labelled = matches!(&row.control, Control::Buttons(b)
            if row.label.is_empty() || (b.len() == 1 && b[0].label == row.label));
        let control = div()
            .debug_selector(move || format!("set-value-{ix}"))
            .child(self.control(ix, item, geo, skin, me));
        let body = v_flex()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(control)
            .child(notes);
        let line = h_flex()
            .id(("set-row", ix))
            .debug_selector(move || format!("set-row-{ix}"))
            .w_full()
            .px(cells(1))
            .py(zpx(3.0))
            .items_start()
            .text_sm()
            .text_color(skin.text)
            .hover(|d| d.bg(skin.hover));
        if geo.stacked {
            return line
                .flex_col()
                .items_start()
                .child(label)
                .child(div().pl(cells(2)).w_full().child(body))
                .on_click(select)
                .into_any_element();
        }
        line.child(
            div()
                .w(cells(geo.value_col))
                .pr(cells(2))
                .flex_none()
                .child(label)
                .when(self_labelled, |d| d.invisible()),
        )
        .child(body)
        .on_click(select)
        .into_any_element()
    }
}

/// The edge and the fill of a Settings checkbox: the shared box's (`crate::check::colors`).
pub fn toggle_colors(on: bool, skin: &Skin) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    crate::check::colors(on, skin)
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
        self.ask_wsl(cx);
        use gpui_kit::Focusable as _;
        self.blank_inputs = self
            .inputs
            .iter()
            .filter(|(_, input)| {
                let i = input.read(cx);
                i.value().is_empty() && !i.focus_handle(cx).is_focused(window)
            })
            .map(|(key, _)| key.clone())
            .collect();
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let vis = self.visible();

        // The section menu is a plain list as in the terminal UI: the profile in force, the "Settings"
        // group, then (blank line) the repository's group, one row per page, the selected one lit on
        // its own (the keyboard's half by the selection colour, the other by the hover one).
        let profile_name = PrefsStore::get(cx)
            .common()
            .active_profile()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| screen::DEFAULT_PROFILE.get().to_string());
        let mut sidebar = v_flex().debug_selector(|| "settings-pages".into()).pb_2();
        sidebar = sidebar
            .child(
                v_flex()
                    .debug_selector(|| "settings-profile".into())
                    .child(group_header(
                        screen::CURRENT_PROFILE.get(),
                        &skin,
                        false,
                        window,
                    ))
                    .child(
                        div()
                            .px_5()
                            .text_sm()
                            .truncate()
                            .text_color(skin.text)
                            .child(SharedString::from(profile_name)),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "settings-group-global".into())
                    .mt(zpx(14.0))
                    .child(group_header(
                        screen::PREFERENCES.get(),
                        &skin,
                        false,
                        window,
                    )),
            );
        let mut in_repo_group = false;
        for (n, page) in self.pages().into_iter().enumerate() {
            // The repository's pages sit under their own header (as in the terminal UI): the global AI
            // page and the repository's one carry the same title.
            if page.is_repo_scoped() && !in_repo_group {
                in_repo_group = true;
                let label = self.repo_label().map(|l| screen::repo_line(l).to_string());
                sidebar = sidebar.child(
                    v_flex()
                        .debug_selector(|| "settings-group-repo".into())
                        .mt(zpx(14.0))
                        .child(group_header(
                            screen::REPO_SPECIFIC.get(),
                            &skin,
                            true,
                            window,
                        ))
                        .children(label.map(|l| {
                            div()
                                .px_5()
                                .text_sm()
                                .truncate()
                                .text_color(skin.text)
                                .child(SharedString::from(l))
                        })),
                );
            }
            let me = me.clone();
            let on = page == self.page();
            let keyboard_here = self.zone() == Zone::Sections;
            let title = page_title(page);
            // A title too long for the menu ends in an ellipsis inside the row's padding and shows whole
            // in its tooltip.
            let rem = window.rem_size().as_f32();
            let cut = cut_in_menu(window, &title, false, rem * (1.5 + 0.75));
            sidebar = sidebar.child(
                div()
                    .id(("set-page", n))
                    .debug_selector(move || format!("settings-page-{n}"))
                    .w_full()
                    .h(zpx(22.0))
                    .pl_6()
                    .pr_3()
                    .flex()
                    .items_center()
                    .text_sm()
                    .when(cut, |d| {
                        d.tooltip(crate::util::path_label::owned_tip(title.clone()))
                    })
                    .cursor_pointer()
                    .text_color(if on { skin.text } else { skin.muted })
                    .when(on && keyboard_here, |d| d.bg(skin.selection))
                    .when(on && !keyboard_here, |d| d.bg(skin.hover))
                    .hover(|d| d.bg(skin.hover).text_color(skin.text))
                    // The section list wears one badge, on the current section (the terminal UI's).
                    .when(on, |d| d.nav_spot_ranked(badge_rank::SECTION))
                    .child(
                        div()
                            .debug_selector(move || format!("settings-page-text-{n}"))
                            .min_w_0()
                            .truncate()
                            .child(title),
                    )
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| v.choose_page(page, window, cx));
                    }),
            );
        }

        // The geometry of the page: one value column from its widest label, in cells of the font. A list
        // tab puts the list on the left (a third of the body, 26 to 36 cells) and the rows right of it;
        // under 72 cells the list is stacked above the rows (the terminal's `list_page.rs`).
        let body_px =
            window.viewport_size().width.as_f32() - zpx(CELL).as_f32() * SIDEBAR_CELLS as f32;
        let body_cells = cells_in(body_px);
        let integrations = self.page() == Page::Integrations;
        let integ_profiles = PrefsStore::get(cx).common().integrations.clone();
        let list_tab = self.list_shown() && !integrations;
        let narrow = body_cells < NARROW_CELLS;
        let list_cells = if narrow {
            body_cells
        } else {
            (body_cells / 3).clamp(26, 36)
        };
        let detail_cells = if list_tab && !narrow {
            body_cells.saturating_sub(list_cells + 2)
        } else if integrations {
            body_cells.saturating_sub(31)
        } else {
            body_cells
        };
        let width = detail_cells.saturating_sub(4);
        let widest = vis
            .iter()
            .filter_map(|v| match v {
                Vis::Item(p, i) => self.item(*p, *i),
                _ => None,
            })
            .filter(|item| is_labelled(item))
            .map(|item| width_of(&item.row.label))
            .max()
            .unwrap_or(0);
        let geo = Geo::new(widest, width);

        let mut list = v_flex()
            .id("settings-rows")
            .debug_selector(|| "settings-rows".into())
            .flex_1()
            .min_w_0()
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pb_3();
        let rows_have_keyboard = self.zone() == Zone::Rows;
        let mut list_pane: Option<AnyElement> = None;
        // The Integrations page: the products' list left, the selected product's view right.
        let mut kinds_block: Option<AnyElement> = None;
        let mut detail = v_flex().flex_1().min_w_0();
        let keys_tab =
            self.page() == Page::Keybindings && self.sub_tab() == super::view::SubTab::List;
        let mut last_ctx = None;
        // The Workflow page's save bar (its last row) is pinned under the scrolling rows, always in
        // view, as the terminal UI's (`wf_sticky_rows`).
        let pinned_ix = (self.page() == Page::Workflow)
            .then(|| vis.iter().rposition(|v| matches!(v, Vis::Item(..))))
            .flatten();
        let mut pinned: Option<AnyElement> = None;
        if keys_tab {
            list = list.child(self.keys_header(&skin, &me));
        }
        let mut form_placed = false;
        for (ix, v) in vis.iter().enumerate() {
            let selected = ix == self.selected && rows_have_keyboard;
            match v {
                Vis::Item(p, i) => {
                    if let Some(item) = self.item(*p, *i) {
                        let line = integrations
                            .then(|| {
                                self.integration_line(
                                    ix,
                                    item,
                                    selected,
                                    &geo,
                                    &skin,
                                    &me,
                                    &integ_profiles,
                                )
                            })
                            .flatten()
                            .unwrap_or_else(|| {
                                self.item_line(ix, item, selected, &geo, &skin, &me)
                            });
                        // A profile's rows are one block of the scrolling list: the selected one is
                        // brought into view by its own bounds (the terminal UI scrolls its card).
                        let line = if kinds_block.is_some() && selected {
                            self.revealing(line)
                        } else {
                            line
                        };
                        if kinds_block.is_some() {
                            // The open connect form takes the detail pane under the profile strip
                            // (which stays, as the terminal UI's), in place of the profile's rows: the
                            // empty state's own Connect button (the same action) goes with them.
                            let strip = !form_placed
                                && item.key.as_deref().is_some_and(|k| {
                                    k.starts_with(crate::settings::integrations::rows::ADD_KEY)
                                });
                            match &self.int_form {
                                None => detail = detail.child(line),
                                Some(form) if strip => {
                                    form_placed = true;
                                    detail = detail.child(line).child(
                                        div()
                                            .debug_selector(|| "int-inline-form".into())
                                            .w_full()
                                            .child(form.clone()),
                                    );
                                }
                                Some(_) => {}
                            }
                        } else if pinned_ix == Some(ix) {
                            pinned = Some(
                                div()
                                    .debug_selector(|| "settings-pinned".into())
                                    .flex_none()
                                    .w_full()
                                    .pt_1()
                                    .pb_3()
                                    .child(line)
                                    .into_any_element(),
                            );
                        } else {
                            list = list.child(line);
                        }
                    }
                }
                Vis::List(_) if integrations => {
                    kinds_block = Some(self.kind_list(
                        &integ_profiles,
                        self.zone() == Zone::List,
                        &skin,
                        &me,
                    ));
                    detail = detail.child(self.kind_header(&skin));
                }
                Vis::List(_) => {
                    let block = self.list_block(ix, self.zone() == Zone::List, &skin, &me);
                    if list_tab {
                        list_pane = Some(block);
                    } else {
                        list = list.child(block);
                    }
                }
                Vis::Binding(b) => {
                    if let Some(row) = self.bindings.get(*b) {
                        // The shortcuts are grouped under their context, as the terminal groups them.
                        if last_ctx != Some(row.ctx) {
                            last_ctx = Some(row.ctx);
                            list = list.child(
                                div()
                                    .px(cells(1))
                                    .pt(zpx(8.0))
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(skin.accent)
                                    .child(row.ctx.title().get()),
                            );
                        }
                        list = list.child(self.keys_row_line(ix, *b, row, selected, &skin, &me));
                    }
                }
            }
        }

        if let Some(kinds) = kinds_block {
            list = list.child(
                h_flex()
                    .debug_selector(|| "settings-integrations".into())
                    .w_full()
                    .items_start()
                    .pt(zpx(14.0))
                    .child(kinds)
                    .child(div().flex_none().w(px(1.0)).self_stretch().bg(skin.border))
                    .child(detail.pl(cells(1))),
            );
        }

        let message = self.message().cloned();
        let body_title = if self.page().is_repo_scoped() {
            screen::page_title_repo(self.page().title())
        } else {
            screen::page_title_global(self.page().title())
        };
        let strip = self.shows_tabs().then(|| self.tab_strip(&skin, &me));
        let content = match list_pane {
            Some(pane) if narrow => v_flex()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .debug_selector(|| "settings-list-pane".into())
                        .flex_none()
                        .max_h(zpx(CELL * 2.5 * 8.0 + 90.0))
                        .px(cells(1))
                        .child(pane),
                )
                .child(list)
                .into_any_element(),
            Some(pane) => h_flex()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(
                    div()
                        .debug_selector(|| "settings-list-pane".into())
                        .w(cells(list_cells + 2))
                        .flex_none()
                        .h_full()
                        .pl(cells(1))
                        .child(pane),
                )
                .child(list)
                .into_any_element(),
            None if keys_tab => v_flex()
                .flex_1()
                .min_h_0()
                .child(list)
                .child(self.keys_details(&skin))
                .into_any_element(),
            None => list.into_any_element(),
        };
        let content = match pinned {
            Some(bar) => v_flex()
                .flex_1()
                .min_h_0()
                .child(content)
                .child(bar)
                .into_any_element(),
            None => content,
        };
        let results = self.auth_results().to_vec();
        let results_panel = (!results.is_empty() && self.page() == Page::RepoAuth).then(|| {
            let me = me.clone();
            let mut lines = v_flex().gap_0p5().flex_1().min_w_0();
            lines = lines.child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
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
            .relative()
            // `Ctrl+N`: the controls painted from here on wear the Settings screen's badges.
            .child(
                gpui_kit::canvas(
                    |b, _, cx| crate::commands::dialog_badges::begin_settings(b, cx),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.clear_flash(cx)),
            )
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
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(screen::TITLE.get()),
                    )
                    .child(
                        div()
                            .id("settings-close")
                            .debug_selector(|| "settings-close".into())
                            .px_2()
                            .rounded(zpx(3.0))
                            .cursor_pointer()
                            .hover(|d| d.bg(skin.hover))
                            .nav_spot_ranked(badge_rank::CROSS)
                            // The terminal UI's frame cross (`chrome::widgets`), as the other panels.
                            .child("\u{00D7}")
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
                            .w(zpx(MENU_WIDTH))
                            .flex_none()
                            .h_full()
                            .bg(skin.side_bg)
                            .border_r_1()
                            .border_color(skin.border)
                            .child({
                                let bounds = self.search_bounds.clone();
                                // Its badge gives the field the keyboard (a click may land in the padding).
                                let focus = me.clone();
                                let press: crate::commands::dialog_badges::Press =
                                    std::rc::Rc::new(move |window, cx| {
                                        focus.update(cx, |v, cx| v.focus_search(window, cx)).ok();
                                    });
                                div()
                                    .debug_selector(|| "settings-search".into())
                                    .relative()
                                    .child(crate::commands::dialog_badges::ranked_spot(
                                        None,
                                        Some(press),
                                        badge_rank::SEARCH,
                                    ))
                                    .flex_none()
                                    .p_2()
                                    .child(Input::new(&self.search).cleanable(true))
                                    .child(
                                        gpui_kit::canvas(
                                            move |b, _, _| bounds.set(b),
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .size_full(),
                                    )
                                    .children(self.search_popup_view(&skin, &me))
                            })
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
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .child(
                                div()
                                    .debug_selector(|| "settings-title".into())
                                    .flex_none()
                                    .px(cells(1))
                                    .h(zpx(22.0))
                                    // The page's header stays over its scrolling rows: opaque, closed by a
                                    // hairline, the rows' clip a few pixels under it, so a row scrolled half
                                    // out of view never runs into the header's text (the terminal UI's
                                    // header line hides what is under it).
                                    .bg(skin.bg)
                                    .border_b_1()
                                    .border_color(skin.border)
                                    .mb(zpx(4.0))
                                    .flex()
                                    .items_center()
                                    .text_sm()
                                    .text_color(skin.text)
                                    .child(SharedString::from(body_title)),
                            )
                            .children(strip)
                            .child(content),
                    ),
            )
            .children(results_panel)
            .children(message.is_some().then(|| {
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
                        message.map(|m| m.text).unwrap_or_default(),
                    ))
            }))
            .children(crate::commands::dialog_badges::overlay(
                crate::commands::dialog_badges::SETTINGS,
                cx,
            ))
    }
}

/// The section menu's width at 100 % zoom.
const MENU_WIDTH: f32 = 230.0;

/// Whether `text` at `text_sm` (bold or not) is wider than the section menu leaves it beside
/// `padding` px: the menu then ends it in an ellipsis and its tooltip shows it whole.
fn cut_in_menu(window: &Window, text: &str, bold: bool, padding: f32) -> bool {
    // The menu's right border takes a pixel.
    let room = zpx(MENU_WIDTH).as_f32() - 1.0 - padding;
    crate::util::bar_fit::text_width(window, text, bold, 0.875) > room
}

/// A heading of the section menu (muted, bold, as the terminal UI draws it): one line (a long one, the
/// Italian "Impostazioni specifiche del repository", never wraps onto a second line), ended by an ellipsis
/// inside its padding when it does not fit, then shown whole in its tooltip.
fn group_header(
    text: &str,
    skin: &Skin,
    repo: bool,
    window: &Window,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let cut = cut_in_menu(window, text, true, 2.0 * 0.75 * window.rem_size().as_f32());
    let text = SharedString::from(text.to_string());
    div()
        .id(SharedString::from(format!("settings-head-{text}")))
        .debug_selector(move || {
            if repo {
                "settings-head-repo".into()
            } else {
                "settings-head".into()
            }
        })
        .px_3()
        .text_sm()
        .truncate()
        .font_weight(gpui_kit::FontWeight::BOLD)
        .text_color(skin.muted)
        .when(cut, |d| {
            d.tooltip(crate::util::path_label::owned_tip(text.to_string()))
        })
        .child(text)
}

fn page_title(page: Page) -> String {
    page.title().to_string()
}

/// Whether a row has the label and control shape (the others draw their own lines).
fn is_labelled(item: &Item) -> bool {
    let row = &item.row;
    let self_labelled = matches!(&row.control, Control::Buttons(b)
        if row.label.is_empty() || (b.len() == 1 && b[0].label == row.label));
    !matches!(
        row.control,
        Control::Heading | Control::Chips(_) | Control::Area(_)
    ) && !(matches!(&row.control, Control::Info(t) if t.is_empty()) && row.coming.is_none())
        && !self_labelled
}
