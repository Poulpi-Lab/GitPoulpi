//! The command palette: the shared catalogue with its shortcuts, fuzzy matching and availability
//! reasons, exactly as the terminal UI lists it, plus the three small pickers (theme, language, graph
//! colours) that the "Change ..." commands open.
//!
//! An entry the shared rules make unavailable is dimmed and carries its reason. A command the desktop has
//! no form of (the terminal-only ones, a feature this build leaves out) is not listed at all.

use std::rc::Rc;

use gitpoulpi_app::keymap;
use gitpoulpi_app::palette::{entry_shortcut, palette_matches, PaletteContext};
use gitpoulpi_app::theme_picker::{ThemeFilter, Tone as ThemeTone};
use gitpoulpi_core::fuzzy::{score, Anchor};
use gitpoulpi_i18n::msg;
use gpui_kit::{App, SharedString, Window};

use super::catalog::Command;
use super::context::{window_state, WindowState};
use super::ops::op_for;
use super::picker::{self, PickRow, Provider, Texts};
use super::{exec, status};
use crate::app::{set_lane_theme, set_language, set_theme};
use crate::theme;

/// The palette rows for `query` in the given window state, in the order the terminal UI lists them
/// (available before unavailable, best match first). Only the commands the desktop runs are listed.
pub fn rows(query: &str, ctx: PaletteContext) -> Vec<PickRow> {
    let km = keymap::current();
    let mut rows: Vec<PickRow> = palette_matches(query, ctx)
        .into_iter()
        .filter_map(|m| {
            let command = Command::Palette(m.entry.command);
            op_for(command)?;
            let reason: Option<SharedString> = m.unavailable.map(Into::into);
            let blocked = m.unavailable;
            let shortcut = entry_shortcut(&km, m.entry);
            let name = m.entry.name();
            Some(PickRow {
                label: m.entry.display_label().into_owned().into(),
                shortcut: shortcut.into(),
                dim: reason.is_some(),
                rule_above: false,
                reason,
                // As the terminal UI: a blocked row answers "<command>: <reason>"; a row that runs says
                // "ran: <command>" unless the command reported something itself (running clears the line first).
                run: Rc::new(move |window, cx| match blocked {
                    Some(why) => status::set(cx, msg::input::command_unavailable(name, why)),
                    None => {
                        exec::run(command, window, cx);
                        if status::current(cx).is_none() {
                            status::set(cx, msg::input::ran(name));
                        }
                    }
                }),
            })
        })
        .collect();
    rows.extend(zoom_rows(query));
    rows.extend(section_order_rows(query));
    rows.extend(desktop_setting_rows(query));
    rows
}

/// What a desktop-only `Settings:` row runs.
type SettingRun = Rc<dyn Fn(&mut Window, &mut App)>;

/// The `Settings: ...` rows of the desktop-only settings the shared catalogue does not list (the fonts
/// of the window's parts, the Log's look), made as the shared ones are (`settings::palette_rows`): a
/// switch flips at once, a choice lists one row per choice (picked at once) and one opening its list,
/// a number or a family opens Settings on its row, ready to type.
fn desktop_setting_rows(query: &str) -> Vec<PickRow> {
    use gitpoulpi_app::settings::Control;
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    let mut push = |label: String, english: String, run: SettingRun| {
        let hit = |text: &str| score(text, &q, Anchor::Whole).is_some();
        if q.is_empty() || hit(&label) || hit(&english) {
            out.push(PickRow {
                label: label.into(),
                shortcut: SharedString::default(),
                dim: false,
                rule_above: false,
                reason: None,
                run,
            });
        }
    };
    for row in crate::settings::model::desktop_only_rows_for_palette() {
        let gitpoulpi_app::settings::Target::Global(short) = row.target else {
            continue;
        };
        let key = format!("desktop.{short}");
        let words = format!("Settings: {}", short.replace(['.', '_'], " "));
        let open = |picker: bool| -> SettingRun {
            let key = key.clone();
            Rc::new(move |window, cx| open_settings_on(key.clone(), picker, window, cx))
        };
        match &row.control {
            Control::Toggle(_) => {
                let (key, label) = (key.clone(), row.label.clone());
                push(
                    msg::palette::settings_toggle(&row.label),
                    words.clone(),
                    Rc::new(move |_, cx| {
                        let on = crate::prefs::PrefsStore::get(cx)
                            .desktop()
                            .get(key.trim_start_matches("desktop."))
                            .ok()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        match crate::prefs::PrefsStore::set_setting(cx, &key, &(!on).to_string()) {
                            Ok(()) => status::set(cx, label.clone()),
                            Err(why) => status::set_error(cx, why),
                        }
                    }),
                );
            }
            Control::Choice { options, .. } => {
                push(
                    msg::palette::settings_open(&row.label),
                    words.clone(),
                    open(true),
                );
                for raw in options {
                    let shown = row.option_label(raw);
                    let (key, raw, label) = (key.clone(), raw.clone(), row.label.clone());
                    let done = format!("{label}: {shown}");
                    push(
                        msg::palette::settings_choice(&row.label, &shown),
                        format!("{words}: {raw}"),
                        Rc::new(move |_, cx| {
                            match crate::prefs::PrefsStore::set_setting(cx, &key, &raw) {
                                Ok(()) => status::set(cx, done.clone()),
                                Err(why) => status::set_error(cx, why),
                            }
                        }),
                    );
                }
            }
            _ => push(
                msg::palette::settings_open(&row.label),
                words.clone(),
                open(matches!(row.control, Control::Combo { .. })),
            ),
        }
    }
    out
}

/// Opens Settings on the row writing `key`: its list open (`picker`), else ready to edit.
fn open_settings_on(key: String, picker: bool, window: &mut Window, cx: &mut App) {
    let view = crate::settings::open(None, window, cx);
    window.defer(cx, move |window, cx| {
        view.update(cx, |v, cx| {
            if v.select_key(&key, window, cx) {
                if picker {
                    v.open_picker(&key, window, cx);
                } else {
                    v.activate(window, cx);
                }
            }
        });
    });
}

/// The desktop's own View rows: Zoom In, Zoom Out and Reset Zoom (their keys are Ctrl+Plus, Ctrl+Minus
/// and Ctrl+0), listed for a query they match.
fn zoom_rows(query: &str) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    crate::zoom::ZoomStep::ALL
        .into_iter()
        .filter_map(|step| {
            let label = format!("{}: {}", msg::desktop::MENU_VIEW.get(), step.label());
            if !q.is_empty() && score(&label, &q, Anchor::Whole).is_none() {
                return None;
            }
            Some(PickRow {
                label: label.into(),
                shortcut: step.shortcut().into(),
                dim: false,
                rule_above: false,
                reason: None,
                run: Rc::new(move |_, cx| crate::zoom::run(step, cx)),
            })
        })
        .collect()
}

/// The desktop's own Refs rows for the order of the left pane's sections (`panels::refs::order`): move the
/// section with the keyboard up or down (its keys in the pane are Alt+Up and Alt+Down), and back to the
/// built-in order. Listed for a query they match.
fn section_order_rows(query: &str) -> Vec<PickRow> {
    use super::refs_pane_ops::{run, RefsPaneOp};
    use msg::sidebar as sb;
    let q = query.trim().to_lowercase();
    [
        (
            sb::PALETTE_MOVE_SECTION_UP.get(),
            "Alt+Up",
            RefsPaneOp::MoveSection {
                section: None,
                delta: -1,
            },
        ),
        (
            sb::PALETTE_MOVE_SECTION_DOWN.get(),
            "Alt+Down",
            RefsPaneOp::MoveSection {
                section: None,
                delta: 1,
            },
        ),
        (
            sb::PALETTE_RESET_SECTION_ORDER.get(),
            "",
            RefsPaneOp::ResetSectionOrder,
        ),
    ]
    .into_iter()
    .filter(|(label, _, _)| q.is_empty() || score(label, &q, Anchor::Whole).is_some())
    .map(|(label, key, op)| PickRow {
        label: label.to_string().into(),
        shortcut: key.into(),
        dim: false,
        rule_above: false,
        reason: None,
        run: Rc::new(move |window, cx| run(op, window, cx)),
    })
    .collect()
}

fn palette_texts() -> Texts {
    Texts {
        title: Rc::new(|shown, total| msg::palette::title(shown as u64, total as u64)),
        // The terminal UI's field is empty: the hint is the band under the list only.
        placeholder: SharedString::default(),
        empty: msg::palette::NO_MATCH.get().into(),
    }
}

/// Opens the command palette.
pub fn open(window: &mut Window, cx: &mut App) {
    let mut state = window_state(window, cx);
    // Text dragged over in a read-only block (the commit message, a conversation): `Copy Selected Text`
    // copies it.
    state.commit_text_selection = crate::util::select_text::dragged(window, cx);
    open_with_state(state, window, cx);
}

/// Opens the command palette for a given window state.
pub fn open_with_state(
    state: WindowState,
    window: &mut Window,
    cx: &mut App,
) -> gpui_kit::Entity<picker::Picker> {
    let provider: Provider = Rc::new(move |query, _| rows(query, state.palette_context()));
    let picker = picker::open(window, cx, palette_texts(), provider);
    picker.update(cx, |p, cx| {
        p.mark_palette();
        // "Command Palette (33/937)": the whole catalogue, whatever this window leaves out, as the terminal
        // UI counts it.
        p.set_total(
            gitpoulpi_app::palette::PALETTE_COMMANDS.len()
                + gitpoulpi_app::settings::palette_rows::listed_count(),
            cx,
        );
    });
    picker
}

/// The key action the palette row labelled `label` is bound through (what Alt+K sets the shortcut of):
/// its own key action, or the slot a user binding of the command lives in.
pub fn bind_action_of(label: &str) -> Option<keymap::Action> {
    gitpoulpi_app::palette::PALETTE_COMMANDS
        .iter()
        .find(|e| e.display_label() == label)
        .and_then(gitpoulpi_app::palette::bind_action)
}

/// Rows filtered and ranked by `query` over their labels.
pub(crate) fn filtered(mut rows: Vec<PickRow>, query: &str) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return rows;
    }
    let mut scored: Vec<(i32, PickRow)> = rows
        .drain(..)
        .filter_map(|r| score(&r.label, &q, Anchor::Whole).map(|s| (s, r)))
        .collect();
    scored.sort_by_key(|(s, _)| -*s);
    scored.into_iter().map(|(_, r)| r).collect()
}

pub fn simple_texts(title: &str, placeholder: &str) -> Texts {
    let title = title.to_string();
    Texts {
        title: Rc::new(move |_, _| title.clone()),
        placeholder: placeholder.to_string().into(),
        empty: msg::palette::NO_MATCH.get().into(),
    }
}

pub(crate) fn pick(label: String, shortcut: String, run: impl Fn(&mut App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: shortcut.into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(move |_, cx| run(cx)),
    }
}

/// One theme of `App: Change Theme...`: System first, then every preset, as the terminal UI lists them.
struct ThemeChoice {
    name: String,
    slug: String,
    chips: Vec<gpui_kit::Hsla>,
    tone: Option<ThemeTone>,
}

/// Every theme the list offers, in the terminal UI's order (`theme_picker::choices`).
fn theme_choices() -> Vec<ThemeChoice> {
    let mut out = vec![ThemeChoice {
        name: msg::desktop::THEME_SYSTEM.get().to_string(),
        slug: gitpoulpi_config::THEME_SYSTEM.to_string(),
        chips: Vec::new(),
        tone: None,
    }];
    let grey = gpui_kit::hsla(0., 0., 0.5, 1.);
    out.extend(theme::all_presets().into_iter().map(|t| {
        ThemeChoice {
            chips: gitpoulpi_app::theme_picker::chips_of(&t)
                .into_iter()
                .map(|c| theme::hsla_of(c, grey))
                .collect(),
            tone: gitpoulpi_app::theme_picker::tone_of(&t),
            name: t.name,
            slug: t.slug,
        }
    }));
    out
}

/// The theme stored now (`system` included), the one the list ticks.
fn stored_theme(cx: &App) -> String {
    crate::prefs::PrefsStore::get(cx)
        .look_value("theme")
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| gitpoulpi_config::THEME_SYSTEM.to_string())
}

/// The rows of the theme list under `filter` matching `query`, best first (the palette's scorer, as the
/// terminal UI's `filtered`). A row's shortcut column is empty; its value is found by its name.
fn theme_rows_for(query: &str, filter: ThemeFilter) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(i32, usize, ThemeChoice)> = theme_choices()
        .into_iter()
        .enumerate()
        .filter(|(_, c)| filter.admits(c.tone, false))
        .filter_map(|(i, c)| gitpoulpi_app::palette::score(&c.name, &q).map(|s| (s, i, c)))
        .collect();
    scored.sort_by_key(|(s, i, _)| (-*s, *i));
    scored
        .into_iter()
        .map(|(_, _, c)| {
            let slug = c.slug.clone();
            pick(c.name, String::new(), move |cx| set_theme(&slug, cx))
        })
        .collect()
}

/// The slug of a theme row, by its name.
fn theme_slug_of(row: &PickRow) -> Option<String> {
    theme_choices()
        .into_iter()
        .find(|c| c.name == row.label.as_ref())
        .map(|c| c.slug)
}

/// Every shipped language, the current one marked.
pub fn language_rows() -> Vec<PickRow> {
    let current = gitpoulpi_i18n::current();
    gitpoulpi_i18n::SHIPPED
        .iter()
        .copied()
        .map(|l| {
            let mark = if l == current { "*" } else { "" };
            pick(
                l.native_name().to_string(),
                format!("{mark} {}", l.code()),
                move |cx| set_language(l, cx),
            )
        })
        .collect()
}

/// "Follow the theme", then every graph colour palette.
pub fn lane_rows() -> Vec<PickRow> {
    let mut rows = vec![pick(
        msg::settings_ui::THEME.get().to_string(),
        String::new(),
        |cx| set_lane_theme("theme", cx),
    )];
    for p in gitpoulpi_config::theme::lane_palettes() {
        let slug = p.slug.clone();
        rows.push(pick(p.label.clone(), p.slug.clone(), move |cx| {
            set_lane_theme(&slug, cx)
        }));
    }
    rows
}

/// The value a theme, language or palette row carries: its shortcut column without the current mark.
fn row_value(row: &PickRow) -> String {
    row.shortcut
        .trim_start()
        .trim_start_matches('*')
        .trim()
        .to_string()
}

/// Opens a picker whose highlighted row is shown live (the terminal UI's theme, language and graph colour
/// pickers): Esc, the cross or a click away put back what was in force.
/// Enter with nothing matching closes it with `no_match` in the status line, as the terminal UI's `commit`.
fn open_previewing(
    title: &str,
    no_match: &str,
    provider: Provider,
    preview: picker::PreviewFn,
    restore: picker::RestoreFn,
    window: &mut Window,
    cx: &mut App,
) -> gpui_kit::Entity<picker::Picker> {
    let picker = picker::open(window, cx, simple_texts(title, title), provider);
    let no_match = no_match.to_string();
    picker.update(cx, |p, cx| {
        p.set_preview(preview, restore, cx);
        p.close_on_no_match(no_match);
    });
    picker
}

/// `App: Change Theme...`: the terminal UI's theme list (`theme_picker.rs`): "Change Theme (shown/total)",
/// the filter field, the All / Dark / Light / Colored buttons, System first, the theme in force ticked, the
/// four colour chips of each theme, the key line under the list. Moving the highlight previews the theme,
/// Enter keeps it, Esc puts the stored one back.
pub fn open_theme_picker(window: &mut Window, cx: &mut App) {
    let filters = gitpoulpi_app::theme_picker::visible_filters(false);
    let active = Rc::new(std::cell::Cell::new(0usize));
    let total = theme_choices().len();
    let provider: Provider = {
        let active = active.clone();
        let filters = filters.clone();
        Rc::new(move |query, _| {
            let filter = filters.get(active.get()).copied().unwrap_or_default();
            theme_rows_for(query, filter)
        })
    };
    let preview: picker::PreviewFn = Rc::new(|row, cx| {
        if let Some(slug) = theme_slug_of(row) {
            crate::app::preview_theme(&slug, cx);
        }
    });
    let restore: picker::RestoreFn = Rc::new(crate::app::restore_theme);
    let texts = Texts {
        title: Rc::new(move |shown, _| {
            msg::overlays::change_theme_title(shown as u64, total as u64)
        }),
        placeholder: SharedString::default(),
        empty: msg::overlays::NO_MATCHING_THEME.get().into(),
    };
    let picker = picker::open(window, cx, texts, provider);
    let current = stored_theme(cx);
    let chips: std::collections::HashMap<String, Vec<gpui_kit::Hsla>> = theme_choices()
        .into_iter()
        .map(|c| (c.name, c.chips))
        .collect();
    let ticked = theme_choices()
        .into_iter()
        .find(|c| c.slug == current)
        .map(|c| c.name);
    picker.update(cx, |p, cx| {
        p.set_preview(preview, restore, cx);
        // The window seen in the previewed theme, not dimmed.
        p.set_see_through(cx);
        p.close_on_no_match(msg::input::NO_MATCHING_THEME.get());
        p.set_hint(gitpoulpi_app::theme_picker::hint(filters.len()), cx);
        p.set_segments(
            picker::Segments {
                labels: filters.iter().map(|f| f.label().into()).collect(),
                active,
            },
            cx,
        );
        let ticked_name = ticked.clone();
        p.set_decor(
            Rc::new(move |row, _| picker::Decor {
                ticked: ticked_name.as_deref() == Some(row.label.as_ref()),
                chips: chips.get(row.label.as_ref()).cloned().unwrap_or_default(),
            }),
            cx,
        );
        // The highlight starts on the theme in force, as the terminal UI's list.
        if let Some(name) = ticked {
            p.select_label(&name, cx);
        }
    });
}

pub fn open_language_picker(window: &mut Window, cx: &mut App) {
    let title = msg::settings::LANGUAGE.get();
    let provider: Provider = Rc::new(|query, _| filtered(language_rows(), query));
    let preview: picker::PreviewFn = Rc::new(|row, cx| {
        if let Some(lang) = gitpoulpi_i18n::Lang::parse(&row_value(row)) {
            crate::app::preview_language(lang, cx);
        }
    });
    let restore: picker::RestoreFn = Rc::new(crate::app::restore_language);
    let none = msg::input::NO_MATCHING_LANGUAGE.get();
    open_previewing(title, none, provider, preview, restore, window, cx);
}

pub fn open_lane_picker(window: &mut Window, cx: &mut App) {
    let title = msg::footer_hint::GRAPH_COLORS.get();
    let provider: Provider = Rc::new(|query, _| filtered(lane_rows(), query));
    let preview: picker::PreviewFn = Rc::new(|row, cx| {
        let slug = row_value(row);
        crate::app::preview_lane_theme((!slug.is_empty()).then_some(slug.as_str()), cx);
    });
    let restore: picker::RestoreFn = Rc::new(crate::app::restore_lane_theme);
    let none = msg::overlays::NO_MATCHING_GRAPH_COLOR_THEME.get();
    let picker = open_previewing(title, none, provider, preview, restore, window, cx);
    // The graph drawn in the new colours, not dimmed.
    picker.update(cx, |p, cx| p.set_see_through(cx));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The palette's theme list leaves out the 16-colour `terminal` preset (not readable in a window).
    #[test]
    fn the_theme_rows_leave_out_the_terminal_preset() {
        let slugs: Vec<String> = theme_choices().into_iter().map(|c| c.slug).collect();
        assert_eq!(slugs[0], gitpoulpi_config::THEME_SYSTEM);
        assert!(slugs.iter().any(|s| s == "nord"), "{slugs:?}");
        assert!(!slugs.iter().any(|s| s == "terminal"), "{slugs:?}");
    }

    #[test]
    fn an_empty_query_lists_only_commands_the_desktop_runs() {
        let rows = rows("", WindowState::default().palette_context());
        assert!(rows.len() > 500, "the whole catalogue is listed");
        assert!(
            rows.iter().all(|r| r.reason.as_deref()
                != Some(gitpoulpi_i18n::msg::settings_sequences::PICKER_UNAVAILABLE_BUILD.get())),
            "no row carries a placeholder reason"
        );
    }

    #[test]
    fn a_query_finds_a_command_and_shows_its_shortcut() {
        let rows = rows("quit", WindowState::default().palette_context());
        let quit = rows
            .iter()
            .find(|r| r.label.contains("Quit"))
            .expect("Quit is listed");
        assert_eq!(quit.shortcut.as_ref(), "q");
        assert!(!quit.dim);
    }

    /// The catalogue commands this window has no form of, pinned: each is a terminal idiom (the desktop's
    /// panes scroll natively, its dialogs are moved and sized by the window manager, there is no shell to
    /// change directory in). A new unlisted command must be justified here or given a desktop form.
    #[test]
    fn the_commands_without_a_desktop_form_are_the_documented_terminal_idioms() {
        let mut ctx = WindowState::default().palette_context();
        ctx.in_repository_management = false;
        let mut names: Vec<String> = palette_matches("", ctx)
            .into_iter()
            .filter(|m| op_for(Command::Palette(m.entry.command)).is_none())
            .map(|m| format!("{:?}", m.entry.command))
            .collect();
        names.sort();
        assert_eq!(names, ["TabDir(QuitCd)"]);
    }

    #[test]
    fn a_terminal_only_command_is_not_listed() {
        // Leaving the shell in the tab's folder needs a terminal: the desktop has no such command.
        let rows = rows("quit & cd", WindowState::default().palette_context());
        assert!(rows.iter().all(|r| !r.label.contains("Quit & cd here")));
    }

    #[test]
    fn pickers_list_their_choices() {
        assert!(language_rows().len() >= 2);
        assert!(lane_rows().len() >= 2);
        let rows = filtered(language_rows(), "fran");
        assert!(rows.iter().any(|r| r.label.contains("Fran")));
    }
}
