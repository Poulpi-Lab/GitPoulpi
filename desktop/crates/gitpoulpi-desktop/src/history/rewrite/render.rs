//! The workbench's screen: the header (recipe name, scope, Add / Load / Save, the close control), the rules
//! list, the detail pane of the rule under the cursor, the preview pane (Summary, Commits, Refs, Impact) and
//! the footer with Preview, Apply and Cancel. Nothing here decides anything: every control calls a method
//! of the model, the same one a `rewrite.*` key reaches.

use crate::check::Checkbox;
use crate::zoom::zpx;
use gitpoulpi_core::domain::rewrite::{PushState, RewriteWarning};
use gitpoulpi_i18n::msg::{self, rewrite_view as t};
use gitpoulpi_link::rewrite_rules::{RuleGroup, RuleTemplateKit as _, Validation};
use gitpoulpi_session::RecipePlace;
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::preview_text::{ref_line, ref_short, row_text, time_text, warning_text};
use super::scope::{self, ScopeKind};
use super::{PlanState, RewriteEvent, RewriteView, Run, Tab, ROW_FILTERS};
use crate::theme::Skin;

pub(super) fn button(
    skin: &Skin,
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    // The terminal UI's `dialog_kit::button`: a filled cell, no frame.
    let (fill, text, hover) = (skin.button, skin.on_button, skin.button_hover(primary));
    let hover = if primary { hover } else { skin.button_hover };
    let el = div()
        .id(id)
        .px_3()
        .h(zpx(26.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .bg(fill)
        .text_sm()
        .text_color(text)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(label.into());
    if primary {
        crate::theme::primary_button(el, skin)
    } else {
        el
    }
}

/// [`button`], or the terminal UI's disabled button when `enabled` is false: flat and dim, no hover.
pub(super) fn button_or_off(
    skin: &Skin,
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    enabled: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    if enabled {
        return button(skin, id, label, primary);
    }
    div()
        .id(id)
        .px_3()
        .h(zpx(26.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .bg(skin.tb_disabled_bg)
        .text_sm()
        .text_color(skin.disabled)
        .child(label.into())
}

pub(super) fn short(oid: &gitpoulpi_core::domain::Oid) -> String {
    oid.to_hex()[..7].to_string()
}

/// A dropdown field, "value ▾" (the terminal UI's `combo`): the input colour, the value and the arrow.
pub(super) fn combo(
    id: &'static str,
    value: String,
    open: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = skin.hover;
    h_flex()
        .id(id)
        .debug_selector(move || id.to_string())
        .min_w(zpx(150.0))
        .h(zpx(24.0))
        .px_2()
        .gap_2()
        .items_center()
        .rounded(zpx(3.0))
        .bg(if open { skin.selection } else { skin.input_bg })
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .text_sm()
        .child(div().flex_1().min_w_0().truncate().child(value))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(skin.muted)
                .child("\u{25BE}"),
        )
}

/// A row of a dropdown list: the highlighted one in the selection colour, the one in force in the accent
/// colour, a check box for a checklist row, a dim note after the label (the terminal UI's `PopupRow`, drawn
/// by `paint_popup`).
pub(super) fn menu_row(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    note: Option<String>,
    checked: Option<bool>,
    highlighted: bool,
    current: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (hover, sel, muted, accent) = (skin.hover, skin.selection, skin.muted, skin.accent);
    h_flex()
        .id(id)
        .px_2()
        .gap_2()
        .h(zpx(22.0))
        .items_center()
        .text_sm()
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .when(highlighted, move |d| d.bg(sel))
        .when_some(checked, |d, on| {
            d.child(div().flex_none().child(if on { "[x]" } else { "[ ]" }))
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(current, move |d| d.text_color(accent))
                .child(label),
        )
        .when_some(note, move |d, note| {
            d.child(div().flex_none().text_color(muted).child(note))
        })
}

/// The frame of a dropdown list; a press outside it closes it (the terminal UI's popup shield).
pub(super) fn menu_list(
    id: &'static str,
    rows: Vec<AnyElement>,
    skin: &Skin,
    cx: &mut Context<RewriteView>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    v_flex()
        .id(id)
        .on_mouse_down_out(cx.listener(|this, _, _, cx| this.dismiss_menus(cx)))
        .debug_selector(move || id.to_string())
        .occlude()
        .min_w(zpx(200.0))
        .max_h(zpx(360.0))
        .overflow_y_scroll()
        .py_1()
        .bg(skin.bg)
        .border_1()
        .border_color(skin.border_focused)
        .rounded(zpx(3.0))
        .shadow_md()
        .children(rows)
}

/// A dropdown list under the control it belongs to: put it right after the control in a column. The list
/// hangs from the column's bottom edge (an anchored element alone would sit at the column's top).
pub(super) fn float_below(list: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .top_full()
        .left_0()
        .child(
            gpui_kit::deferred(
                gpui_kit::anchored()
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(list),
            )
            .with_priority(2),
        )
        .into_any_element()
}

/// A dropdown list above the control it belongs to (Save and Load, at the bottom right): put it in the
/// control's column. The list stands on the column's top edge, its right edge on the control's, so it stays
/// over the workbench as the terminal UI keeps it inside the panel.
pub(super) fn float_above(list: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .right_0()
        .child(
            gpui_kit::deferred(
                gpui_kit::anchored()
                    .anchor(gpui_kit::Anchor::BottomRight)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(list),
            )
            .with_priority(2),
        )
        .into_any_element()
}

/// A framed pane with its title on the top edge (the terminal UI's `pane`), the accent frame while it has
/// the keys.
pub(super) fn pane(
    id: &'static str,
    title: String,
    focused: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    v_flex()
        .id(id)
        .debug_selector(move || id.to_string())
        .min_h_0()
        .gap_1()
        .px_2()
        .pb_1()
        .border_1()
        .rounded(zpx(3.0))
        .border_color(if focused {
            skin.border_focused
        } else {
            skin.border
        })
        .child(
            div()
                .pt_1()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(if focused { skin.accent } else { skin.text })
                .child(title),
        )
}

impl RewriteView {
    /// The frame's title row: "Rewrite history" and the close cross (the terminal UI draws both on the panel's
    /// top border).
    fn title_row(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .gap_2()
            .items_center()
            .px_2()
            .pt_1()
            .child(
                crate::weight::set(div(), "rewrite-title", true)
                    .child(t::TITLE.get().trim().to_string()),
            )
            .when_some(self.proposal.as_ref(), |d, mark| {
                d.child(
                    div()
                        .id("rewrite-proposed")
                        .text_xs()
                        .text_color(skin.accent)
                        .child(format!(
                            "{} {}",
                            crate::agent_view::SPARK,
                            msg::ui_intent::proposed_by(mark.client())
                        )),
                )
            })
            .child(div().flex_1())
            .child(
                crate::panels::editor::view::close_cross("rewrite-close", skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(RewriteEvent::Close))),
            )
            .into_any_element()
    }

    /// The scope bar (the terminal UI's `paint_scope_bar`): "Scope", the kind's dropdown, "Choose..." for a
    /// refs scope, "Only commits after X" when the Log named one, "Tags", and the plan's counts.
    fn scope_row(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let current = self.scope_kind();
        let since_on = scope::since(&self.recipe).is_some();
        let kind_label = current
            .map(|k| k.label().get().to_string())
            .unwrap_or_default();
        let scope_list = self.scope_menu.map(|at| {
            let rows = self
                .scope_kinds()
                .into_iter()
                .enumerate()
                .map(|(ix, k)| {
                    menu_row(
                        ("rewrite-scope-kind", ix),
                        k.label().get().to_string(),
                        None,
                        None,
                        ix == at,
                        Some(k) == current,
                        skin,
                    )
                    .debug_selector(move || format!("rewrite-scope-kind-{ix}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_scope(ix, cx)))
                    .into_any_element()
                })
                .collect();
            float_below(menu_list("rewrite-scope-menu", rows, skin, cx))
        });
        let refs_list = self.refs_menu.map(|at| {
            let rows = self
                .ref_choices()
                .into_iter()
                .enumerate()
                .map(|(ix, c)| {
                    menu_row(
                        ("rewrite-ref-choice", ix),
                        c.name,
                        None,
                        Some(c.checked),
                        ix == at,
                        false,
                        skin,
                    )
                    .debug_selector(move || format!("rewrite-ref-choice-{ix}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_ref(ix, cx)))
                    .into_any_element()
                })
                .collect();
            float_below(menu_list("rewrite-refs-menu", rows, skin, cx))
        });
        let counts = self.plan.as_ref().map(|plan| {
            let c = scope::counts(plan);
            format!(
                "\u{b7} {}, {}, {}",
                t::counts_branches(u64::from(c.branches)),
                t::counts_tags(u64::from(c.tags)),
                t::counts_commits(c.commits)
            )
        });
        // The label shows which zone has the keys, as the terminal UI draws a focused Scope bar.
        let focused = self.scope_focused();
        h_flex()
            .id("rewrite-scope-row")
            .gap_2()
            .items_center()
            .px_2()
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.focus_scope(cx)),
            )
            .child(
                div()
                    .debug_selector(move || {
                        if focused {
                            "rewrite-scope-label-focused".into()
                        } else {
                            "rewrite-scope-label".into()
                        }
                    })
                    // The terminal UI's label is bold either way, in the accent when focused.
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .when(focused, |d| d.text_color(skin.border_focused))
                    .text_sm()
                    .child(t::SCOPE_LABEL.get()),
            )
            .child(
                v_flex()
                    .relative()
                    .child(
                        combo("rewrite-scope", kind_label, self.scope_menu.is_some(), skin)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_scope_menu(cx))),
                    )
                    .children(scope_list),
            )
            .when(current == Some(ScopeKind::Refs), |d| {
                d.child(
                    v_flex()
                        .relative()
                        .child(
                            button(skin, "rewrite-choose-refs", t::CHOOSE_REFS.get(), false)
                                .debug_selector(|| "rewrite-choose-refs".into())
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_refs_menu(cx))),
                        )
                        .children(refs_list),
                )
            })
            .when(
                current == Some(ScopeKind::CurrentBranch) && self.scope_ctx.since.is_some(),
                |d| {
                    d.child(
                        Checkbox::new("rewrite-since")
                            .label(
                                self.scope_ctx
                                    .since
                                    .map(|s| t::since_check(short(&s)))
                                    .unwrap_or_default(),
                            )
                            .checked(since_on)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_since(cx))),
                    )
                },
            )
            .child(
                Checkbox::new("rewrite-tags")
                    .label(t::TAGS_CHECK.get())
                    .checked(self.recipe.scope_options.include_tags)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_tags(cx))),
            )
            .when_some(counts, |d, text| {
                d.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(text),
                )
            })
            .into_any_element()
    }

    /// The Add menu: the terminal UI's dropdown under "+ Add rule", the templates with their group headings,
    /// the highlighted one in the selection colour; it floats over the panes instead of pushing them down,
    /// and scrolls past its height.
    fn add_menu_panel(&self, at: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (accent, hover, sel) = (skin.accent, skin.hover, skin.selection);
        let order = super::add_menu_order();
        let mut list = v_flex()
            .id("rewrite-add-menu")
            .debug_selector(|| "rewrite-add-menu".into())
            .w(zpx(300.0))
            .max_h(zpx(420.0))
            .overflow_y_scroll()
            .py_1()
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border_focused)
            .rounded(zpx(3.0))
            .shadow_md()
            .text_sm();
        // The terminal UI's list (`rewrite_view/popup.rs`, `popup_rows`): every template in `RuleTemplate::ALL`
        // order, a group's heading above the first template of a run of that group.
        let mut last: Option<RuleGroup> = None;
        for (ix, template) in order.into_iter().enumerate() {
            if last != Some(template.group()) {
                last = Some(template.group());
                list = list.child(
                    div()
                        .px_2()
                        .h(zpx(22.0))
                        .flex()
                        .items_center()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(accent)
                        .child(template.group().label().get().to_string()),
                );
            }
            let off = template
                .disabled_reason_with(cfg!(feature = "rewrite-scripts"))
                .is_some();
            list = list.child(
                div()
                    .id(("rewrite-template", ix))
                    .debug_selector(move || format!("rewrite-template-{ix}"))
                    .pl(zpx(18.0))
                    .pr_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(ix == at, move |d| d.bg(sel))
                    .when(off, |d| d.opacity(0.5))
                    .child(template.label().get().to_string())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_template(template, window, cx)
                    })),
            );
        }
        float_below(
            div()
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| this.dismiss_menus(cx)))
                .child(list),
        )
    }

    /// The Rules pane (the terminal UI's `paint_rules`): one row per rule, "[x] <n> <name>  <detail>", the
    /// selected row with its ▲ ▼ ✕ controls at the right; under the list "+ Add rule ▾" (and "Restore the
    /// deleted rule" after a delete), then the recipe's name.
    fn rules_pane(&self, focused: bool, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
        let rows = self.rule_rows();
        let n = rows.len();
        let control = |id: (&'static str, usize), label: &'static str, on: bool| {
            div()
                .id(id)
                .debug_selector(move || format!("{}-{}", id.0, id.1))
                .flex_none()
                .px_1()
                .rounded(zpx(3.0))
                .text_xs()
                .when(on, move |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
                .when(!on, move |d| d.text_color(muted))
                .child(label)
        };
        let list = v_flex()
            .id("rewrite-rule-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t::EMPTY_RULES.get()),
                )
            })
            .children(rows.into_iter().enumerate().map(|(ix, row)| {
                let selected = ix == self.cursor();
                let title = row
                    .custom
                    .clone()
                    .unwrap_or_else(|| row.label.get().to_string());
                // A rule that needs a tool the machine lacks is greyed and says which (the terminal UI's
                // `needs_tool` note in the warning colour instead of the rule's detail).
                let missing = self.missing_tools(ix);
                let greyed = !missing.is_empty();
                let (note, note_color) = match missing.first() {
                    Some(m) => (t::needs_tool(m.tool.name()), skin.warning),
                    None => (row.detail.clone(), muted),
                };
                let disabled = skin.disabled;
                h_flex()
                    .id(("rewrite-rule", ix))
                    .gap_1()
                    .items_center()
                    .h(zpx(22.0))
                    .rounded(zpx(2.0))
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(selected, move |d| d.bg(sel))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.select_rule(ix, window, cx)),
                    )
                    .child(
                        Checkbox::new(("rewrite-rule-on", ix))
                            .checked(row.enabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_rule(ix, window, cx);
                                this.toggle_rule(cx);
                            })),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(zpx(12.0))
                            .text_sm()
                            .child(
                                div()
                                    .debug_selector(move || format!("rewrite-rule-title-{ix}"))
                                    .flex_none()
                                    .when(!row.enabled, |d| d.text_color(muted))
                                    .when(greyed, |d| d.text_color(disabled))
                                    .child(format!("{} {title}", row.number)),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("rewrite-rule-detail-{ix}"))
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(note_color)
                                    .child(note),
                            ),
                    )
                    .when(selected, |d| {
                        d.child(
                            control(("rewrite-rule-up", ix), " \u{25B2} ", ix > 0).on_click(
                                cx.listener(|this, _, window, cx| this.move_rule(-1, window, cx)),
                            ),
                        )
                        .child(
                            control(("rewrite-rule-down", ix), " \u{25BC} ", ix + 1 < n).on_click(
                                cx.listener(|this, _, window, cx| this.move_rule(1, window, cx)),
                            ),
                        )
                        .child(
                            control(("rewrite-rule-delete", ix), " \u{2715} ", true).on_click(
                                cx.listener(|this, _, window, cx| this.delete_rule(window, cx)),
                            ),
                        )
                    })
            }));
        let add = h_flex()
            .gap_2()
            .items_center()
            .child(
                v_flex()
                    .relative()
                    .child(
                        div()
                            .id("rewrite-add")
                            .debug_selector(|| "rewrite-add".into())
                            .px_1()
                            .h(zpx(22.0))
                            .flex()
                            .items_center()
                            .rounded(zpx(2.0))
                            .text_sm()
                            .text_color(skin.accent)
                            .cursor_pointer()
                            .hover(move |d| d.bg(hover))
                            .child(format!("{} \u{25BE}", t::ADD_RULE.get().trim()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.menu_just_closed("add") {
                                    return;
                                }
                                if this.add_menu_open() {
                                    this.close_menus(cx)
                                } else {
                                    this.open_add_menu(cx)
                                }
                            })),
                    )
                    .children(self.add_menu.map(|at| self.add_menu_panel(at, skin, cx))),
            )
            .when(self.can_restore(), |d| {
                d.child(
                    div()
                        .id("rewrite-restore")
                        .debug_selector(|| "rewrite-restore".into())
                        .px_1()
                        .rounded(zpx(2.0))
                        .text_sm()
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .child(t::RESTORE_RULE.get())
                        .on_click(cx.listener(|this, _, window, cx| this.restore_rule(window, cx))),
                )
            });
        let recipe = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .text_color(muted)
                    .child(t::RECIPE.get()),
            )
            .child({
                use gpui_kit::component::Sizable as _;
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.name).small())
            });
        pane(
            "rewrite-rules",
            t::RULES_TITLE.get().to_string(),
            focused,
            skin,
        )
        .size_full()
        .child(list)
        .child(add)
        .child(recipe)
        .into_any_element()
    }

    fn preview_pane(&self, focused: bool, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
        // The terminal UI's tabs: " Label " cells, the one on screen bold on the selection colour, the others
        // dim (`rewrite_view/preview.rs`, `paint_preview`).
        let (text, accent) = (skin.text, skin.accent);
        let tabs = h_flex()
            .gap_1()
            .overflow_x_hidden()
            .children(Tab::ALL.into_iter().map(|tab| {
                let on = tab == self.tab;
                crate::weight::set(
                    div().id(("rewrite-tab", tab as usize)),
                    format!("rewrite-tab-{}", tab as usize),
                    on,
                )
                .flex_none()
                .px_2()
                .h(zpx(22.0))
                .flex()
                .items_center()
                .text_sm()
                .cursor_pointer()
                .text_color(if on { text } else { muted })
                .hover(move |d| d.bg(hover).text_color(text))
                // The terminal UI's lit tab: bold in the accent on the selection.
                .when(on, move |d| d.bg(sel).text_color(accent))
                .child(tab.label())
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
            }));
        let body: AnyElement = if self.tab.is_analysis() {
            self.analysis_tab(skin, cx)
        } else {
            match &self.run {
                Run::Previewing { .. } => div()
                    .text_sm()
                    .text_color(skin.text)
                    .child(t::PREVIEW_RUNNING.get())
                    .into_any_element(),
                Run::Applying { .. } => div()
                    .text_sm()
                    .text_color(skin.text)
                    .child(t::APPLYING.get())
                    .into_any_element(),
                // The result panel (the terminal UI's `paint_result`, `rewrite_view/push.rs`): what was
                // rewritten, the refs it moved, then the hint and Undo / Purge old history / Close.
                Run::Done(outcome) => v_flex()
                    .id("rewrite-done")
                    .size_full()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(skin.accent)
                            .child(self.result_headline(outcome.commits_changed)),
                    )
                    .child(self.push_part(outcome, skin, cx))
                    .child(div().text_sm().text_color(muted).child(t::DONE_HINT.get()))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                // The workbench closes as the rewrite is taken back: a second Undo
                                // there would take back an older entry than the one it shows (the
                                // terminal UI's `RewriteKeyOutcome::Undo`).
                                button(skin, "rewrite-undo", t::BTN_UNDO.get(), true)
                                    .debug_selector(|| "rewrite-undo".into())
                                    .on_click(cx.listener(|_, _, window, cx| {
                                        crate::commands::run_id_later("global.undo", window, cx);
                                        cx.emit(RewriteEvent::Close);
                                    })),
                            )
                            .child(
                                button(
                                    skin,
                                    "rewrite-purge-open",
                                    msg::rewrite_purge::BUTTON_OPEN.get(),
                                    false,
                                )
                                .when(self.busy(), |d| d.opacity(0.5))
                                .on_click(cx.listener(|this, _, _, cx| this.open_purge(false, cx))),
                            )
                            .child(
                                button(skin, "rewrite-result-close", t::BTN_CLOSE.get(), false)
                                    .debug_selector(|| "rewrite-result-close".into())
                                    .on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(RewriteEvent::Close)),
                                    ),
                            ),
                    )
                    .into_any_element(),
                Run::Idle => match &self.plan {
                    None => div()
                        .text_sm()
                        .text_color(muted)
                        .child(t::PREVIEW_EMPTY.get())
                        .into_any_element(),
                    Some(_) => self.plan_tab(skin, cx),
                },
            }
        };
        pane(
            "rewrite-preview",
            t::PREVIEW_TITLE.get().to_string(),
            focused,
            skin,
        )
        .size_full()
        .when(!matches!(self.run, Run::Done(_)), |d| {
            d.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .justify_between()
                    // The tabs keep their room; the progress gives way (the terminal UI shortens it).
                    .child(tabs.flex_none())
                    .children(self.analysis_strip(skin)),
            )
        })
        .when(
            self.plan.is_some()
                && !self.tab.is_analysis()
                && self.plan_state != PlanState::Current
                && matches!(self.run, Run::Idle),
            |d| {
                d.child(
                    div()
                        .debug_selector(|| "rewrite-stale-banner".into())
                        .text_sm()
                        .text_color(skin.warning)
                        .child(match self.plan_state {
                            PlanState::Stale => t::B_STALE.get(),
                            _ => t::B_PREVIEW_AGAIN.get(),
                        }),
                )
            },
        )
        .child(
            div()
                .id("rewrite-preview-body")
                .debug_selector(|| "rewrite-preview-body".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
        .into_any_element()
    }

    /// The tabs that show the plan (the terminal UI's `paint_summary`, `paint_commits`, `paint_refs` and
    /// `paint_impact`, `crates/gitpoulpi-tui/src/rewrite_view/preview.rs`).
    fn plan_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(plan) = &self.plan else {
            return div().into_any_element();
        };
        let (text, muted, warning) = (skin.text, skin.muted, skin.warning);
        let say = |s: String, color: gpui_kit::Hsla| {
            div()
                .text_sm()
                .text_color(color)
                .child(s)
                .into_any_element()
        };
        match self.tab {
            Tab::Summary => {
                let c = &plan.counts;
                let same = c.commits_walked.saturating_sub(c.commits_changed);
                let mut lines: Vec<AnyElement> = vec![div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(t::sum_commits(c.commits_changed, c.commits_walked, same))
                    .into_any_element()];
                if c.commits_dropped > 0 {
                    lines.push(say(t::sum_dropped(c.commits_dropped), text));
                }
                lines.push(say(
                    t::sum_refs(u64::from(c.refs_moved), u64::from(c.tags_moved)),
                    text,
                ));
                for line in self.extract_summary() {
                    lines.push(say(line, muted));
                }
                if c.blobs_changed > 0 {
                    lines.push(say(t::sum_blobs_changed(c.blobs_changed), text));
                }
                if c.lfs_blobs > 0 {
                    lines.push(say(
                        t::sum_lfs_in(
                            c.lfs_blobs,
                            gitpoulpi_app::rewrite_rules::form::format_size(c.lfs_bytes),
                            c.lfs_objects,
                        ),
                        text,
                    ));
                }
                if c.lfs_restored > 0 {
                    lines.push(say(t::sum_lfs_out(c.lfs_restored), text));
                }
                if c.blobs_skipped_binary > 0 {
                    lines.push(say(t::sum_skipped_binary(c.blobs_skipped_binary), warning));
                }
                if c.blobs_skipped_large > 0 {
                    lines.push(say(t::sum_skipped_large(c.blobs_skipped_large), warning));
                }
                if c.blobs_skipped_undecodable > 0 {
                    lines.push(say(
                        t::sum_skipped_undecodable(c.blobs_skipped_undecodable),
                        warning,
                    ));
                }
                if c.resigned > 0 {
                    lines.push(say(
                        t::sum_resigned(c.resigned, time_text(c.signing_millis)),
                        text,
                    ));
                }
                if c.message_hashes_updated > 0 {
                    lines.push(say(t::sum_hashes_updated(c.message_hashes_updated), text));
                }
                if c.encoding_left > 0 {
                    lines.push(say(t::sum_encoding_left(c.encoding_left), warning));
                }
                if c.message_hashes_left > 0 {
                    lines.push(say(t::sum_hashes_left(c.message_hashes_left), warning));
                }
                // One line per enabled rule: what it touched, in the warning colour when nothing.
                for (i, row) in self.rule_rows().iter().enumerate() {
                    if !row.enabled {
                        continue;
                    }
                    let commits = plan
                        .per_rule
                        .iter()
                        .find(|r| r.rule == i)
                        .map_or(0, |r| r.commits);
                    let name = row
                        .custom
                        .clone()
                        .unwrap_or_else(|| row.label.get().to_string());
                    lines.push(if commits == 0 {
                        say(t::sum_rule_nothing(i + 1, name), warning)
                    } else {
                        say(t::sum_rule_count(i + 1, name, commits), muted)
                    });
                }
                for w in &plan.warnings {
                    lines.push(say(warning_text(w), warning));
                }
                // Pushed commits and an author rule: a `.mailmap` would do; a blank line above the offer.
                let offer = self.mailmap_offer_row(skin, cx);
                v_flex()
                    .id("rewrite-summary")
                    .children(lines)
                    .when_some(offer, |d, offer| d.child(div().pt(zpx(18.0)).child(offer)))
                    .into_any_element()
            }
            Tab::Commits => {
                let rows = &self.rows;
                let filter = ROW_FILTERS
                    .iter()
                    .find(|(f, _)| *f == rows.filter)
                    .map_or("", |(_, m)| m.get());
                let filter_list = self.filter_menu.map(|at| {
                    let items = ROW_FILTERS
                        .iter()
                        .enumerate()
                        .map(|(ix, (f, label))| {
                            menu_row(
                                ("rewrite-filter-row", ix),
                                label.get().to_string(),
                                None,
                                None,
                                ix == at,
                                *f == rows.filter,
                                skin,
                            )
                            .debug_selector(move || format!("rewrite-filter-row-{ix}"))
                            .on_click(cx.listener(move |this, _, _, cx| this.pick_filter(ix, cx)))
                            .into_any_element()
                        })
                        .collect();
                    float_below(menu_list("rewrite-filter-menu", items, skin, cx))
                });
                let head = h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        v_flex()
                            .relative()
                            .child(
                                combo(
                                    "rewrite-filter",
                                    filter.to_string(),
                                    self.filter_menu.is_some(),
                                    skin,
                                )
                                .min_w(zpx(120.0))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.toggle_filter_menu(cx)),
                                ),
                            )
                            .children(filter_list),
                    )
                    .child(say(t::counts_commits(rows.total as u64), muted));
                let (hover, sel) = (skin.hover, skin.selection);
                // The row under the cursor has the selection colour while the keys are on the preview (the
                // terminal UI's `paint_commits`).
                let cursor = self.keys_in_preview().then_some(rows.cursor);
                let list = v_flex()
                    .id("rewrite-commit-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .children(rows.loaded.iter().enumerate().map(|(ix, row)| {
                        // A commit already on a remote gets the warning dot; one the rewrite removes stands
                        // out in the warning colour.
                        h_flex()
                            .id(("rewrite-commit-row", ix))
                            .debug_selector(move || format!("rewrite-commit-row-{ix}"))
                            .h(zpx(20.0))
                            .flex_none()
                            .text_sm()
                            .hover(move |d| d.bg(hover))
                            .when(cursor == Some(ix), move |d| d.bg(sel))
                            .on_click(cx.listener(move |this, ev: &gpui_kit::ClickEvent, _, cx| {
                                this.click_commit_row(ix, cx);
                                // A double press opens the drill-in, as Enter does.
                                if ev.click_count() >= 2 {
                                    this.open_drill(ix, cx);
                                }
                            }))
                            .child(
                                div()
                                    .flex_none()
                                    .w(zpx(16.0))
                                    .text_color(warning)
                                    .child(if row.pushed { "\u{25CF}" } else { "" }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(if row.new.is_none() { warning } else { text })
                                    .child(row_text(row)),
                            )
                            .into_any_element()
                    }));
                v_flex()
                    .id("rewrite-commits")
                    .size_full()
                    .child(head)
                    .when(rows.total == 0 && rows.loaded.is_empty(), |d| {
                        d.child(say(t::ROWS_NONE.get().to_string(), muted))
                    })
                    .child(list)
                    .when(rows.loaded.len() < rows.total, |d| {
                        d.child(
                            div().pt_1().child(
                                button(
                                    skin,
                                    "rewrite-more",
                                    msg::undo_safety::BTN_LOAD_MORE.get(),
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.more_rows(cx))),
                            ),
                        )
                    })
                    .into_any_element()
            }
            Tab::Refs => {
                let protected = self.protected();
                let moving: Vec<_> = plan.refs.iter().filter(|r| r.included).collect();
                let host = self.host().cloned();
                let unknown = host
                    .as_ref()
                    .and_then(gitpoulpi_app::rewrite_host::unknown_line);
                // The terminal UI's `paint_refs`: the moving refs fill the pane, the protected branches are
                // pinned to its bottom (at most half of it, scrolling on their own), and the line about the
                // host's protection under them, on the pane's last row.
                let moving_list = v_flex()
                    .id("rewrite-refs-moving")
                    .debug_selector(|| "rewrite-refs-moving".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(moving.is_empty() && protected.is_empty(), |d| {
                        d.child(say(t::REFS_NONE.get().to_string(), muted))
                    })
                    .children(moving.iter().map(|r| say(ref_line(r), text)));
                v_flex()
                    .id("rewrite-refs")
                    .size_full()
                    .child(moving_list)
                    .when(!protected.is_empty(), |d| {
                        let heading = h_flex()
                            .pt_1()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .child(t::REFS_PROTECTED.get()),
                            )
                            .child(
                                button(skin, "rewrite-prot-all", t::PROTECTED_ALL.get(), false)
                                    .on_click(cx.listener(|this, _, _, cx| this.protected_all(cx))),
                            )
                            .child(
                                button(skin, "rewrite-prot-none", t::PROTECTED_NONE.get(), false)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.protected_none(cx)),
                                    ),
                            );
                        let rows = protected.into_iter().enumerate().map(|(ix, e)| {
                            let name = e.name.clone();
                            let mut label = ref_short(&e.name).to_string();
                            if e.pushed {
                                label.push_str("  ");
                                label.push_str(t::REF_PUSHED.get());
                            }
                            if let Some(why) = host
                                .as_ref()
                                .and_then(|h| gitpoulpi_app::rewrite_host::host_label(h, &e.name))
                            {
                                label.push_str("  ");
                                label.push_str(&why);
                            }
                            Checkbox::new(("rewrite-prot", ix))
                                .label(label)
                                .checked(e.included)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_protected(&name, cx)
                                }))
                        });
                        d.child(
                            v_flex()
                                .debug_selector(|| "rewrite-refs-protected".into())
                                .flex_none()
                                .max_h(gpui_kit::relative(0.5))
                                .child(heading)
                                .child(
                                    v_flex()
                                        .id("rewrite-prot-list")
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .children(rows),
                                ),
                        )
                    })
                    .children(unknown.map(|line| div().flex_none().child(say(line, muted))))
                    .into_any_element()
            }
            Tab::Secrets | Tab::Identities | Tab::Size => self.analysis_tab(skin, cx),
            Tab::Impact => {
                let mut lines: Vec<AnyElement> = Vec::new();
                let mut any_pushed = false;
                for change in plan.refs.iter().filter(|r| r.included) {
                    if let PushState::OnRemote {
                        remote,
                        rewritten_on_remote,
                        ..
                    } = &change.pushed
                    {
                        any_pushed = true;
                        lines.push(say(
                            t::impact_pushed(
                                u64::from(*rewritten_on_remote),
                                ref_short(&change.name),
                                remote,
                            ),
                            warning,
                        ));
                    }
                }
                lines.push(say(
                    if any_pushed {
                        t::IMPACT_PRS.get().to_string()
                    } else {
                        t::IMPACT_NONE.get().to_string()
                    },
                    text,
                ));
                for w in &plan.warnings {
                    if matches!(
                        w,
                        RewriteWarning::SignaturesAffected { .. }
                            | RewriteWarning::SignedTagsDropped { .. }
                            | RewriteWarning::OtherBranchesKeepOldHistory { .. }
                            | RewriteWarning::StashesKeepOldHistory { .. }
                    ) {
                        lines.push(say(warning_text(w), warning));
                    }
                }
                v_flex()
                    .id("rewrite-impact")
                    .children(lines)
                    .into_any_element()
            }
        }
    }

    /// The notice row (the terminal UI's `paint_notice`): the last message, else why Apply is not available;
    /// "How to rewrite a protected branch" at its right end when the host protects a branch.
    fn notice_row(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        // The terminal UI's colours: a notice plain (an error in the danger colour), the field's error in the
        // danger colour, why Apply is not available dim.
        let field_error = self.detail.current().and_then(|f| f.error.clone());
        let line = if let Some(n) = &self.notice {
            (
                n.text.clone(),
                if n.error { skin.danger } else { skin.text },
            )
        } else if let Some(why) = field_error {
            (why, skin.danger)
        } else if let Some(m) = self.missing_tools(self.cursor()).first() {
            (m.line(), skin.warning)
        } else if let Some(why) = self
            .apply_blocker()
            .filter(|_| !matches!(self.run, Run::Done(_)))
        {
            (why, skin.muted)
        } else if self.plan_has_pushed() && !matches!(self.run, Run::Done(_)) {
            (t::FOOTER_PUSHED.get().to_string(), skin.warning)
        } else {
            (String::new(), skin.muted)
        };
        h_flex()
            .gap_2()
            .items_center()
            .px_2()
            .min_h(zpx(22.0))
            .child(
                // One line, cut at the end, as the terminal UI's notice row.
                div()
                    .id("rewrite-notice")
                    .debug_selector(|| "rewrite-notice".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(line.1)
                    .child(line.0),
            )
            .children(self.howto_button(skin, cx))
            .into_any_element()
    }

    /// The bottom row (the terminal UI's `paint_actions`): Preview, Apply (and Cancel while a preview runs) at
    /// the left; ✦ Create Rules with AI, Save ▾ and Load ▾ at the right.
    fn actions_row(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy();
        let can_apply = self.apply_blocker().is_none() && !matches!(self.run, Run::Done(_));
        let can_preview = !busy
            && matches!(
                self.validation(),
                Validation::Ok | Validation::NeedsExtractMode
            );
        let previewing = matches!(self.run, Run::Previewing { .. });
        let save_list = self.save_menu.map(|at| {
            let rows = [t::SAVE_SHARED.get(), t::SAVE_MINE.get()]
                .into_iter()
                .enumerate()
                .map(|(ix, label)| {
                    menu_row(
                        ("rewrite-save-row", ix),
                        label.to_string(),
                        None,
                        None,
                        ix == at,
                        false,
                        skin,
                    )
                    .debug_selector(move || format!("rewrite-save-row-{ix}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_save(ix, cx)))
                    .into_any_element()
                })
                .collect();
            float_above(menu_list("rewrite-save-menu", rows, skin, cx))
        });
        let load_list = self.load_menu.as_ref().map(|items| {
            let at = self.load_cursor;
            let rows = items
                .iter()
                .cloned()
                .enumerate()
                .map(|(ix, saved)| {
                    let place = match saved.place {
                        RecipePlace::Shared => t::PLACE_SHARED.get(),
                        RecipePlace::Mine => t::PLACE_MINE.get(),
                    };
                    menu_row(
                        ("rewrite-saved", ix),
                        saved.name.clone(),
                        Some(place.to_string()),
                        None,
                        ix == at,
                        false,
                        skin,
                    )
                    .debug_selector(move || format!("rewrite-saved-{ix}"))
                    .on_click(cx.listener(move |this, _, window, cx| this.load(&saved, window, cx)))
                    .into_any_element()
                })
                .collect();
            float_above(menu_list("rewrite-load-menu", rows, skin, cx))
        });
        let dim = |d: gpui_kit::Stateful<gpui_kit::Div>, on: bool| d.when(!on, |d| d.opacity(0.5));
        h_flex()
            .gap_1()
            .items_center()
            .px_2()
            .pb_1()
            .child(dim(
                button(
                    skin,
                    "rewrite-preview-btn",
                    t::BTN_PREVIEW.get(),
                    !can_apply && can_preview,
                )
                .debug_selector(|| "rewrite-preview-btn".into())
                .on_click(cx.listener(|this, _, _, cx| this.preview(cx))),
                can_preview,
            ))
            .child(dim(
                button(skin, "rewrite-apply-btn", t::BTN_APPLY.get(), can_apply)
                    .debug_selector(|| "rewrite-apply-btn".into())
                    .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
                can_apply,
            ))
            .when(previewing, |d| {
                d.child(
                    button(skin, "rewrite-cancel-btn", t::BTN_CANCEL.get(), false)
                        .debug_selector(|| "rewrite-cancel-btn".into())
                        .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                )
            })
            .child(div().flex_1())
            .when(self.ai_rules_offered(), |d| {
                // The terminal UI's "✦ Create Rules with AI...", its sparkle in the AI colour.
                d.child(
                    button(skin, "rewrite-ai-rules", "", false)
                        .debug_selector(|| "rewrite-ai-rules".into())
                        .gap_1()
                        .child(
                            div()
                                .debug_selector(|| "rewrite-ai-rules-spark".into())
                                .text_color(skin.ai)
                                .child(crate::agent_view::SPARK),
                        )
                        .child(msg::rewrite_rules_ai::BTN_CREATE.get())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.open_ai_rules(window, cx)),
                        ),
                )
            })
            .child(
                v_flex().relative().children(save_list).child(dim(
                    button(
                        skin,
                        "rewrite-save",
                        format!("{} \u{25BE}", t::BTN_SAVE.get()),
                        false,
                    )
                    .debug_selector(|| "rewrite-save".into())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_save_menu(cx))),
                    !busy,
                )),
            )
            .child(
                v_flex().relative().children(load_list).child(dim(
                    button(
                        skin,
                        "rewrite-load",
                        format!("{} \u{25BE}", t::BTN_LOAD.get()),
                        false,
                    )
                    .debug_selector(|| "rewrite-load".into())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_load_menu(cx))),
                    !busy,
                )),
            )
            .into_any_element()
    }
}

impl RewriteView {
    /// Whether the plan moves a ref already on a remote (the terminal UI's `plan_has_pushed`).
    pub(super) fn plan_has_pushed(&self) -> bool {
        self.plan.as_ref().is_some_and(|p| {
            p.refs
                .iter()
                .any(|r| r.included && matches!(r.pushed, PushState::OnRemote { .. }))
        })
    }
}

/// The height of the Rules and Rule panes: the terminal UI's 12 rows when the workbench is tall
/// (`rewrite_view/render.rs`, `top_h`), 9 rows below 32 rows of content, 7 below 24.
fn top_height(window: &Window) -> gpui_kit::Pixels {
    let rows = (window.viewport_size().height / zpx(20.0)).floor();
    let cells = if rows >= 40.0 {
        12.0
    } else if rows >= 32.0 {
        9.0
    } else {
        7.0
    };
    zpx(cells * 22.0 + 16.0)
}

impl Render for RewriteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let overlay: Option<AnyElement> = if self.purge_open() {
            Some(self.purge_panel(&skin, cx))
        } else if self.howto_open() {
            Some(self.howto_panel(&skin, cx))
        } else {
            None
        };
        let overlay_open = overlay.is_some();
        self.script_claim_focus(window, cx);
        let script_panel = self.script_panel(cx);
        let detail_title = self
            .rule_rows()
            .get(self.cursor())
            .map(|row| {
                row.custom
                    .clone()
                    .unwrap_or_else(|| row.label.get().to_string())
            })
            .unwrap_or_else(|| t::DETAIL_TITLE.get().to_string());
        let top_h = top_height(window);
        // The pane that has the keyboard has the accent frame (the terminal UI's `Focus`): a field of the
        // rule, else the rules list unless the keys are on the preview's list.
        let detail_focused = self.detail_has_focus(window, cx);
        let preview_focused = !detail_focused && self.keys_in_preview();
        let rules_focused = !detail_focused && !preview_focused && !self.scope_focused();
        v_flex()
            .id("rewrite")
            .relative()
            .key_context(super::CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let ks = &ev.keystroke;
                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                let in_field = !this.focus.is_focused(window);
                if this.own_key(ks.key.as_str(), in_field, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Tab / Shift+Tab: the zones, unless a text field has the keys (it keeps the focus walk).
            .on_action(cx.listener(|this, _: &super::ZoneNext, window, cx| {
                let in_field = !this.focus.is_focused(window);
                if !this.own_key("tab", in_field, window, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &super::ZonePrev, window, cx| {
                let in_field = !this.focus.is_focused(window);
                if !this.own_key("shift-tab", in_field, window, cx) {
                    cx.propagate();
                }
            }))
            .children(overlay)
            .when(!overlay_open, |d| {
                d.child(self.title_row(&skin, cx))
                    .child(self.scope_row(&skin, cx))
                    .child(
                        h_flex()
                            .id("rewrite-top")
                            .flex_none()
                            .h(top_h)
                            .gap_1()
                            .px_2()
                            .pt_1()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui_kit::relative(0.38))
                                    .min_w(zpx(240.0))
                                    .max_w(zpx(420.0))
                                    .flex_none()
                                    .child(self.rules_pane(rules_focused, &skin, cx)),
                            )
                            .child(
                                pane("rewrite-detail-pane", detail_title, detail_focused, &skin)
                                    .h_full()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .id("rewrite-body")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .child(self.detail_pane(&skin, detail_focused, cx)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .px_2()
                            .pt_1()
                            .child(self.preview_pane(preview_focused, &skin, cx)),
                    )
            })
            // The purge screen and the how-to take the whole workbench, its bottom rows too (the terminal
            // UI paints both over the whole view).
            .when(!overlay_open, |d| {
                d.child(self.notice_row(&skin, cx))
                    .child(self.actions_row(&skin, cx))
            })
            .children(script_panel)
            .children(self.question_box(&skin, cx))
            .children(self.drill_panel(&skin, cx))
    }
}
