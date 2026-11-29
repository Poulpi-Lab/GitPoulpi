use super::*;
use gitpoulpi_i18n::msg::ai_page as msg;

impl PreferencesState {
    pub(in crate::preferences) fn ai_general_fields(&self) -> Vec<Field> {
        let ai = &self.config.ai;
        let mut fields = vec![Field::global(
            msg::ENABLE_AI.get(),
            "ai.enabled",
            Control::Toggle(ai.enabled),
        )
        .with_help(msg::ENABLE_AI_HELP.get())];

        let profile_names: Vec<String> = ai.profiles.iter().map(profile_option).collect();
        let default_name = ai
            .profile(&ai.default_profile)
            .or_else(|| ai.profiles.first())
            .map(|p| p.display_name().to_string())
            .unwrap_or_else(|| msg::NO_PROFILE.get().to_string());

        // -- The default profile (the list on the left holds the profiles) --
        if !ai.profiles.is_empty() {
            let index = ai
                .profiles
                .iter()
                .position(|p| p.id == ai.default_profile)
                .unwrap_or(0);
            fields.push(
                Field::plain(
                    msg::DEFAULT_PROFILE.get(),
                    Control::Choice {
                        options: profile_names.clone(),
                        index,
                    },
                    Target::Ai(AiTarget::DefaultProfile),
                )
                .with_help(msg::DEFAULT_PROFILE_HELP.get()),
            );
        }
        // -- Global instructions -------------------------------------------
        let global = AiSection::Global;
        fields.push(Field::heading(global.title()));
        fields.push(
            Field::plain(
                msg::CUSTOM_INSTRUCTIONS.get(),
                Control::Area(ai.global_instructions.clone()),
                Target::Ai(AiTarget::Instructions(AiScope::Global, global)),
            )
            .with_help(msg::GLOBAL_HELP.get()),
        );

        // -- One block per action ------------------------------------------
        for action in AiAction::ALL {
            if !crate::preferences::ai_action_built(action) {
                continue;
            }
            let section = AiSection::Action(action);
            let settings = ai.actions.get(action);
            fields.push(Field::heading(section.title()));
            let mut options = vec![msg::default_option(&default_name)];
            options.extend(profile_names.iter().cloned());
            let index = ai
                .profiles
                .iter()
                .position(|p| !settings.profile.is_empty() && p.id == settings.profile)
                .map(|i| i + 1)
                .unwrap_or(0);
            fields.push(
                Field::plain(
                    msg::PROFILE.get(),
                    Control::Choice { options, index },
                    Target::Ai(AiTarget::ActionProfile(AiScope::Global, action)),
                )
                .with_help(AiSection::profile_help(action, false)),
            );
            fields.push(
                Field::plain(
                    msg::CUSTOM_INSTRUCTIONS.get(),
                    Control::Area(settings.instructions.clone()),
                    Target::Ai(AiTarget::Instructions(AiScope::Global, section)),
                )
                .with_help(msg::ACTION_INSTRUCTIONS_HELP.get()),
            );
            if action == AiAction::CodeReview {
                fields.extend(self.review_rows(AiScope::Global));
            }
            if action == AiAction::HostingReply {
                fields.extend(self.hosting_reply_rows());
            }
        }

        // -- Privacy ---------------------------------------------------------
        fields.extend(self.privacy_rows());

        // -- Limits ----------------------------------------------------------
        fields.extend(self.limits_rows());

        // -- The archive of the old presets --------------------------------
        if !ai.legacy_presets.is_empty() {
            fields.push(Field::heading(msg::LEGACY_HEADING.get()));
            fields.push(
                Field::button(
                    if self.ai.legacy_open {
                        msg::HIDE_LEGACY.get()
                    } else {
                        msg::SHOW_LEGACY.get()
                    },
                    PrefAction::Ai(AiButton::ToggleLegacy),
                )
                .with_help(&msg::legacy_help(ai.legacy_presets.len() as u64)),
            );
            if self.ai.legacy_open {
                for preset in &ai.legacy_presets {
                    let name = if preset.name.is_empty() {
                        preset.id.as_str()
                    } else {
                        preset.name.as_str()
                    };
                    fields.push(Field::plain(
                        &format!("{name} ({})", action_label(preset.action)),
                        Control::Info(first_line_preview(&preset.system_prompt)),
                        Target::None,
                    ));
                }
            }
            fields.push(Field::button(
                msg::DELETE_ARCHIVE.get(),
                PrefAction::Ai(AiButton::DeleteLegacy),
            ));
        }
        fields
    }

    /// The rows of the selected connection profile (the list tab's detail).
    pub(in crate::preferences) fn ai_item_fields(&self) -> Vec<Field> {
        use gitpoulpi_app::settings::ai::{profile_rows, ProfileCtx, TestView};
        let selected = self
            .ai
            .profile
            .min(self.config.ai.profiles.len().saturating_sub(1));
        let profile = self.config.ai.profiles.get(selected);
        let test = profile
            .and_then(|p| self.ai.tests.get(&p.id))
            .map(|t| match t {
                TestState::Running => TestView::Running,
                TestState::Ok => TestView::Ok,
                TestState::Failed(why) => TestView::Failed(why.clone()),
            });
        let enter = crate::dialog_kit::key_name(crate::keymap::chord::Key::Enter);
        let cx = ProfileCtx {
            ai: &self.config.ai,
            selected,
            key_present: profile.and_then(|p| self.ai.key_present.get(&p.token_ref).copied()),
            test: test.as_ref(),
            env_typing: if self.edit.is_some() {
                self.ai.env_edit
            } else {
                None
            },
            enter_key_name: &enter,
        };
        profile_rows(&cx).into_iter().map(Field::from).collect()
    }

    /// Repo-Specific Settings > AI: one block per action, each row an
    /// override of the global page (empty inherits).
    pub(in crate::preferences) fn repo_ai_fields(&self) -> Vec<Field> {
        use gitpoulpi_app::settings::ai::{repo_rows, RepoAiCtx, RepoAiPiece};
        let pieces = repo_rows(
            &RepoAiCtx {
                ai: &self.config.ai,
                prefs: &self.repo_state.preferences,
                repo_label: &self.repo_label,
            },
            crate::preferences::ai_action_built,
        );
        let mut fields = Vec::new();
        for piece in pieces {
            match piece {
                RepoAiPiece::Row(row) => fields.push(Field::from(*row)),
                RepoAiPiece::Slot(AiAction::CodeReview) => {
                    fields.extend(self.review_rows(AiScope::Repo));
                }
                RepoAiPiece::Slot(_) => {}
            }
        }
        fields
    }
}
