//! The Log's columns chooser as the terminal UI draws it (`event_loop/draw/column_chooser.rs`): a small
//! checklist popup in the middle of the Log pane, its title "Columns (click to toggle, click away to close)"
//! on the top border with the close cross, one row per column with its box first (`[x] Ref`; Message listed
//! dimmed, it is always shown), a rule, the layout box, the fit rows and the reset. A click or Space / Enter
//! on a box flips it and the popup stays; the other rows run and close it; Esc, the cross or a click
//! anywhere else close it. No filter field: it is a checklist, not a palette.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FocusHandle, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::order::LogColumn;
use super::LogPanel;
use crate::commands::picker::PickRow;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The key context of the open chooser: it owns the keyboard as a menu does (`commands::keys::in_popup`).
pub const CONTEXT: &str = "GpMenuLogColumns";

gpui_kit::actions!(
    gp_log_columns,
    [ChooserUp, ChooserDown, ChooserRun, ChooserClose]
);

/// Binds the chooser's keys in its own context, inside the Log's: the deeper context wins, so the Log's
/// arrows, Space and Esc do not act while it is open.
pub fn init(cx: &mut gpui_kit::App) {
    use gpui_kit::KeyBinding;
    cx.bind_keys([
        KeyBinding::new("up", ChooserUp, Some(CONTEXT)),
        KeyBinding::new("k", ChooserUp, Some(CONTEXT)),
        KeyBinding::new("down", ChooserDown, Some(CONTEXT)),
        KeyBinding::new("j", ChooserDown, Some(CONTEXT)),
        KeyBinding::new("enter", ChooserRun, Some(CONTEXT)),
        KeyBinding::new("space", ChooserRun, Some(CONTEXT)),
        KeyBinding::new("escape", ChooserClose, Some(CONTEXT)),
    ]);
}

pub(super) struct Chooser {
    /// The column the fit row acts on (the one right-clicked, or picked).
    target: Option<LogColumn>,
    /// The keyboard cursor, an index into the rows.
    cursor: usize,
    focus: FocusHandle,
    /// Where the keyboard was before the chooser opened.
    back_to: Option<FocusHandle>,
}

impl LogPanel {
    /// Opens the chooser (or keeps it open, its cursor where it was, when a box of it was just flipped).
    pub(super) fn show_chooser(
        &mut self,
        target: Option<LogColumn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kept = self
            .chooser_kept
            .take()
            .filter(|(t, _)| *t == target)
            .map(|(_, c)| c);
        let focus = cx.focus_handle();
        let back_to = window.focused(cx).or_else(|| Some(self.focus.clone()));
        self.chooser = Some(Chooser {
            target,
            cursor: kept.unwrap_or(0),
            focus: focus.clone(),
            back_to,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Whether the columns chooser is open.
    pub fn column_chooser_open(&self) -> bool {
        self.chooser.is_some()
    }

    /// The labels of the chooser's rows as drawn (`[x] Ref`), rules left out.
    pub fn column_chooser_labels(&self) -> Vec<String> {
        let Some(ch) = &self.chooser else {
            return Vec::new();
        };
        self.chooser_rows(gpui_kit::WeakEntity::new_invalid(), ch.target)
            .iter()
            .map(row_text)
            .collect()
    }

    /// The rows of the open chooser that carry a rule above them.
    pub fn column_chooser_rules(&self) -> Vec<usize> {
        let Some(ch) = &self.chooser else {
            return Vec::new();
        };
        self.chooser_rows(gpui_kit::WeakEntity::new_invalid(), ch.target)
            .iter()
            .enumerate()
            .filter(|(_, r)| r.rule_above)
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn close_chooser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ch) = self.chooser.take() {
            let to = ch.back_to.unwrap_or_else(|| self.focus.clone());
            to.focus(window, cx);
            cx.notify();
        }
    }

    /// Runs row `ix`: a box flips (the chooser opens again where it was), anything else closes it.
    fn chooser_activate(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ch) = self.chooser.as_ref() else {
            return;
        };
        let target = ch.target;
        let rows = self.chooser_rows(cx.entity().downgrade(), target);
        let Some(row) = rows.get(ix) else {
            return;
        };
        if row.dim {
            return;
        }
        let run = row.run.clone();
        self.chooser_kept = Some((target, ix));
        self.close_chooser(window, cx);
        // After this update: the row's command updates this panel.
        window.defer(cx, move |window, cx| run(window, cx));
    }

    /// Moves the keyboard cursor by `by` over the rows that act (the dimmed Message row is stepped over).
    fn chooser_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(ch) = self.chooser.as_ref() else {
            return;
        };
        let rows = self.chooser_rows(cx.entity().downgrade(), ch.target);
        let live: Vec<usize> = (0..rows.len()).filter(|&i| !rows[i].dim).collect();
        if live.is_empty() {
            return;
        }
        let at = live.iter().position(|&i| i == ch.cursor).unwrap_or(0) as isize;
        let n = live.len() as isize;
        let to = live[(at + by).rem_euclid(n) as usize];
        if let Some(ch) = self.chooser.as_mut() {
            ch.cursor = to;
        }
        cx.notify();
    }

    /// The popup, centred over the Log pane (drawn deferred, over the rows).
    pub(super) fn chooser_overlay(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ch = self.chooser.as_ref()?;
        let rows = self.chooser_rows(cx.entity().downgrade(), ch.target);
        let (accent, muted, text, selection, hover, danger, panel) = (
            skin.accent,
            skin.muted,
            skin.text,
            skin.selection,
            skin.hover,
            skin.danger,
            skin.dropdown_bg,
        );
        let title = gitpoulpi_i18n::msg::log_draw::COLUMNS_TITLE.get();
        let mut list = v_flex().py(zpx(2.0));
        for (ix, row) in rows.iter().enumerate() {
            if row.rule_above {
                list = list.child(
                    div()
                        .mx(zpx(8.0))
                        .my(zpx(4.0))
                        .h(gpui_kit::px(1.0))
                        .bg(muted),
                );
            }
            let current = ix == ch.cursor && !row.dim;
            let line = h_flex()
                .id(("log-chooser-row", ix))
                .debug_selector(move || format!("log-chooser-row-{ix}"))
                .h(zpx(20.0))
                .px(zpx(8.0))
                .items_center()
                .whitespace_nowrap()
                .text_color(if row.dim { muted } else { text })
                .when(current, |d| d.bg(selection))
                .when(!row.dim, |d| {
                    d.cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.chooser_activate(ix, window, cx);
                        }))
                })
                .child(SharedString::from(row_text(row)));
            list = list.child(line);
        }
        let title_el = h_flex()
            .h(zpx(16.0))
            .px(zpx(4.0))
            .bg(panel)
            .text_color(accent)
            .child(title);
        let cross = div()
            .id("log-chooser-close")
            .debug_selector(|| "log-chooser-close".into())
            .absolute()
            .top(zpx(-9.0))
            .right(zpx(10.0))
            .h(zpx(16.0))
            .px(zpx(4.0))
            .bg(panel)
            .text_color(accent)
            .cursor_pointer()
            .hover(move |d| d.text_color(danger))
            .child("\u{2715}")
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.close_chooser(window, cx);
            }));
        let popup = div()
            .id("log-chooser")
            .debug_selector(|| "log-chooser".into())
            .key_context(CONTEXT)
            .track_focus(&ch.focus)
            .on_action(cx.listener(|this, _: &ChooserUp, _, cx| this.chooser_step(-1, cx)))
            .on_action(cx.listener(|this, _: &ChooserDown, _, cx| this.chooser_step(1, cx)))
            .on_action(cx.listener(|this, _: &ChooserRun, window, cx| {
                let ix = this.chooser.as_ref().map_or(0, |c| c.cursor);
                this.chooser_activate(ix, window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &ChooserClose, window, cx| this.close_chooser(window, cx)),
            )
            // The band the title line sits in belongs to the popup (the terminal UI's border row).
            .pt(zpx(8.0))
            .bg(panel)
            .rounded(zpx(4.0))
            .text_sm()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_chooser(window, cx)))
            .child(
                div()
                    .relative()
                    .min_w(zpx(410.0))
                    .pt(zpx(10.0))
                    .pb(zpx(4.0))
                    .px(gpui_kit::px(1.0))
                    .child(crate::util::titled_frame::border(
                        "log-chooser-frame",
                        title_el,
                        zpx(16.0),
                        zpx(10.0),
                        accent,
                        zpx(4.0),
                    ))
                    .child(list)
                    .child(cross),
            );
        Some(
            gpui_kit::deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(popup),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// A row as the terminal UI writes it: its box first (`[x] Ref`), or the bare label.
fn row_text(row: &PickRow) -> String {
    if row.shortcut.is_empty() {
        row.label.to_string()
    } else {
        format!("{} {}", row.shortcut, row.label)
    }
}
