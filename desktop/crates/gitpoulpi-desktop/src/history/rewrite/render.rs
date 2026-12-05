//! The workbench's screen: the header (recipe name, scope, Add / Load / Save, the close control), the rules
//! list, the detail pane of the rule under the cursor, the preview pane (Summary, Commits, Refs, Impact) and
//! the footer with Preview, Apply and Cancel. Nothing here decides anything: every control calls a method
//! of the model, the same one a `rewrite.*` key reaches.

use crate::check::Checkbox;
use crate::zoom::zpx;
use gitpoulpi_app::keymap::{self, Action as Bind};
use gitpoulpi_app::palette::vocab::rewrite_view::RuleTemplate;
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

use super::scope::{self, ScopeKind};
use super::{PlanState, RewriteEvent, RewriteView, Run, Tab};
use crate::theme::Skin;

pub(super) fn button(
    skin: &Skin,
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (accent, border, text, hover) = (skin.accent, skin.border, skin.text, skin.hover);
    div()
        .id(id)
        .px_3()
        .h(zpx(26.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .border_1()
        .border_color(if primary { accent } else { border })
        .text_sm()
        .text_color(text)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(label.into())
}

pub(super) fn short(oid: &gitpoulpi_core::domain::Oid) -> String {
    oid.to_hex()[..7].to_string()
}

impl RewriteView {
    fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let kinds = scope::kinds_offered(&self.scope_ctx, &self.recipe);
        let current = self.scope_kind();
        let since_on = scope::since(&self.recipe).is_some();
        let (accent, border, hover, sel) = (skin.accent, skin.border, skin.hover, skin.selection);
        h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .p_2()
            .border_b_1()
            .border_color(skin.border)
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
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
            .child(div().w(zpx(200.0)).child(Input::new(&self.name)))
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(t::SCOPE_LABEL.get()),
            )
            .children(kinds.into_iter().map(|k| {
                let on = current == Some(k);
                div()
                    .id(("rewrite-scope", k as usize))
                    .px_2()
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    .border_1()
                    .border_color(if on { accent } else { border })
                    .text_xs()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(on, move |d| d.bg(sel))
                    .child(k.label().get().to_string())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_scope_kind(k, cx)))
            }))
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
            .child(div().flex_1())
            .child(
                v_flex()
                    .child(
                        button(
                            skin,
                            "rewrite-add",
                            format!("{} \u{25BE}", t::ADD_RULE.get().trim()),
                            false,
                        )
                        .debug_selector(|| "rewrite-add".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.add_menu_open() {
                                this.close_menus(cx)
                            } else {
                                this.open_add_menu(cx)
                            }
                        })),
                    )
                    .children(self.add_menu.map(|at| self.add_menu_panel(at, skin, cx))),
            )
            .when(self.ai_rules_offered(), |d| {
                d.child(
                    button(
                        skin,
                        "rewrite-ai-rules",
                        msg::desktop::AI_RULES_BUTTON.get(),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_ai_rules(window, cx))),
                )
            })
            .child(
                button(skin, "rewrite-load", t::BTN_LOAD.get(), false)
                    .on_click(cx.listener(|this, _, _, cx| this.open_load(cx))),
            )
            .child(
                button(skin, "rewrite-save-shared", t::SAVE_SHARED.get(), false)
                    .on_click(cx.listener(|this, _, _, cx| this.save(RecipePlace::Shared, cx))),
            )
            .child(
                button(skin, "rewrite-save-mine", t::SAVE_MINE.get(), false)
                    .on_click(cx.listener(|this, _, _, cx| this.save(RecipePlace::Mine, cx))),
            )
            .child(
                button(skin, "rewrite-close", "\u{00D7}", false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(RewriteEvent::Close))),
            )
            .into_any_element()
    }

    /// The Add menu: every kind, grouped, the highlighted one by the arrows.
    /// The Add menu: the terminal UI's dropdown under "+ Add rule", a heading per group (Authors, Dates,
    /// Messages...) and its templates under it, the highlighted one in the selection colour; it floats over
    /// the panes instead of pushing them down, and scrolls past its height.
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
        for group in RuleGroup::ALL {
            list = list.child(
                div()
                    .px_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(accent)
                    .child(group.label().get().to_string()),
            );
            for template in RuleTemplate::of_group(group) {
                let ix = order.iter().position(|t| *t == template).unwrap_or(0);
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
        }
        gpui_kit::deferred(
            gpui_kit::anchored()
                .snap_to_window_with_margin(zpx(8.0))
                .child(div().occlude().child(list)),
        )
        .with_priority(2)
        .into_any_element()
    }

    fn load_menu_panel(
        &self,
        items: &[super::SavedRecipe],
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = skin.hover;
        v_flex()
            .id("rewrite-load-menu")
            .gap_1()
            .p_2()
            .border_b_1()
            .border_color(skin.border)
            .children(items.iter().cloned().enumerate().map(|(ix, saved)| {
                let place = match saved.place {
                    RecipePlace::Shared => t::PLACE_SHARED.get(),
                    RecipePlace::Mine => t::PLACE_MINE.get(),
                };
                let label = format!("{}  \u{b7}  {place}", saved.name);
                div()
                    .id(("rewrite-saved", ix))
                    .px_2()
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| this.load(&saved, window, cx)))
            }))
            .into_any_element()
    }

    fn rules_pane(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
        let rows = self.rule_rows();
        let tool = |id: &'static str, label: &'static str, on: bool| {
            button(skin, id, label, false).when(!on, |d| d.opacity(0.5))
        };
        v_flex()
            .id("rewrite-rules")
            .debug_selector(|| "rewrite-rules".into())
            .w_full()
            .gap_1()
            .p_2()
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t::RULES_TITLE.get()),
            )
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .child(tool("rewrite-up", "\u{2191}", self.cursor() > 0).on_click(
                        cx.listener(|this, _, window, cx| this.move_rule(-1, window, cx)),
                    ))
                    .child(
                        tool("rewrite-down", "\u{2193}", self.cursor() + 1 < rows.len()).on_click(
                            cx.listener(|this, _, window, cx| this.move_rule(1, window, cx)),
                        ),
                    )
                    .child(tool("rewrite-dup", "\u{29c9}", !rows.is_empty()).on_click(
                        cx.listener(|this, _, window, cx| this.duplicate_rule(window, cx)),
                    ))
                    .child(
                        tool("rewrite-del", "\u{1f5d1}", !rows.is_empty()).on_click(
                            cx.listener(|this, _, window, cx| this.delete_rule(window, cx)),
                        ),
                    )
                    .child(
                        button(skin, "rewrite-restore", t::RESTORE_RULE.get(), false)
                            .when(!self.can_restore(), |d| d.opacity(0.5))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.restore_rule(window, cx)),
                            ),
                    ),
            )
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
                h_flex()
                    .id(("rewrite-rule", ix))
                    .gap_2()
                    .items_center()
                    .px_2()
                    .py_1()
                    .rounded(zpx(3.0))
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
                    // The terminal UI's row: "<n> <name>" and the rule's detail after it, on one line.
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
                                    .child(format!("{} {title}", row.number)),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("rewrite-rule-detail-{ix}"))
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(muted)
                                    .child(row.detail.clone()),
                            ),
                    )
            }))
            .into_any_element()
    }

    fn preview_pane(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (accent, border, hover, sel, muted) = (
            skin.accent,
            skin.border,
            skin.hover,
            skin.selection,
            skin.muted,
        );
        let tabs = h_flex()
            .gap_1()
            .flex_wrap()
            .children(Tab::ALL.into_iter().map(|tab| {
                let on = tab == self.tab;
                div()
                    .id(("rewrite-tab", tab as usize))
                    .debug_selector(move || format!("rewrite-tab-{}", tab as usize))
                    .px_2()
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    .border_1()
                    .border_color(if on { accent } else { border })
                    .text_xs()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(on, move |d| d.bg(sel))
                    .child(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
            }));
        let body: AnyElement = if self.tab.is_analysis() {
            self.analysis_tab(skin, cx)
        } else {
            match &self.run {
                Run::Previewing { .. } => div()
                    .text_sm()
                    .text_color(muted)
                    .child(t::PREVIEW_RUNNING.get())
                    .into_any_element(),
                Run::Applying { .. } => div()
                    .text_sm()
                    .text_color(muted)
                    .child(t::APPLYING.get())
                    .into_any_element(),
                Run::Done(outcome) => v_flex()
                    .id("rewrite-done")
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .child(t::done_summary(outcome.commits_changed)),
                    )
                    .child(div().text_xs().text_color(muted).child(t::DONE_HINT.get()))
                    .children(outcome.moved.iter().map(|m| {
                        div().text_xs().child(format!(
                            "{}  {} \u{2192} {}",
                            m.name.strip_prefix("refs/heads/").unwrap_or(&m.name),
                            short(&m.old),
                            m.new.as_ref().map(short).unwrap_or_default()
                        ))
                    }))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                button(skin, "rewrite-undo", t::BTN_UNDO.get(), true).on_click(
                                    cx.listener(|_, _, window, cx| {
                                        crate::commands::run_id_later("global.undo", window, cx);
                                    }),
                                ),
                            )
                            .child(
                                button(
                                    skin,
                                    "rewrite-purge-open",
                                    msg::rewrite_purge::BUTTON_OPEN.get(),
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.open_purge(false, cx))),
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
        v_flex()
            .id("rewrite-preview")
            .w_full()
            .gap_2()
            .p_2()
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t::PREVIEW_TITLE.get()),
            )
            .child(tabs)
            .when(
                self.plan.is_some()
                    && !self.tab.is_analysis()
                    && self.plan_state != PlanState::Current
                    && matches!(self.run, Run::Idle),
                |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(skin.warning)
                            .child(match self.plan_state {
                                PlanState::Stale => t::B_STALE.get(),
                                _ => t::B_PREVIEW_AGAIN.get(),
                            }),
                    )
                },
            )
            .child(body)
            .into_any_element()
    }

    fn plan_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(plan) = &self.plan else {
            return div().into_any_element();
        };
        let muted = skin.muted;
        match self.tab {
            Tab::Summary => {
                let c = &plan.counts;
                let same = c.commits_walked.saturating_sub(c.commits_changed);
                v_flex()
                    .id("rewrite-summary")
                    .gap_1()
                    .text_sm()
                    .child(t::sum_commits(c.commits_changed, c.commits_walked, same))
                    .when(c.commits_dropped > 0, |d| {
                        d.child(t::sum_dropped(c.commits_dropped))
                    })
                    .child(t::sum_refs(
                        c.refs_moved as u64,
                        t::counts_tags(c.tags_moved as u64),
                    ))
                    .children(self.mailmap_offer_row(skin, cx))
                    .children(plan.per_rule.iter().map(|r| {
                        let label = self
                            .rule_rows()
                            .get(r.rule)
                            .map(|row| row.label.get().to_string())
                            .unwrap_or_default();
                        if r.commits == 0 {
                            t::sum_rule_nothing(r.rule + 1, label)
                        } else {
                            t::sum_rule_count(r.rule + 1, label, r.commits)
                        }
                    }))
                    .into_any_element()
            }
            Tab::Commits => {
                let rows = &self.rows;
                v_flex()
                    .id("rewrite-commits")
                    .gap_1()
                    .max_h(zpx(360.0))
                    .overflow_y_scroll()
                    .when(rows.loaded.is_empty(), |d| {
                        d.child(div().text_sm().text_color(muted).child(if rows.total == 0 {
                            t::ROWS_NONE.get()
                        } else {
                            t::ROWS_LOADING.get()
                        }))
                    })
                    .children(rows.loaded.iter().map(|row| {
                        v_flex()
                            .gap_0p5()
                            .child(div().text_sm().child(match &row.new {
                                Some(new) => format!("{} \u{2192} {}", short(&row.old), short(new)),
                                None => format!("{}  {}", short(&row.old), t::ROW_DROPPED.get()),
                            }))
                            .children(row.fields.iter().map(|f| {
                                div().text_xs().text_color(muted).child(format!(
                                    "{:?}: {} \u{2192} {}",
                                    f.field,
                                    f.old.lines().next().unwrap_or(""),
                                    f.new.lines().next().unwrap_or("")
                                ))
                            }))
                    }))
                    .when(rows.loaded.len() < rows.total, |d| {
                        d.child(
                            button(
                                skin,
                                "rewrite-more",
                                msg::undo_safety::BTN_LOAD_MORE.get(),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.more_rows(cx))),
                        )
                    })
                    .into_any_element()
            }
            Tab::Refs => {
                let protected = self.protected();
                v_flex()
                    .id("rewrite-refs")
                    .gap_1()
                    .when(plan.refs.is_empty(), |d| {
                        d.child(div().text_sm().text_color(muted).child(t::REFS_NONE.get()))
                    })
                    .children(plan.refs.iter().map(|r| {
                        let mut line = format!(
                            "{}  {} \u{2192} {}",
                            r.name.strip_prefix("refs/heads/").unwrap_or(&r.name),
                            short(&r.old),
                            r.new
                                .as_ref()
                                .map(short)
                                .unwrap_or_else(|| t::REF_DELETED.get().to_string())
                        );
                        if let PushState::OnRemote { remote, .. } = &r.pushed {
                            line.push_str(&format!("  {}", t::ref_on_remote(remote)));
                        }
                        div().text_sm().child(line)
                    }))
                    .when(!protected.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(t::REFS_PROTECTED.get()),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    button(skin, "rewrite-prot-all", t::PROTECTED_ALL.get(), false)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.protected_all(cx)),
                                        ),
                                )
                                .child(
                                    button(
                                        skin,
                                        "rewrite-prot-none",
                                        t::PROTECTED_NONE.get(),
                                        false,
                                    )
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.protected_none(cx)),
                                    ),
                                ),
                        )
                        .children(protected.into_iter().enumerate().map(|(ix, e)| {
                            let name = e.name.clone();
                            Checkbox::new(("rewrite-prot", ix))
                                .label(
                                    e.name
                                        .strip_prefix("refs/heads/")
                                        .unwrap_or(&e.name)
                                        .to_string(),
                                )
                                .checked(e.included)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_protected(&name, cx)
                                }))
                        }))
                    })
                    .into_any_element()
            }
            Tab::Secrets | Tab::Identities | Tab::Size => self.analysis_tab(skin, cx),
            Tab::Impact => v_flex()
                .id("rewrite-impact")
                .gap_1()
                .text_sm()
                .when(plan.warnings.is_empty(), |d| {
                    d.child(div().text_color(muted).child(t::IMPACT_NONE.get()))
                })
                .children(plan.warnings.iter().map(|w| match w {
                    RewriteWarning::SignaturesAffected { count } => t::w_signatures(*count),
                    RewriteWarning::PushedRefs { count } => t::w_pushed_refs(*count as u64),
                    RewriteWarning::SignedTagsDropped { count } => t::w_signed_tags(*count as u64),
                    RewriteWarning::ProtectedExcluded { refs } => t::w_protected(refs.join(", ")),
                    RewriteWarning::OtherBranchesKeepOldHistory { refs } => {
                        t::w_other_branches(refs.join(", "))
                    }
                    RewriteWarning::StashesKeepOldHistory { count } => t::w_stashes(*count as u64),
                }))
                .into_any_element(),
        }
    }

    fn footer(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let km = keymap::current();
        let blocker = self.apply_blocker();
        let line = match (&self.notice, &blocker) {
            (Some(n), _) => (n.text.clone(), n.error),
            (None, Some(why)) => (
                why.clone(),
                matches!(self.validation(), Validation::Invalid { .. }),
            ),
            (None, None) => (String::new(), false),
        };
        h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .p_2()
            .border_t_1()
            .border_color(skin.border)
            .children(self.howto_button(skin, cx))
            .child(
                div()
                    .id("rewrite-notice")
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(if line.1 { skin.danger } else { skin.muted })
                    .child(line.0),
            )
            .child(
                button(
                    skin,
                    "rewrite-preview-btn",
                    format!(
                        "{} ({})",
                        t::BTN_PREVIEW.get(),
                        km.shown(Bind::RewritePreview)
                    ),
                    false,
                )
                .when(self.busy(), |d| d.opacity(0.5))
                .on_click(cx.listener(|this, _, _, cx| this.preview(cx))),
            )
            .child(
                button(
                    skin,
                    "rewrite-cancel-btn",
                    format!(
                        "{} ({})",
                        t::BTN_CANCEL.get(),
                        km.shown(Bind::RewriteCancel)
                    ),
                    false,
                )
                .when(!matches!(self.run, Run::Previewing { .. }), |d| {
                    d.opacity(0.5)
                })
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
            )
            .child(
                button(
                    skin,
                    "rewrite-apply-btn",
                    format!("{} ({})", t::BTN_APPLY.get(), km.shown(Bind::RewriteApply)),
                    true,
                )
                .when(blocker.is_some(), |d| d.opacity(0.5))
                .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
            )
            .into_any_element()
    }
}

impl Render for RewriteView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let menus: Option<AnyElement> = match (self.add_menu, self.load_menu.clone()) {
            (None, Some(items)) => Some(self.load_menu_panel(&items, &skin, cx)),
            _ => None,
        };
        let overlay: Option<AnyElement> = if self.purge_open() {
            Some(self.purge_panel(&skin, cx))
        } else if self.howto_open() {
            Some(self.howto_panel(&skin, cx))
        } else {
            None
        };
        let overlay_open = overlay.is_some();
        v_flex()
            .id("rewrite")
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
            .children(overlay)
            .when(!overlay_open, |d| {
                d.child(self.header(&skin, cx)).children(menus).child(
                    div()
                        .id("rewrite-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(
                            h_flex()
                                .items_start()
                                .flex_wrap()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(zpx(240.0))
                                        .child(self.rules_pane(&skin, cx)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(zpx(280.0))
                                        .child(self.detail_pane(&skin, cx)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(zpx(300.0))
                                        .child(self.preview_pane(&skin, cx)),
                                ),
                        ),
                )
            })
            .child(self.footer(&skin, cx))
    }
}
