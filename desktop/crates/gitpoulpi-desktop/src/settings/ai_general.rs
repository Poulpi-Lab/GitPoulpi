//! The rows of the AI page's General tab that are not plain keys: the code review context rows (where the
//! agent runs during a review and which project files the model gets), the "Show all again" button of the
//! privacy block and the archive of the old presets. The terminal UI's `review_rows`, `privacy_rows` and
//! `ai_general_fields`, with the same texts, order and buttons.

use gitpoulpi_app::settings::{Action, Control, Row, Target};
use gitpoulpi_config::{
    set_list_in_file, AiConfig, AiPreset, AiReviewContext, RepoAiReview, RunInRepo,
};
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
pub const REPO_REVIEW_BROWSE: &str = "ai.repo_review_browse";
pub const REPO_REVIEW_RESET: &str = "ai.repo_review_reset";
/// The key prefix of a repository review row, then the field.
pub const REPO_REVIEW_KEY: &str = "@ai-review:";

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

/// The code review context rows of the repository's page: each an override of the global value (the
/// first choice says "Use global (...)"), the extra file with its Browse button and the "No extra file"
/// switch, and a Reset button while the repository keeps values of its own.
pub fn repo_review_items(global: &AiReviewContext, own: &RepoAiReview) -> Vec<Item> {
    let on_off = |on: bool| {
        if on {
            msg::ON.get()
        } else {
            msg::OFF.get()
        }
    };
    let tri = |value: Option<bool>, global: bool| Control::Choice {
        options: vec![
            t::use_global(on_off(global)),
            msg::ON.get().to_string(),
            msg::OFF.get().to_string(),
        ],
        index: match value {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        },
    };
    let item = |field: &str, row: Row| Item {
        row,
        key: Some(format!("{REPO_REVIEW_KEY}{field}")),
    };
    let mut run_options = vec![t::use_global(run_label(global.run_in_repository))];
    run_options.extend(RunInRepo::ALL.iter().map(|r| run_label(*r).to_string()));
    let no_extra = own.no_extra_file == Some(true);
    let shown = if no_extra || global.extra_file.trim().is_empty() {
        msg::EXTRA_NONE.get().to_string()
    } else {
        global.extra_file.clone()
    };
    let mut out = vec![
        item(
            "run",
            Row::plain(
                msg::RUN_LABEL.get(),
                Control::Choice {
                    options: run_options,
                    index: own.run_in_repository.map_or(0, |r| {
                        1 + RunInRepo::ALL.iter().position(|x| *x == r).unwrap_or(0)
                    }),
                },
                Target::None,
            )
            .with_help(msg::RUN_HELP.get()),
        ),
        item(
            "claude",
            Row::plain(
                msg::CLAUDE_LABEL.get(),
                tri(own.include_claude_md, global.include_claude_md),
                Target::None,
            )
            .with_help(msg::CLAUDE_HELP.get()),
        ),
        item(
            "agents",
            Row::plain(
                msg::AGENTS_LABEL.get(),
                tri(own.include_agents_md, global.include_agents_md),
                Target::None,
            )
            .with_help(msg::AGENTS_HELP.get()),
        ),
        item(
            "extra",
            Row::plain(
                msg::EXTRA_LABEL.get(),
                Control::Text(own.extra_file.clone().unwrap_or_default()),
                Target::None,
            )
            .with_placeholder(&shown)
            .with_help(msg::EXTRA_HELP.get()),
        ),
        item(
            "browse",
            Row::button(
                gitpoulpi_i18n::msg::dialog::BROWSE.get(),
                Action::Host(REPO_REVIEW_BROWSE),
            ),
        ),
        item(
            "no_extra",
            Row::plain(
                msg::NO_EXTRA_LABEL.get(),
                Control::Toggle(no_extra),
                Target::None,
            )
            .with_help(msg::NO_EXTRA_HELP.get()),
        ),
    ];
    if !own.is_empty() {
        out.push(item(
            "reset",
            Row::button(t::RESET_TO_GLOBAL.get(), Action::Host(REPO_REVIEW_RESET)),
        ));
    }
    out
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
    /// An edit of a row of the repository's code review block, written to `repo-state.toml`.
    pub(in crate::settings) fn edit_repo_review(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let field = item.key.as_deref()?.strip_prefix(REPO_REVIEW_KEY)?;
        let flag = |next: usize| match next {
            0 => None,
            1 => Some(true),
            _ => Some(false),
        };
        let change: Box<dyn FnOnce(&mut RepoAiReview)> = match (field, edit) {
            ("run", Edit::Index(next)) => {
                let run = next
                    .checked_sub(1)
                    .and_then(|i| RunInRepo::ALL.get(i).copied());
                Box::new(move |o| o.run_in_repository = run)
            }
            ("claude", Edit::Index(next)) => {
                let on = flag(*next);
                Box::new(move |o| o.include_claude_md = on)
            }
            ("agents", Edit::Index(next)) => {
                let on = flag(*next);
                Box::new(move |o| o.include_agents_md = on)
            }
            // The switch and a file of the repository exclude each other.
            ("no_extra", Edit::Toggle(on)) => {
                let on = *on;
                Box::new(move |o| {
                    o.no_extra_file = on.then_some(true);
                    if on {
                        o.extra_file = None;
                    }
                })
            }
            // Empty follows the global value.
            ("extra", Edit::Text(text)) => {
                let value = text.trim().to_string();
                Box::new(move |o| {
                    if !value.is_empty() {
                        o.no_extra_file = None;
                    }
                    o.extra_file = (!value.is_empty()).then_some(value);
                })
            }
            _ => return None,
        };
        Some(self.write_repo_review(change, cx))
    }

    fn write_repo_review(
        &mut self,
        change: impl FnOnce(&mut RepoAiReview),
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let result = self.save_prefs(|p| {
            change(&mut p.ai_review);
            true
        });
        self.after_repo_write(cx);
        result
    }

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
            REPO_REVIEW_RESET => {
                let result = self.write_repo_review(|o| *o = RepoAiReview::default(), cx);
                match result {
                    Ok(()) => self.say(
                        Notice::info(t::back_to_global(
                            gitpoulpi_i18n::msg::review_ai::TITLE_CODE_REVIEW.get(),
                        )),
                        cx,
                    ),
                    Err(why) => self.say(Notice::error(why), cx),
                }
            }
            REPO_REVIEW_BROWSE => {
                let root = self.repo_snapshot().map(|s| s.root.clone());
                let start = root
                    .as_ref()
                    .map(|r| r.display().to_string())
                    .unwrap_or_default();
                let pick =
                    move |this: &mut Self, path: std::path::PathBuf, cx: &mut Context<Self>| {
                        // A file inside the repository is kept relative to its root.
                        let value = root
                            .as_deref()
                            .and_then(|r| path.strip_prefix(r).ok())
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .into_owned();
                        let result = this.write_repo_review(
                            move |o| {
                                o.no_extra_file = None;
                                o.extra_file = (!value.is_empty()).then_some(value);
                            },
                            cx,
                        );
                        this.finished(result, cx);
                    };
                if let Some(chooser) = cx.try_global::<crate::form_dialog::Chooser>().cloned() {
                    if let Some(path) = (chooser.0)(false) {
                        pick(self, path, cx);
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
                    &start,
                    move |path, _window, cx| {
                        let _ = me.update(cx, |v, cx| pick(v, path, cx));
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
