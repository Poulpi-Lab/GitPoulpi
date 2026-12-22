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
    div, AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window,
};

use super::file_views::FileTarget;
use super::{Center, Workspace};
use crate::commands::view_ops::{InsightOp, OpenKind, ViewOp};
use crate::panels::commit_column::Mode;
use crate::panels::diff::DiffPane;
use crate::panels::editor::view::bar_button_hovering;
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
    /// Ignore whitespace, a row of the `...` menu only.
    ignore_whitespace: bool,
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
        crate::util::tip::guard(
            gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx),
            window,
            cx,
        )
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
            ignore_whitespace: d.ignores_whitespace(),
            wrap: d.wraps(),
            map: DiffPane::minimap_on(cx),
            encoding: d.encoding().map(|c| c.name()),
        }
    }

    /// The tab the bar is about: the open Diff, File View or Blame's, or in the File History the one the
    /// right side shows.
    fn bar_tab(&self, cx: &gpui_kit::App) -> Option<Tab> {
        if self.center == Center::FileHistory {
            return self
                .views
                .history
                .as_ref()
                .map(|h| match h.read(cx).mode() {
                    ViewMode::Diff => Tab::Diff,
                    ViewMode::File => Tab::File,
                    ViewMode::Blame => Tab::Blame,
                });
        }
        self.open_tab(cx)
    }

    /// A click on a button of the bar, or on its row in the `...` menu: the one place each button's action is
    /// (so a hidden button does exactly what its own click does).
    pub(in crate::app) fn bar_click(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match id {
            "file-view" => self.view_tab(Tab::File, window, cx),
            "diff-view" => self.view_tab(Tab::Diff, window, cx),
            "blame" => self.view_tab(Tab::Blame, window, cx),
            // The commands update the window themselves: they run once this click is done with it.
            "column" => window.defer(cx, |window, cx| {
                crate::commands::run(
                    crate::commands::Command::Action(Action::GlobalCommitColumn),
                    window,
                    cx,
                );
            }),
            "edit" => {
                if self.bar_tab(cx) == Some(Tab::Diff) {
                    window.defer(cx, |window, cx| {
                        crate::commands::run(
                            crate::commands::Command::Palette(
                                PaletteCommand::EditInWorkingDirectory,
                            ),
                            window,
                            cx,
                        );
                    });
                } else {
                    self.run_view_op(ViewOp::Insight(InsightOp::Edit), window, cx);
                }
            }
            "prev-hunk" => self.diff.update(cx, |d, cx| d.step_hunk(false, cx)),
            "next-hunk" => self.diff.update(cx, |d, cx| d.step_hunk(true, cx)),
            "mode-inline" => {
                if self.diff.read(cx).is_split() {
                    self.diff.update(cx, |d, cx| d.toggle_layout(cx));
                }
            }
            "mode-split" => {
                if !self.diff.read(cx).is_split() {
                    self.diff.update(cx, |d, cx| d.toggle_layout(cx));
                }
            }
            "hunks" => self.diff.update(cx, |d, cx| d.toggle_hunks_only(cx)),
            "ws" => self.diff.update(cx, |d, cx| d.toggle_whitespace(cx)),
            "ignore-ws" => self.diff.update(cx, |d, cx| d.toggle_ignore_whitespace(cx)),
            "wrap" => self.diff.update(cx, |d, cx| d.toggle_wrap(cx)),
            "map" => window.defer(cx, |window, cx| {
                crate::commands::run(
                    crate::commands::Command::Palette(PaletteCommand::ToggleMinimap),
                    window,
                    cx,
                );
            }),
            "merge-editor" => window.defer(cx, |window, cx| {
                crate::commands::run(
                    crate::commands::Command::Palette(PaletteCommand::OpenMergeEditor),
                    window,
                    cx,
                );
            }),
            "encoding" => window.defer(cx, |window, cx| {
                crate::commands::run(
                    crate::commands::Command::Palette(PaletteCommand::DiffChooseEncoding),
                    window,
                    cx,
                );
            }),
            // A row of the working-changes row's `...` menu.
            "wip-path" | "wip-tree" | "wip-fold" | "wip-view-all" => {
                let id = id.to_string();
                self.right.update(cx, |r, cx| r.wip_bar_click(&id, cx));
            }
            "wip-lfs-only" => window.defer(cx, |window, cx| {
                crate::commands::run(
                    crate::commands::Command::Action(Action::StatusLfsOnly),
                    window,
                    cx,
                );
            }),
            // The pull request chip folded into the toolbar's `...` menu.
            "tb-pr" => self.chip_click(window, cx),
            // A row of the toolbar's `...` menu.
            "tb-undo" | "tb-undo-arrow" | "tb-redo" | "tb-pull" | "tb-pull-arrow" | "tb-push"
            | "tb-push-arrow" | "tb-branch" | "tb-tag" | "tb-stash" | "tb-pop" | "tb-lfs"
            | "tb-flow" | "tb-search" => {
                let id: &'static str = match id {
                    "tb-undo" => "tb-undo",
                    "tb-undo-arrow" => "tb-undo-arrow",
                    "tb-redo" => "tb-redo",
                    "tb-pull" => "tb-pull",
                    "tb-pull-arrow" => "tb-pull-arrow",
                    "tb-push" => "tb-push",
                    "tb-push-arrow" => "tb-push-arrow",
                    "tb-branch" => "tb-branch",
                    "tb-tag" => "tb-tag",
                    "tb-stash" => "tb-stash",
                    "tb-pop" => "tb-pop",
                    "tb-lfs" => "tb-lfs",
                    "tb-flow" => "tb-flow",
                    _ => "tb-search",
                };
                self.toolbar_click(id, window, cx)
            }
            _ => {}
        }
    }

    /// The `...` button was clicked: the buttons that did not fit, as a menu (the terminal UI's overflow
    /// menu, titled "More"); a row runs what the hidden button's own click runs.
    pub(in crate::app) fn open_bar_overflow(
        &mut self,
        hidden: Vec<(&'static str, String)>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = hidden
            .into_iter()
            .map(|(id, label)| {
                crate::ref_menu::Item::act(label, crate::commands::refs_ops::RefOp::BarButton(id))
            })
            .collect::<Vec<_>>();
        let title = msg::button_bar::MORE.get().to_string();
        self.show_menu(
            move |cx| crate::ref_menu::RefMenu::new(items, at, cx).with_title(title),
            crate::ref_target::RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// The bar over the column and the view: the one `with_column` puts over them. What does not fit goes
    /// behind a `...` button, least important first (the terminal UI's `fit_bar` and priorities).
    pub(in crate::app) fn view_bar(
        &mut self,
        state: ColumnState,
        remembered: Mode,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let tab = self.bar_tab(cx);
        let in_history = self.center == Center::FileHistory;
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
            let rest = skin.button;
            let b = gpui_kit::InteractiveElement::debug_selector(
                bar_button_hovering(id, &label, enabled, &skin, skin.button_hover),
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
            // The terminal UI's buttons are filled chips: the button colour at rest, lighter under the
            // pointer, the accent when lit.
            b.when(!lit && enabled, |d| d.bg(rest).text_color(skin.on_button))
                .when(lit, |d| {
                    d.bg(skin.accent)
                        .text_color(skin.on_accent)
                        .font_weight(FontWeight::BOLD)
                })
        };
        let this = cx.entity().downgrade();
        let click = move |id: &'static str, _: &mut Context<Self>| {
            let this = this.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                let _ = this.update(cx, |this, cx| this.bar_click(id, window, cx));
            }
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

        // Every button the bar can have, in the terminal UI's order, with its priority (0 is the last to go
        // behind the `...`) and the row it is in the menu.
        // The File View's and Blame's bar has its own order of loss (the terminal UI's `file_bar_priority`).
        let file_bar = tab != Some(Tab::Diff);
        let rank = |diff: u8, file: u8| if file_bar { file } else { diff };
        let mut entries: Vec<Entry> = Vec::new();
        // `drawn` is the text the button shows and whether it is bold (lit): what its width is measured on.
        let mut push = |key: &'static str,
                        priority: u8,
                        menu: String,
                        drawn: (String, bool),
                        el: AnyElement| {
            entries.push(Entry {
                key,
                priority,
                menu,
                drawn,
                el,
                width: 0.0,
            })
        };
        if tab.is_some() {
            use msg::diff_view as d;
            push(
                "file-view",
                rank(10, 1),
                d::B_FILE_VIEW.get().into(),
                (d::B_FILE_VIEW.get().into(), lit == Some(Tab::File)),
                button(
                    "file-view",
                    d::B_FILE_VIEW.get().into(),
                    lit == Some(Tab::File),
                    true,
                )
                .on_click(click("file-view", cx))
                .into_any_element(),
            );
            push(
                "diff-view",
                rank(11, 4),
                d::B_DIFF_VIEW.get().into(),
                (d::B_DIFF_VIEW.get().into(), lit == Some(Tab::Diff)),
                button(
                    "diff-view",
                    d::B_DIFF_VIEW.get().into(),
                    lit == Some(Tab::Diff),
                    has_diff,
                )
                .on_click(click("diff-view", cx))
                .into_any_element(),
            );
            push(
                "blame",
                rank(8, 2),
                d::B_BLAME.get().into(),
                (d::B_BLAME.get().into(), lit == Some(Tab::Blame)),
                button(
                    "blame",
                    d::B_BLAME.get().into(),
                    lit == Some(Tab::Blame),
                    true,
                )
                .on_click(click("blame", cx))
                .into_any_element(),
            );
        }
        // One control of two segments with a rule between them, the way the terminal UI draws ` File │ All `
        // (`commit_column::selector`): no gap, the rule on the button colour.
        let column = h_flex()
            .items_center()
            .h(zpx(22.0))
            .rounded(zpx(3.0))
            .bg(skin.button)
            .child(seg(
                "column-file",
                msg::diff_view::B_COLUMN_FILE.get(),
                Mode::File,
                cx,
            ))
            .child(
                div()
                    .flex_none()
                    .w(gpui_kit::px(1.0))
                    .h(zpx(14.0))
                    .bg(skin.on_button),
            )
            .child(seg(
                "column-all",
                msg::diff_view::B_COLUMN_ALL.get(),
                Mode::All,
                cx,
            ))
            .into_any_element();
        push(
            "column",
            rank(0, 3),
            format!(
                "{} \u{2502} {}",
                msg::diff_view::B_COLUMN_FILE.get(),
                msg::diff_view::B_COLUMN_ALL.get()
            ),
            // Measured segment by segment below.
            (String::new(), false),
            column,
        );
        if editable {
            push(
                "edit",
                rank(8, 2),
                msg::diff_view::B_EDIT.get().into(),
                (msg::diff_view::B_EDIT.get().into(), false),
                button("edit", msg::diff_view::B_EDIT.get().into(), false, true)
                    .on_click(click("edit", cx))
                    .into_any_element(),
            );
        }
        if let Some(f) = facts {
            use msg::diff_view as d;
            let hunk =
                |id: &'static str, glyph: &str, word: &str, p: u8, cx: &mut Context<Self>| {
                    (
                        id,
                        p,
                        format!("{glyph} {word}"),
                        // The arrow alone is on the bar, its word only in the menu row.
                        (glyph.to_string(), false),
                        button(id, glyph.to_string(), false, true)
                            .on_click(click(id, cx))
                            .into_any_element(),
                    )
                };
            for (id, glyph, word, p) in [
                ("prev-hunk", "\u{2191}", msg::button_bar::PREV_HUNK.get(), 1),
                ("next-hunk", "\u{2193}", msg::button_bar::NEXT_HUNK.get(), 2),
            ] {
                let (id, p, menu, drawn, el) = hunk(id, glyph, word, p, cx);
                push(id, p, menu, drawn, el);
            }
            let anchor = self.encoding_anchor.clone();
            let toggle =
                |id: &'static str, label: &str, lit: bool, p: u8, cx: &mut Context<Self>| {
                    let (glyph, _, _) = bar_facts(id);
                    let b = button(id, label.to_string(), lit, true).on_click(click(id, cx));
                    // The encoding list hangs from its button: where it was painted is kept.
                    let b = if id == "encoding" {
                        b.relative().child(where_painted(anchor.clone()))
                    } else {
                        b
                    };
                    (
                        id,
                        p,
                        if glyph.is_empty() {
                            label.to_string()
                        } else {
                            format!("{glyph} {label}")
                        },
                        lit,
                        b.into_any_element(),
                    )
                };
            let encoding = format!(
                "{} \u{25BE}",
                f.encoding.unwrap_or_else(|| d::B_ENCODING_AUTO.get())
            );
            for (id, label, lit, p) in [
                ("mode-inline", d::B_INLINE.get().to_string(), !f.split, 3),
                ("mode-split", d::B_SPLIT.get().to_string(), f.split, 4),
                ("hunks", d::B_HUNKS.get().to_string(), f.hunks, 5),
                ("ws", d::B_WS.get().to_string(), f.whitespace, 7),
                ("wrap", d::B_WRAP.get().to_string(), f.wrap, 6),
                ("map", d::B_MAP.get().to_string(), f.map, 7),
                ("encoding", encoding, f.encoding.is_some(), 7),
            ] {
                let (id, p, menu, lit, el) = toggle(id, &label, lit, p, cx);
                // Behind the `...` the encoding row says what it chooses, not the choice (the terminal UI's
                // `bar_label`, `Encoding ▾`); the button on the bar names the encoding.
                let (menu, drawn) = if id == "encoding" {
                    (format!("{} \u{25BE}", d::B_ENCODING.get()), label.clone())
                } else {
                    (menu.clone(), menu)
                };
                push(id, p, menu, (drawn, lit), el);
            }
        }

        // Which fit: measured at the width the bar was last painted at, each button on the text it shows
        // in the weight it shows it in (bold only when lit).
        let measure =
            |text: &str, bold: bool| crate::util::bar_fit::label_width(window, text, bold);
        let pad = 2.0 * zpx(8.0).as_f32();
        let gap = zpx(4.0).as_f32();
        for e in &mut entries {
            e.width = if e.key == "column" {
                // Two segments and the 1 px rule between them, no gap.
                [
                    (msg::diff_view::B_COLUMN_FILE.get(), Mode::File),
                    (msg::diff_view::B_COLUMN_ALL.get(), Mode::All),
                ]
                .iter()
                .map(|(w, m)| measure(w, state == m.state()) + pad)
                .sum::<f32>()
                    + 1.0
            } else {
                measure(&e.drawn.0, e.drawn.1) + pad
            };
        }
        let more_w = measure("\u{22EF}", false) + pad;
        let mut avail = self.bar_width.get();
        // A conflicted file's diff offers the merge editor, right-aligned: its room is taken off the bar's
        // width, so the other buttons give way (behind the `...`) before it does (the terminal UI's rule).
        let merge_label = msg::merge::BUTTON_MERGE_EDITOR.get();
        let merge_w = measure(merge_label, true) + pad;
        let merge_button = (tab == Some(Tab::Diff)
            && !in_history
            && self.diff_path_conflicted(cx)
            && (avail <= 0.0 || avail > 2.0 * merge_w))
            .then(|| {
                let b = gpui_kit::InteractiveElement::debug_selector(
                    bar_button_hovering(
                        "merge-editor",
                        merge_label,
                        true,
                        &skin,
                        skin.accent.opacity(0.85),
                    ),
                    || "view-bar-merge-editor".to_string(),
                )
                .bg(skin.accent)
                .text_color(skin.on_accent)
                .font_weight(FontWeight::BOLD);
                b.on_click(click("merge-editor", cx))
            });
        if merge_button.is_some() && avail > 0.0 {
            avail -= merge_w + gap;
        }
        let widths: Vec<(f32, u8)> = entries.iter().map(|e| (e.width, e.priority)).collect();
        // A Diff's `...` is always there: its menu holds Ignore whitespace, which has no button (the
        // terminal UI's menu-only `IgnoreWhitespace`).
        let menu_only = facts.map(|f| {
            (
                "ignore-ws",
                format!(
                    "{} {}",
                    if f.ignore_whitespace { "[x]" } else { "[ ]" },
                    msg::diff_view::B_IGNORE_WS.get()
                ),
            )
        });
        let fit = if avail > 0.0 {
            let room = avail - 2.0 * zpx(6.0).as_f32();
            if menu_only.is_some() {
                crate::util::bar_fit::fit_bar_with_menu(&widths, room, gap, more_w)
            } else {
                fit_bar(&widths, room, gap, more_w)
            }
        } else {
            Fit::all(widths.len())
        };

        let mut shown: Vec<AnyElement> = Vec::new();
        let mut hidden: Vec<(&'static str, String)> = Vec::new();
        for (e, keep) in entries.into_iter().zip(&fit.kept) {
            if *keep {
                shown.push(e.el);
            } else {
                hidden.push((e.key, e.menu));
            }
        }
        hidden.extend(menu_only);
        let measured = self.bar_width.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |b, _, cx| {
                let w = b.size.width.as_f32();
                if (measured.get() - w).abs() > 0.5 {
                    measured.set(w);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let encoding_hidden = hidden.iter().any(|(k, _)| *k == "encoding");
        let more_anchor = self.encoding_anchor.clone();
        let more = (!hidden.is_empty()).then(|| {
            let hidden_for_click = hidden.clone();
            gpui_kit::InteractiveElement::debug_selector(
                bar_button_hovering("bar-more", "\u{22EF}", true, &skin, skin.button_hover),
                || "view-bar-more".to_string(),
            )
            .bg(skin.button)
            .text_color(skin.on_button)
            // With the encoding button behind it, the list hangs from the `...` (as the terminal UI's does).
            .when(encoding_hidden, |d| {
                d.relative().child(where_painted(more_anchor))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                let at = window.mouse_position();
                this.open_bar_overflow(hidden_for_click.clone(), at, window, cx)
            }))
        });
        h_flex()
            .debug_selector(|| "view-bar-row".to_string())
            .relative()
            .flex_none()
            .min_h(zpx(28.0))
            .px(zpx(6.0))
            .gap(zpx(4.0))
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            .child(probe)
            .children(shown)
            .children(more)
            .children(merge_button.map(|b| div().flex_1().flex().justify_end().child(b)))
            // The bar clips its content: its line is lit by the painter after it (`with_column`).
            .child(crate::util::focus_mark::border_in(
                crate::util::focus_mark::Side::Bottom,
                "view-bar",
            ))
            .into_any_element()
    }
}

/// An invisible probe that keeps where its parent was painted in `cell`.
fn where_painted(
    cell: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
) -> impl gpui_kit::IntoElement {
    use gpui_kit::Styled as _;
    gpui_kit::canvas(move |b, _, _| cell.set(b), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

/// One button the bar can have.
struct Entry {
    key: &'static str,
    priority: u8,
    /// The row it is in the `...` menu.
    menu: String,
    /// The text the button shows and whether it is bold: what its width is measured on.
    drawn: (String, bool),
    el: AnyElement,
    width: f32,
}

pub(in crate::app) use crate::util::bar_fit::{fit_bar, Fit};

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
