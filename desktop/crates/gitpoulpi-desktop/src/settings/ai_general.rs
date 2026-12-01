//! The rows of the AI page's General tab that are not plain keys: the code review context rows (where the
//! agent runs during a review and which project files the model gets), the "Show all again" button of the
//! privacy block and the archive of the old presets. The terminal UI's `review_rows`, `privacy_rows` and
//! `ai_general_fields`, with the same texts, order and buttons.

use gitpoulpi_app::settings::{Action, Control, Row, Target};
use gitpoulpi_config::{set_list_in_file, AiConfig, AiPreset, AiReviewContext, RunInRepo};
use gitpoulpi_i18n::msg::{ai_page as t, ai_privacy as priv_t, review_options as msg};
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::Item;
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::prefs::PrefsStore;

/// The button names (`Action::Host`).
pub const SHOW_ALL: &str = "ai.show_all_previews";
pub const REVIEW_BROWSE: &str = "ai.review_browse";
pub const LEGACY_TOGGLE: &str = "ai.legacy_toggle";
pub const LEGACY_DELETE: &str = "ai.legacy_delete";

fn run_label(run: RunInRepo) -> &'static str {
    match run {
        RunInRepo::Profile => msg::RUN_PROFILE,
        RunInRepo::Yes => msg::RUN_YES,
        RunInRepo::No => msg::RUN_NO,
    }
    .get()
}

/// The code review context rows (global scope): where the agent runs, the two project files, the extra
/// file and its Browse button.
pub fn review_rows(review: &AiReviewContext) -> Vec<Row> {
    vec![
        Row::global(
            msg::RUN_LABEL.get(),
            "ai.review.run_in_repository",
            Control::Choice {
                options: RunInRepo::ALL
                    .iter()
                    .map(|r| run_label(*r).to_string())
                    .collect(),
                index: RunInRepo::ALL
                    .iter()
                    .position(|r| *r == review.run_in_repository)
                    .unwrap_or(0),
            },
        )
        .with_help(msg::RUN_HELP.get()),
        Row::global(
            msg::CLAUDE_LABEL.get(),
            "ai.review.include_claude_md",
            Control::Toggle(review.include_claude_md),
        )
        .with_help(msg::CLAUDE_HELP.get()),
        Row::global(
            msg::AGENTS_LABEL.get(),
            "ai.review.include_agents_md",
            Control::Toggle(review.include_agents_md),
        )
        .with_help(msg::AGENTS_HELP.get()),
        Row::global(
            msg::EXTRA_LABEL.get(),
            "ai.review.extra_file",
            Control::Text(review.extra_file.clone()),
        )
        .with_placeholder(msg::EXTRA_NONE.get())
        .with_help(msg::EXTRA_HELP.get()),
        Row::button(
            gitpoulpi_i18n::msg::dialog::BROWSE.get(),
            Action::Host(REVIEW_BROWSE),
        ),
    ]
}

/// The first line of a preset's prompt and how many lines follow it.
fn first_line_preview(text: &str) -> String {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").trim().to_string();
    let more = lines.count();
    let first = if first.chars().count() > 48 {
        format!("{}...", first.chars().take(48).collect::<String>())
    } else {
        first
    };
    if more > 0 {
        format!("{first}  {}", t::preview_more(more as u64))
    } else if first.is_empty() {
        t::PREVIEW_EMPTY.get().to_string()
    } else {
        first
    }
}

/// The archive of the old presets: its heading, the Show / Hide button with the count, the presets
/// read-only while it is open, and the Delete button.
pub fn legacy_rows(ai: &AiConfig, open: bool) -> Vec<Row> {
    if ai.legacy_presets.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![
        Row::heading(t::LEGACY_HEADING.get()),
        Row::button(
            if open {
                t::HIDE_LEGACY.get()
            } else {
                t::SHOW_LEGACY.get()
            },
            Action::Host(LEGACY_TOGGLE),
        )
        .with_help(&t::legacy_help(ai.legacy_presets.len() as u64)),
    ];
    if open {
        for preset in &ai.legacy_presets {
            let name = if preset.name.is_empty() {
                preset.id.as_str()
            } else {
                preset.name.as_str()
            };
            rows.push(Row::plain(
                &format!(
                    "{name} ({})",
                    gitpoulpi_app::settings::lists::ai_profiles::action_label(preset.action)
                ),
                Control::Info(first_line_preview(&preset.system_prompt)),
                Target::None,
            ));
        }
    }
    rows.push(Row::button(
        t::DELETE_ARCHIVE.get(),
        Action::Host(LEGACY_DELETE),
    ));
    rows
}

impl SettingsView {
    /// An edit of a code review context row: the run choice writes the word the config stores.
    pub(in crate::settings) fn edit_ai_review(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let key = item.key.as_deref()?;
        if key != "ai.review.run_in_repository" {
            return None;
        }
        let Edit::Index(i) = edit else { return None };
        let run = RunInRepo::ALL.get(*i)?;
        Some(PrefsStore::set_setting(cx, key, run.key()))
    }

    fn store_extra_file(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let result = PrefsStore::set_setting(cx, "ai.review.extra_file", &path.to_string_lossy());
        self.finished(result, cx);
        self.rebuild(cx);
    }

    /// A button of the AI page's General tab. `true` when it was one of them.
    pub fn press_ai_general(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            SHOW_ALL => {
                let off: Vec<&'static str> = gitpoulpi_config::AiAction::ALL
                    .iter()
                    .filter(|a| !PrefsStore::get(cx).common().ai.sent_preview.shows(**a))
                    .map(|a| super::ai_page::preview_key(*a))
                    .collect();
                let mut result = Ok(());
                for key in off {
                    result = result.and(PrefsStore::set_setting(cx, key, "true"));
                }
                match result {
                    Ok(()) => self.say(Notice::info(priv_t::SHOWN_ALL.get()), cx),
                    Err(why) => self.say(Notice::error(why), cx),
                }
                self.rebuild(cx);
            }
            REVIEW_BROWSE => {
                let current = PrefsStore::get(cx).common().ai.review.extra_file.clone();
                // A test answers the chooser itself; otherwise the picker opens over the page.
                if let Some(chooser) = cx.try_global::<crate::form_dialog::Chooser>().cloned() {
                    if let Some(path) = (chooser.0)(false) {
                        self.store_extra_file(&path, cx);
                    }
                    return true;
                }
                let me = cx.entity().downgrade();
                crate::folder_picker::open(
                    window,
                    cx,
                    crate::folder_picker::Spec::select_file(
                        msg::BROWSE_TITLE.get(),
                        msg::BROWSE_CONFIRM.get(),
                    ),
                    &current,
                    move |path, _window, cx| {
                        let _ = me.update(cx, |v, cx| v.store_extra_file(&path, cx));
                    },
                );
            }
            LEGACY_TOGGLE => {
                self.extras.ai.legacy_open = !self.extras.ai.legacy_open;
                self.rebuild(cx);
            }
            LEGACY_DELETE => {
                let result = PrefsStore::write_config_file(cx, |path| {
                    set_list_in_file(path, "ai.legacy_presets", &Vec::<AiPreset>::new())
                })
                .map_err(|why| t::write_failed("ai.legacy_presets", why));
                match result {
                    Ok(()) => self.say(Notice::info(t::PRESETS_DELETED.get()), cx),
                    Err(why) => self.say(Notice::error(why), cx),
                }
                self.rebuild(cx);
            }
            _ => return false,
        }
        true
    }
}
