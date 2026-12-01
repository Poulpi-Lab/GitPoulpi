//! The one bar over the commit column and the open Diff, File View or Blame, as the terminal UI draws it:
//! `File View | Diff View | Blame | File | All | Edit | ↑ ↓ | Inline | Split | Hunks | WS | Wrap | Map | Auto ▾`,
//! the segment of the view that is open lit. The Diff's own controls (layout, hunks, whitespace, wrap, map,
//! encoding, the hunk arrows) are on it only while a Diff is open, and Edit while a file can be edited; a
//! File View or Blame has the view tabs, the column selector and Edit (File View only). The views below it
//! carry their path and a close cross, nothing else.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, IntoElement as _, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::file_views::FileTarget;
use super::{Center, Workspace};
use crate::commands::view_ops::{InsightOp, OpenKind, ViewOp};
use crate::panels::commit_column::Mode;
use crate::panels::diff::DiffPane;
use crate::panels::editor::view::bar_button;
use crate::panels::file_views::insight::Mode as InsightMode;
use crate::theme::Skin;
use crate::zoom::zpx;
use gitpoulpi_link::history_model::ViewMode;

/// Which view tab is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Tab {
    Diff,
    File,
    Blame,
}

/// What the bar needs of the Diff to draw its controls.
#[derive(Clone, Copy)]
struct DiffFacts {
    split: bool,
    hunks: bool,
    whitespace: bool,
    wrap: bool,
    map: bool,
    /// The encoding's name on its dropdown.
    encoding: Option<&'static str>,
}

/// The hover tooltip of a bar button: what it does and its effective key, as the terminal UI shows it.
fn tipped(b: Stateful<Div>, what: &str, action: Option<Action>) -> Stateful<Div> {
    let text = match action {
        Some(a) => format!(
            "{what}{}",
            gitpoulpi_app::keymap::paren(&gitpoulpi_app::keymap::current(), a)
        ),
        None => what.to_string(),
    };
    gpui_kit::StatefulInteractiveElement::tooltip(b, move |window, cx| {
        gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
    })
}

/// The TUI glyph prefix, tooltip and key action of a bar button, by its id.
fn bar_facts(id: &str) -> (&'static str, String, Option<Action>) {
    use gitpoulpi_i18n::msg::diff_view as d;
    match id {
        "file-view" => ("", d::T_FILE_VIEW.get().into(), None),
        "diff-view" => ("", d::T_DIFF_VIEW.get().into(), None),
        "blame" => ("", d::T_BLAME.get().into(), None),
        "column-file" => (
            "",
            d::T_COLUMN_FILE.get().into(),
            Some(Action::GlobalCommitColumn),
        ),
        "column-all" => (
            "",
            d::T_COLUMN_ALL.get().into(),
            Some(Action::GlobalCommitColumn),
        ),
        "edit" => ("", d::T_EDIT.get().into(), Some(Action::DiffEdit)),
        "prev-hunk" => (
            "",
            gitpoulpi_i18n::msg::button_bar::PREV_HUNK.get().into(),
            Some(Action::DiffPrevHunk),
        ),
        "next-hunk" => (
            "",
            gitpoulpi_i18n::msg::button_bar::NEXT_HUNK.get().into(),
            Some(Action::DiffNextHunk),
        ),
        "mode-inline" => (
            "\u{25A5}",
            d::T_LAYOUT.get().into(),
            Some(Action::DiffToggleLayout),
        ),
        "mode-split" => (
            "\u{25A6}",
            d::T_LAYOUT.get().into(),
            Some(Action::DiffToggleLayout),
        ),
        "hunks" => (
            "\u{25A4}",
            d::T_HUNKS_ONLY.get().into(),
            Some(Action::DiffToggleHunksOnly),
        ),
        "ws" => (
            "\u{00B6}",
            d::T_WHITESPACE.get().into(),
            Some(Action::DiffToggleWhitespace),
        ),
        "wrap" => (
            "\u{21B5}",
            d::T_WRAP.get().into(),
            Some(Action::DiffToggleWrap),
        ),
        "map" => (
            "\u{25A7}",
            d::T_MINIMAP.get().into(),
            Some(Action::DiffToggleMinimap),
        ),
        "encoding" => (
            "",
            d::T_ENCODING.get().into(),
            Some(Action::DiffChooseEncoding),
        ),
        _ => ("", String::new(), None),
    }
}

impl Workspace {
    /// The tab of the open Diff, File View or Blame.
    pub(in crate::app) fn open_tab(&self, cx: &gpui_kit::App) -> Option<Tab> {
        match self.center {
            Center::Diff => Some(Tab::Diff),
            Center::Insight => self
                .views
                .insight
                .as_ref()
                .map(|i| match i.read(cx).mode() {
                    InsightMode::File => Tab::File,
                    InsightMode::Blame => Tab::Blame,
                }),
            _ => None,
        }
    }

    /// The name of the lit view tab on the bar (`diff`, `file`, `blame`), when a Diff, File View or Blame
    /// is the centre (tests, agent state).
    pub fn lit_view_tab(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        self.open_tab(cx).map(|t| match t {
            Tab::Diff => "diff",
            Tab::File => "file",
            Tab::Blame => "blame",
        })
    }

    /// The view tab the bar draws lit: the open Diff, File View or Blame's, none in the File History (as in
    /// the terminal UI, whose bar lights the column selector there).
    pub fn lit_bar_tab(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        if self.center == Center::FileHistory {
            return None;
        }
        self.lit_view_tab(cx)
    }

    /// Whether a Diff stays under the File View or Blame, for the Diff View tab to go back to.
    pub(in crate::app) fn diff_under(&self) -> bool {
        self.center == Center::Insight && self.views.under == Some(Center::Diff)
    }

    /// A click on a view tab: the same file in the other view.
    pub(in crate::app) fn view_tab(
        &mut self,
        to: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.center == Center::FileHistory {
            // In the File History these choose what the right side shows of the selected commit, and stay
            // in the History.
            let mode = match to {
                Tab::Diff => ViewMode::Diff,
                Tab::File => ViewMode::File,
                Tab::Blame => ViewMode::Blame,
            };
            if let Some(h) = self.views.history.clone() {
                h.update(cx, |h, cx| h.set_mode(mode, cx));
            }
            return;
        }
        match (self.open_tab(cx), to) {
            (Some(now), to) if now == to => {}
            (Some(Tab::Diff), Tab::File) => {
                self.run_view_op(ViewOp::Open(OpenKind::FileView), window, cx)
            }
            (Some(Tab::Diff), Tab::Blame) => {
                self.run_view_op(ViewOp::Open(OpenKind::Blame), window, cx)
            }
            (Some(_), Tab::Diff) => {
                if self.diff_under() {
                    self.close_view(window, cx);
                }
            }
            (Some(_), to) => {
                let Some(target) = self.views.insight.as_ref().map(|i| {
                    let t = i.read(cx).target().clone();
                    FileTarget {
                        path: t.path,
                        at: t.at,
                        worktree: t.worktree,
                        staged: t.staged,
                    }
                }) else {
                    return;
                };
                let mode = if to == Tab::Blame {
                    InsightMode::Blame
                } else {
                    InsightMode::File
                };
                self.open_file_view(target, mode, window, cx);
            }
            (None, _) => {}
        }
    }

    fn diff_facts(&self, cx: &gpui_kit::App) -> DiffFacts {
        let d = self.diff.read(cx);
        DiffFacts {
            split: d.is_split(),
            hunks: d.hunks_only(),
            whitespace: d.shows_whitespace(),
            wrap: d.wraps(),
            map: DiffPane::minimap_on(cx),
            encoding: d.encoding().map(|c| c.name()),
        }
    }

    /// The bar over the column and the view: the one `with_column` puts over them.
    pub(in crate::app) fn view_bar(
        &mut self,
        state: ColumnState,
        remembered: Mode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let mut tab = self.open_tab(cx);
        // The File History's right side is a Diff, File View or Blame of the selected commit: the same tabs
        // choose which, and the Diff's controls are on the bar while it is the Diff.
        let in_history = self.center == Center::FileHistory;
        if in_history {
            tab = self
                .views
                .history
                .as_ref()
                .map(|h| match h.read(cx).mode() {
                    ViewMode::Diff => Tab::Diff,
                    ViewMode::File => Tab::File,
                    ViewMode::Blame => Tab::Blame,
                });
        }
        // The terminal UI lights no view tab in the File History (its bar lights the `File | All` selector
        // there): the tabs only choose what the right side shows.
        let lit = self.lit_bar_tab(cx).and_then(|name| match name {
            "diff" => Some(Tab::Diff),
            "file" => Some(Tab::File),
            "blame" => Some(Tab::Blame),
            _ => None,
        });
        let facts = (tab == Some(Tab::Diff)).then(|| self.diff_facts(cx));
        let has_diff = tab == Some(Tab::Diff) || self.diff_under() || in_history;
        // Edit: the working copy of the open diff's file, or of a File View (never of a Blame).
        let editable = matches!(tab, Some(Tab::Diff | Tab::File));
        let button = |id: &'static str, label: String, lit: bool, enabled: bool| -> Stateful<Div> {
            let (glyph, tip, action) = bar_facts(id);
            let label = if glyph.is_empty() {
                label
            } else {
                format!("{glyph} {label}")
            };
            let b = gpui_kit::InteractiveElement::debug_selector(
                bar_button(id, &label, enabled, &skin),
                // The column selector keeps its own ids (`column-file`, `column-all`).
                move || {
                    if id.starts_with("column-") {
                        id.to_string()
                    } else {
                        format!("view-bar-{id}")
                    }
                },
            );
            let b = if tip.is_empty() {
                b
            } else {
                tipped(b, &tip, action)
            };
            b.when(lit, |d| {
                d.bg(skin.accent)
                    .text_color(skin.on_dark)
                    .font_weight(FontWeight::SEMIBOLD)
            })
        };
        let seg = |id: &'static str, label: &str, mode: Mode, cx: &mut Context<Self>| {
            let lit = state == mode.state();
            let marked = state == ColumnState::Off && remembered == mode;
            button(id, label.to_string(), lit, true)
                .when(marked, |d| d.underline())
                .on_click(
                    cx.listener(move |this, _, window, cx| this.column_select(mode, window, cx)),
                )
        };
        let tabs = h_flex()
            .gap(zpx(2.0))
            .child(
                button(
                    "file-view",
                    msg::diff_view::B_FILE_VIEW.get().into(),
                    lit == Some(Tab::File),
                    true,
                )
                .on_click(cx.listener(|this, _, window, cx| this.view_tab(Tab::File, window, cx))),
            )
            .child(
                button(
                    "diff-view",
                    msg::diff_view::B_DIFF_VIEW.get().into(),
                    lit == Some(Tab::Diff),
                    has_diff,
                )
                .on_click(cx.listener(|this, _, window, cx| this.view_tab(Tab::Diff, window, cx))),
            )
            .child(
                button(
                    "blame",
                    msg::diff_view::B_BLAME.get().into(),
                    lit == Some(Tab::Blame),
                    true,
                )
                .on_click(cx.listener(|this, _, window, cx| this.view_tab(Tab::Blame, window, cx))),
            );
        let column = h_flex()
            .gap(zpx(2.0))
            .child(seg(
                "column-file",
                msg::diff_view::B_COLUMN_FILE.get(),
                Mode::File,
                cx,
            ))
            .child(seg(
                "column-all",
                msg::diff_view::B_COLUMN_ALL.get(),
                Mode::All,
                cx,
            ));
        let mut bar = h_flex()
            .flex_none()
            .min_h(zpx(28.0))
            .px(zpx(6.0))
            .gap(zpx(8.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .when(tab.is_some(), |d| d.child(tabs))
            .child(column);
        if editable {
            bar = bar.child(
                button("edit", msg::diff_view::B_EDIT.get().into(), false, true).on_click(
                    cx.listener(move |this, _, window, cx| {
                        if tab == Some(Tab::Diff) {
                            crate::commands::run(
                                crate::commands::Command::Palette(
                                    PaletteCommand::EditInWorkingDirectory,
                                ),
                                window,
                                cx,
                            );
                        } else {
                            this.run_view_op(ViewOp::Insight(InsightOp::Edit), window, cx);
                        }
                    }),
                ),
            );
        }
        if let Some(f) = facts {
            let arrows = h_flex()
                .gap(zpx(2.0))
                .child(
                    button("prev-hunk", "\u{2191}".into(), false, true).on_click(cx.listener(
                        |this, _, _, cx| this.diff.update(cx, |d, cx| d.step_hunk(false, cx)),
                    )),
                )
                .child(
                    button("next-hunk", "\u{2193}".into(), false, true).on_click(cx.listener(
                        |this, _, _, cx| this.diff.update(cx, |d, cx| d.step_hunk(true, cx)),
                    )),
                );
            let toggles = h_flex()
                .gap(zpx(2.0))
                .child(
                    button(
                        "mode-inline",
                        msg::diff_view::B_INLINE.get().into(),
                        !f.split,
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.diff.read(cx).is_split() {
                            this.diff.update(cx, |d, cx| d.toggle_layout(cx));
                        }
                    })),
                )
                .child(
                    button(
                        "mode-split",
                        msg::diff_view::B_SPLIT.get().into(),
                        f.split,
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.diff.read(cx).is_split() {
                            this.diff.update(cx, |d, cx| d.toggle_layout(cx));
                        }
                    })),
                )
                .child(
                    button("hunks", msg::diff_view::B_HUNKS.get().into(), f.hunks, true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.diff.update(cx, |d, cx| d.toggle_hunks_only(cx))
                        }),
                    ),
                )
                .child(
                    button("ws", msg::diff_view::B_WS.get().into(), f.whitespace, true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.diff.update(cx, |d, cx| d.toggle_whitespace(cx))
                        }),
                    ),
                )
                .child(
                    button("wrap", msg::diff_view::B_WRAP.get().into(), f.wrap, true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.diff.update(cx, |d, cx| d.toggle_wrap(cx))
                        }),
                    ),
                )
                .child(
                    button("map", msg::diff_view::B_MAP.get().into(), f.map, true).on_click(
                        |_, window, cx| {
                            crate::commands::run(
                                crate::commands::Command::Palette(PaletteCommand::ToggleMinimap),
                                window,
                                cx,
                            );
                        },
                    ),
                )
                .child(
                    button(
                        "encoding",
                        format!(
                            "{} \u{25BE}",
                            f.encoding
                                .unwrap_or_else(|| msg::diff_view::B_ENCODING_AUTO.get())
                        ),
                        f.encoding.is_some(),
                        true,
                    )
                    .on_click(|_, window, cx| {
                        crate::commands::run(
                            crate::commands::Command::Palette(PaletteCommand::DiffChooseEncoding),
                            window,
                            cx,
                        );
                    }),
                );
            bar = bar.child(arrows).child(toggles);
        }
        bar.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_diff_buttons_carry_the_terminal_uis_glyphs() {
        let glyphs: Vec<&str> = ["mode-inline", "mode-split", "hunks", "ws", "wrap", "map"]
            .iter()
            .map(|id| bar_facts(id).0)
            .collect();
        assert_eq!(
            glyphs,
            ["\u{25A5}", "\u{25A6}", "\u{25A4}", "\u{00B6}", "\u{21B5}", "\u{25A7}"]
        );
    }

    #[test]
    fn every_button_has_a_tooltip_and_the_keyed_ones_their_action() {
        for id in [
            "file-view",
            "diff-view",
            "blame",
            "column-file",
            "column-all",
            "edit",
            "prev-hunk",
            "next-hunk",
            "mode-inline",
            "mode-split",
            "hunks",
            "ws",
            "wrap",
            "map",
            "encoding",
        ] {
            assert!(!bar_facts(id).1.is_empty(), "{id} has a tooltip");
        }
        assert_eq!(bar_facts("wrap").2, Some(Action::DiffToggleWrap));
        assert_eq!(bar_facts("blame").2, None);
    }
}
