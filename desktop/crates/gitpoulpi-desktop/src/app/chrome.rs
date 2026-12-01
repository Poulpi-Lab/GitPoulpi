//! The window's chrome around the panes: title bar, tab row, toolbar row and status line.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::DropdownMenu as _,
    Icon, Sizable as _, TitleBar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, img, Anchor, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::actions::{RunCommand, SetLaneTheme, SetLang, SetTheme};
use super::workspace::Workspace;
use crate::commands;
use crate::commands::status::{self, Notice};
use crate::prefs::PrefsStore;
use crate::theme::{self, CurrentTheme, Skin};

/// Themes offered in the settings menu, in this order (the palette lists every preset).
const THEME_MENU: &[&str] = &[
    "dark",
    "light",
    "dracula",
    "catppuccin-mocha",
    "catppuccin-latte",
    "solarized-dark",
    "solarized-light",
    "nord",
    "gruvbox-dark",
    "tokyo-night",
    "github-light",
    "one-light",
];

/// How many graph colour palettes the menus list.
const LANE_MENU_LEN: usize = 12;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The short hash of a development build (`build.rs`; empty for a release build and without the checkout).
const GIT_HASH: &str = match option_env!("GITPOULPI_GIT_HASH") {
    Some(hash) => hash,
    None => "",
};

/// The version chip's text: `v1.3.0`, and `v1.3.0 (abc1234)` for a development build (the terminal UI's).
pub fn version_label() -> String {
    if GIT_HASH.is_empty() {
        format!("v{VERSION}")
    } else {
        format!("v{VERSION} ({GIT_HASH})")
    }
}

/// The title bar: the logo, the app's name and version, the open tab's repository path with its "Open in"
/// menu, the global search button and the settings menu. `path` is empty on the Home tab.
/// The About key's flag under the logo while the navigation prefix waits, when the key is one plain
/// character (the terminal UI's rule).
fn about_flag(cx: &gpui_kit::App) -> Option<gpui_kit::Div> {
    if !crate::commands::keys::nav_pending(cx) {
        return None;
    }
    let key =
        gitpoulpi_app::keymap::current().shown_key(gitpoulpi_app::keymap::Action::NavOpenAbout);
    let mut chars = key.chars();
    let (c, None) = (chars.next()?, chars.next()) else {
        return None;
    };
    let skin = cx.global::<Skin>().clone();
    Some(
        div()
            .absolute()
            .top(zpx(16.0))
            .left(gpui_kit::px(0.))
            .child(crate::commands::nav_badges::chip(c, &skin)),
    )
}

pub(super) fn title_bar(
    path: String,
    logo: &std::sync::Arc<gpui_kit::Image>,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let skin = cx.global::<Skin>();
    let (text, muted) = (skin.text, skin.muted);
    let cur_theme = cx
        .try_global::<CurrentTheme>()
        .map(|c| c.0.clone())
        .unwrap_or_default();
    let cur_lang = gitpoulpi_i18n::current();
    let on_home = path.is_empty();
    TitleBar::new()
        .child(
            h_flex()
                .items_center()
                .gap(zpx(8.0))
                // The logo (and the name) open About, as the octopus does in the terminal UI.
                .child(
                    h_flex()
                        .id("title-about")
                        .debug_selector(|| "title-about".into())
                        .items_center()
                        .gap(zpx(8.0))
                        .cursor_pointer()
                        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation()
                        })
                        .on_click(|_, window, cx| crate::info::open_about(window, cx))
                        .tooltip(|window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(
                                msg::about::TOOLTIP.get().to_string(),
                            )
                            .build(window, cx)
                        })
                        .child(
                            div()
                                .relative()
                                .child(img(logo.clone()).w(zpx(18.0)).h(zpx(18.0)))
                                // The flag under the octopus while Ctrl+N waits: `Ctrl+N a` opens About
                                // (a fixed, rebindable key, so not one of the focus badges).
                                .children(about_flag(cx)),
                        )
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(text)
                                .child("GitPoulpi"),
                        ),
                )
                // The version opens the release notes.
                .child(
                    div()
                        .id("title-version")
                        .debug_selector(|| "title-version".into())
                        .cursor_pointer()
                        .text_color(muted)
                        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation()
                        })
                        .on_click(|_, window, cx| crate::updates::notes::open(window, cx))
                        .tooltip(|window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(
                                msg::updates::PALETTE_RELEASE_NOTES.get().to_string(),
                            )
                            .build(window, cx)
                        })
                        .child(version_label()),
                )
                // The terminal UI's header: `GitPoulpi v1.3.0 (abc1234) -- <path>`, then ` - Open in`.
                .child(div().text_color(muted).child("--"))
                .child(
                    div()
                        .debug_selector(|| "title-path".into())
                        .text_color(text)
                        .max_w(zpx(560.0))
                        .truncate()
                        .child(if on_home {
                            gitpoulpi_link::no_repository::NO_REPOSITORY.to_string()
                        } else {
                            path
                        }),
                )
                .when(!on_home, |d| d.child(div().text_color(muted).child("-")))
                .when(!on_home, |d| {
                    d.child(
                        // The terminal UI's "Open in" combobox: the entries of `ui.open_in` (the default marked,
                        // "Configure..." last) for the open tab's folder, the same list `Alt+O` opens.
                        div().debug_selector(|| "title-open-in".into()).child(
                            Button::new("open-in")
                                .ghost()
                                .small()
                                .label(format!("{} \u{25BE}", msg::open_in_bar::BUTTON.get()))
                                .tooltip(open_in_tip(cx))
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(RunCommand("palette.tab_open_in".into())),
                                        cx,
                                    )
                                }),
                        ),
                    )
                }),
        )
        .child(
            h_flex()
                .items_center()
                .justify_end()
                .gap(zpx(4.0))
                .px(zpx(6.0))
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(
                    div().debug_selector(|| "title-search".into()).child(
                        Button::new("global-search")
                            .ghost()
                            .small()
                            .icon(AssetIcon::Search)
                            .label(msg::tab_bar::SEARCH.get())
                            .tooltip(msg::tooltip::GLOBAL_SEARCH.get())
                            // The workspace search (`Ctrl+Alt+F`), as in the terminal UI; the command palette
                            // is `Ctrl+P`.
                            .on_click(|_, window, cx| {
                                window.dispatch_action(
                                    Box::new(RunCommand("global.workspace_search".into())),
                                    cx,
                                )
                            }),
                    ),
                )
                .child(
                    Button::new("gear")
                        .ghost()
                        .small()
                        .icon(AssetIcon::Settings)
                        .tooltip(msg::toolbar::SETTINGS_TIP.get())
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                            let presets = theme::all_presets();
                            let cur = cur_theme.clone();
                            menu.submenu(
                                msg::settings_ui::THEME.get(),
                                window,
                                cx,
                                move |m, _, _| {
                                    let mut m = m;
                                    for slug in THEME_MENU {
                                        if let Some(p) = presets.iter().find(|p| p.slug == *slug) {
                                            m = m.menu_with_check(
                                                p.name.clone(),
                                                p.slug == cur,
                                                Box::new(SetTheme(p.slug.clone().into())),
                                            );
                                        }
                                    }
                                    m
                                },
                            )
                            .submenu(msg::settings::LANGUAGE.get(), window, cx, move |m, _, _| {
                                let mut m = m;
                                for l in gitpoulpi_i18n::SHIPPED.iter().copied() {
                                    m = m.menu_with_check(
                                        l.native_name(),
                                        l == cur_lang,
                                        Box::new(SetLang(l.native_name().into())),
                                    );
                                }
                                m
                            })
                            .submenu(
                                msg::footer_hint::GRAPH_COLORS.get(),
                                window,
                                cx,
                                |m, _, _| {
                                    let mut m = m.menu(
                                        msg::settings_ui::THEME.get(),
                                        Box::new(SetLaneTheme("theme".into())),
                                    );
                                    for p in gitpoulpi_config::theme::lane_palettes()
                                        .into_iter()
                                        .take(LANE_MENU_LEN)
                                    {
                                        m = m.menu(
                                            p.label.clone(),
                                            Box::new(SetLaneTheme(p.slug.clone().into())),
                                        );
                                    }
                                    m
                                },
                            )
                            .separator()
                            .menu(
                                msg::log_draw::COLUMN_MENU_FIT_ALL.get(),
                                Box::new(RunCommand(
                                    "palette.log_column_fit_all_to_content".into(),
                                )),
                            )
                            .menu(
                                msg::log_draw::COLUMN_MENU_RESET.get(),
                                Box::new(RunCommand("palette.log_column_reset_width".into())),
                            )
                        }),
                ),
        )
}

/// The tooltip of the title bar's "Open in" button: "Open in <default entry>...", the plain label with no
/// entry (the terminal UI's `open_in_bar::tooltip`).
fn open_in_tip(cx: &gpui_kit::App) -> String {
    let ui = &PrefsStore::get(cx).common().ui;
    let entries = crate::commands::file_ops::tab_open_in_entries(ui);
    let default = crate::commands::file_ops::tab_default_index(ui, &entries);
    match entries.get(default) {
        Some(e) => msg::open_in_bar::tooltip(&e.label),
        None => msg::open_in_bar::BUTTON.get().to_string(),
    }
}

impl Workspace {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>();
        let (button, button_hover, on_button, muted, border) = (
            skin.tb_bg,
            skin.tb_bg_hover,
            skin.tb_fg,
            skin.tb_disabled_fg,
            skin.border,
        );
        let disabled_bg = skin.tb_disabled_bg;
        let icons = skin.toolbar;
        let can_undo = self
            .backend
            .can_undo_redo(gitpoulpi_core::domain::Direction::Undo);
        let can_redo = self
            .backend
            .can_undo_redo(gitpoulpi_core::domain::Direction::Redo);
        // (id, icon, colour index, label, drop-down chevron, disabled)
        #[allow(clippy::type_complexity)]
        let mut defs: Vec<(&'static str, AssetIcon, usize, String, bool, bool)> = vec![
            (
                "tb-undo",
                AssetIcon::Undo2,
                0,
                msg::toolbar::UNDO.get().to_string(),
                true,
                !can_undo,
            ),
            (
                "tb-redo",
                AssetIcon::Redo2,
                0,
                msg::toolbar::REDO.get().to_string(),
                false,
                !can_redo,
            ),
            (
                "tb-pull",
                AssetIcon::ArrowDownToLine,
                1,
                msg::toolbar::PULL.get().to_string(),
                true,
                false,
            ),
            (
                "tb-push",
                AssetIcon::ArrowUpFromLine,
                2,
                msg::toolbar::PUSH.get().to_string(),
                true,
                false,
            ),
            (
                "tb-branch",
                AssetIcon::GitBranch,
                3,
                msg::toolbar::BRANCH.get().to_string(),
                false,
                false,
            ),
            (
                "tb-tag",
                AssetIcon::Tag,
                4,
                msg::toolbar::TAG.get().to_string(),
                false,
                false,
            ),
            (
                "tb-stash",
                AssetIcon::Archive,
                5,
                msg::toolbar::STASH.get().to_string(),
                false,
                false,
            ),
            (
                "tb-pop",
                AssetIcon::ArchiveRestore,
                5,
                msg::toolbar::POP.get().to_string(),
                false,
                false,
            ),
            (
                "tb-lfs",
                AssetIcon::HardDrive,
                6,
                msg::toolbar::LFS.get().to_string(),
                true,
                false,
            ),
            (
                "tb-flow",
                AssetIcon::ArrowLeftRight,
                3,
                msg::flow::TOOLBAR.get().to_string(),
                true,
                false,
            ),
            (
                "tb-search",
                AssetIcon::Search,
                7,
                msg::toolbar::SEARCH.get().to_string(),
                false,
                false,
            ),
        ];
        // The terminal UI's bar: no Fetch button (it lives in Pull's menu), LFS only in a repository that
        // initialized or uses it, Flow only while a workflow is configured.
        let lfs_shown = self
            .lfs_view()
            .and_then(|v| v.status.as_ref())
            .is_some_and(gitpoulpi_link::lfs_ui::shows_toolbar_button);
        let flow_shown = self.flow_view().is_some_and(|v| v.configured());
        defs.retain(|d| match d.0 {
            "tb-lfs" => lfs_shown,
            "tb-flow" => flow_shown,
            _ => true,
        });
        let mut row = h_flex()
            .flex_none()
            .h(zpx(34.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .border_t_1()
            .border_color(border);
        for (id, icon, ci, label, chevron, disabled) in defs {
            let mut b = h_flex()
                .id(id)
                .debug_selector(move || id.to_string())
                .h(zpx(24.0))
                .px(zpx(8.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .bg(if disabled { disabled_bg } else { button })
                .text_sm()
                .text_color(if disabled { muted } else { on_button })
                .child(Icon::new(icon).size(zpx(14.0)).text_color(if disabled {
                    muted
                } else {
                    icons[ci]
                }))
                .child(label)
                .when(chevron && !is_split(id), |d| {
                    d.child(
                        Icon::new(AssetIcon::ChevronDown)
                            .size(zpx(11.0))
                            .text_color(muted),
                    )
                });
            if !disabled {
                b = b.hover(move |d| d.bg(button_hover));
                // A button is a command like any other: same dispatcher, same "not available yet".
                b = b.on_click(move |_, window, cx| {
                    commands::run_id(toolbar_command(id), window, cx);
                });
            }
            if is_split(id) {
                // The arrow beside Undo, Pull and Push is a menu of its own (a split button, as in the
                // terminal UI): for Undo the undo history and its siblings, whether or not there is
                // anything to undo right now; for Pull and Push the same choosers as their palette rows.
                let chip = if id == "tb-undo" {
                    undo_menu_button().into_any_element()
                } else {
                    let menu = if id == "tb-pull" {
                        super::workspace::transfer_menu::Menu::Pull
                    } else {
                        super::workspace::transfer_menu::Menu::Push
                    };
                    transfer_arrow(id, menu, cx.entity()).into_any_element()
                };
                row = row.child(h_flex().gap(zpx(1.0)).items_center().child(b).child(chip));
            } else {
                row = row.child(b);
            }
        }
        row
    }

    /// What the status line says: the one message (a command's answer, a pending chord, an action's
    /// result) first, else a running action or job. `true` marks a failure.
    fn activity_text(&self, cx: &Context<Self>) -> Option<(String, bool)> {
        if let Some(Notice { text, error }) = status::notice(cx) {
            return Some((text, error));
        }
        let running = self.backend.with_link(|l| {
            l.activity_handle()
                .in_flight_text(std::time::Duration::ZERO)
        });
        if let Some(text) = running {
            return Some((text, false));
        }
        None
    }

    /// The status line's jobs indicator: how many background jobs run, a click opens the panel and the
    /// cross asks to cancel the oldest one that can be.
    fn jobs_indicator(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let live = self.backend.host().live_jobs();
        if live.is_empty() {
            return None;
        }
        let (text, accent) = {
            let skin = cx.global::<Skin>();
            (skin.text, skin.accent)
        };
        let backend = self.backend.clone();
        Some(
            h_flex()
                .id("status-jobs")
                .gap(zpx(6.0))
                .items_center()
                .text_color(text)
                .cursor_pointer()
                .child(msg::jobs::jobs_count(live.len() as u64))
                .child(
                    div()
                        .id("status-jobs-cancel")
                        .text_color(accent)
                        .child("\u{00D7}")
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            crate::panels::activity::jobs::cancel_oldest(&backend, cx);
                        }),
                )
                .on_click(|_, window, cx| {
                    commands::run_id("nav_prefix.jobs", window, cx);
                })
                .into_any_element(),
        )
    }

    pub(super) fn status_line(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        // A pending Ctrl+G / Ctrl+N takes the line over, as in the terminal UI's footer: every key that
        // follows with its short name (the `<badge>` item included), wrapped over as many rows as it needs.
        if let Some(hint) = crate::commands::keys::pending_hint(cx) {
            let skin = cx.global::<Skin>();
            return div()
                .id("prefix-hint")
                .debug_selector(|| "prefix-hint".into())
                .flex_none()
                .min_h(zpx(24.0))
                .px(zpx(10.0))
                .py(zpx(4.0))
                .border_t_1()
                .border_color(skin.border)
                .text_xs()
                .text_color(skin.text)
                .child(hint)
                .into_any_element();
        }
        let skin = cx.global::<Skin>();
        let (muted, text, warning, success, border) = (
            skin.muted,
            skin.text,
            skin.warning,
            skin.success,
            skin.border,
        );
        let summary = self.summary.as_ref();
        let dirty = summary.map(|s| !s.status.is_empty()).unwrap_or(false);
        let commits = match summary {
            Some(s) => crate::panels::log::commit_count_text(s.loaded, s.total),
            None => String::new(),
        };
        let branch = match summary {
            Some(s) => s
                .branch
                .clone()
                .unwrap_or_else(|| msg::sidebar::DETACHED.get().to_string()),
            None => String::new(),
        };
        let text_color = text;
        let hint = |t: String| div().child(t);
        h_flex()
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(10.0))
            .gap(zpx(8.0))
            .items_center()
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .child(
                Icon::new(AssetIcon::GitBranch)
                    .size(zpx(12.0))
                    .text_color(text),
            )
            .child(div().text_color(text).child(branch))
            .child("\u{2022}")
            .child(div().child(commits))
            .child("\u{2022}")
            .child(
                div()
                    .text_color(if dirty { warning } else { success })
                    .child(if dirty {
                        msg::footer::DIRTY.get().trim().to_string()
                    } else {
                        msg::footer::CLEAN.get().trim().to_string()
                    }),
            )
            .child("\u{2022}")
            .child(div().child(msg::footer::session(self.backend.session())))
            .when_some(self.operation_status(cx), |d, text| {
                d.child("\u{2022}")
                    .child(div().text_color(warning).child(text))
            })
            .child("\u{2022}")
            .children(self.jobs_indicator(cx))
            .children(self.activity_text(cx).map(|(text, error)| {
                div()
                    .text_color(if error { warning } else { text_color })
                    .child(text)
            }))
            .child(hint(msg::footer::HINT_HELP.get().to_string()))
            .child(hint(msg::footer::hint_git("Ctrl+G")))
            .child(hint(msg::footer::hint_nav("Ctrl+N")))
            .child(hint(msg::footer::hint_commands("Ctrl+P")))
            .child(hint(msg::footer::hint_menu("Shift+F10/.")))
            .child(hint(msg::footer::HINT_QUIT.get().to_string()))
            .child(div().flex_1())
            .child(
                div()
                    .id("status-activity")
                    .text_color(text)
                    .cursor_pointer()
                    .child(msg::activity_log::BUTTON.get())
                    .on_click(|_, window, cx| {
                        commands::run_id("nav_prefix.activity_log", window, cx);
                    }),
            )
            .into_any_element()
    }
}

/// The arrow beside the toolbar's Undo: the undo history, the Reflog of HEAD and the lost-commit
/// recovery, each a registry command.
fn undo_menu_button() -> impl IntoElement {
    Button::new("tb-undo-menu")
        .ghost()
        .xsmall()
        .icon(AssetIcon::ChevronDown)
        .tooltip(msg::undo_safety::TIP_CHIP.get())
        .dropdown_menu(|menu, _, _| {
            menu.menu(
                msg::undo_safety::OVERFLOW_UNDO_MENU.get(),
                Box::new(RunCommand("global.undo_history".into())),
            )
            .menu(
                msg::undo_safety::REFLOG_MENU_ROW.get(),
                Box::new(RunCommand("palette.reflog_head".into())),
            )
            .menu(
                msg::undo_safety::LOST_MENU_ROW.get(),
                Box::new(RunCommand("palette.lost_commits".into())),
            )
        })
}

/// Undo, Pull and Push are split buttons: the button and a `▾` of its own.
fn is_split(id: &str) -> bool {
    matches!(id, "tb-undo" | "tb-pull" | "tb-push")
}

/// The `▾` chip of the Pull and Push buttons: the terminal UI's dropdown, built when it opens (the group's
/// rows, one row per remote, Fetch All and the modes; `app/workspace/transfer_menu.rs`).
fn transfer_arrow(
    id: &'static str,
    menu: super::workspace::transfer_menu::Menu,
    ws: gpui_kit::Entity<Workspace>,
) -> impl IntoElement {
    use super::workspace::transfer_menu::Row;
    use gpui_kit::component::menu::PopupMenuItem;
    div().debug_selector(move || format!("{id}-arrow")).child(
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(AssetIcon::ChevronDown)
            .dropdown_menu(move |popup, _, cx| {
                let rows = match ws.read(cx).transfer_rows(menu, cx) {
                    Ok(rows) => rows,
                    Err(why) => {
                        return popup.item(PopupMenuItem::new(why).disabled(true));
                    }
                };
                rows.into_iter()
                    .enumerate()
                    .fold(popup, |popup, (ix, row)| match row {
                        Row::Separator => popup.separator(),
                        Row::Item(label, act) => {
                            let ws = ws.clone();
                            popup.item(
                                PopupMenuItem::element(move |_, _| {
                                    div()
                                        .debug_selector(move || format!("{id}-row-{ix}"))
                                        .child(label.clone())
                                })
                                .on_click(move |_, window, cx| {
                                    let act = act.clone();
                                    ws.update(cx, |w, cx| w.run_transfer(act, window, cx));
                                }),
                            )
                        }
                    })
            }),
    )
}

/// The command (an id of the shared registry) a toolbar button stands for.
fn toolbar_command(id: &str) -> &'static str {
    match id {
        "tb-undo" => "global.undo",
        "tb-redo" => "global.redo",
        "tb-pull" => "git_prefix.pull",
        "tb-push" => "git_prefix.push",
        "tb-branch" => "git_prefix.new_branch",
        "tb-tag" => "git_prefix.new_tag",
        "tb-stash" => "git_prefix.stash_push",
        "tb-pop" => "git_prefix.stash_pop",
        "tb-lfs" => "git_prefix.lfs_menu",
        "tb-flow" => "git_prefix.flow_menu",
        _ => "global.find_in_log",
    }
}
