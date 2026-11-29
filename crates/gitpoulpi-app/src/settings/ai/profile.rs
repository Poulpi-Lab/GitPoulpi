//! The rows of the selected AI connection profile (the detail of the profile
//! list): name and provider, then either the local agent's rows (type,
//! command, run mode, arguments and their options, model, working folder,
//! timeout, environment) or an HTTP provider's (preset, model, base URL,
//! key), and the connection test.
//!
//! The agent catalog the suggestions come from is `gitpoulpi_config::ai_presets`
//! (the same table `gitpoulpi-ai` runs agents from).

use super::{AiRowButton, AiRowTarget};
use crate::settings::lists::ai_profiles::{join_args, provider_label};
use crate::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::ai_presets::{self as presets, ArgPurpose, EnvPurpose, Harness};
use gitpoulpi_config::{AgentRunMode, AgentWorkdir, AiConfig, AiProfile, AiProviderKind};
use gitpoulpi_i18n::msg::ai_page as msg;

/// What a secret environment value shows as.
pub const ENV_MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// The state of a connection test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestView {
    Running,
    Ok,
    Failed(String),
}

/// What [`profile_rows`] reads besides the configuration.
pub struct ProfileCtx<'a> {
    pub ai: &'a AiConfig,
    /// The selected profile's index.
    pub selected: usize,
    /// Whether the profile's API key is stored: `None` never probed,
    /// `Some(None)` being checked.
    pub key_present: Option<Option<bool>>,
    /// The last connection test of the selected profile.
    pub test: Option<&'a TestView>,
    /// The environment value being typed, as (variable index, row index),
    /// when a text edit is open.
    pub env_typing: Option<(usize, usize)>,
    /// The name of the key that opens the key editor, for the help text.
    pub enter_key_name: &'a str,
}

/// The translated sentence of an optional argument's purpose.
pub fn arg_purpose_text(purpose: ArgPurpose) -> &'static str {
    use ArgPurpose as P;
    match purpose {
        P::NoTools => msg::ARG_NO_TOOLS,
        P::NoSession => msg::ARG_NO_SESSION,
        P::PlainText => msg::ARG_PLAIN_TEXT,
        P::OneTurn => msg::ARG_ONE_TURN,
        P::LowEffort => msg::ARG_LOW_EFFORT,
        P::Quiet => msg::ARG_QUIET,
        P::ReadOnly => msg::ARG_READ_ONLY,
        P::NoPrompts => msg::ARG_NO_PROMPTS,
        P::NoGitRepo => msg::ARG_NO_GIT_REPO,
        P::NoStream => msg::ARG_NO_STREAM,
        P::InlineScreen => msg::ARG_INLINE_SCREEN,
        P::NoEdits => msg::ARG_NO_EDITS,
        P::NoProjectContext => msg::ARG_NO_PROJECT_CONTEXT,
        P::NoUpdate => msg::ARG_NO_UPDATE,
        P::NoTelemetry => msg::ARG_NO_TELEMETRY,
        P::Offline => msg::ARG_OFFLINE,
    }
    .get()
}

/// The translated sentence of an environment variable's purpose.
pub fn env_purpose_text(purpose: EnvPurpose) -> &'static str {
    use EnvPurpose as P;
    match purpose {
        P::ApiKey => msg::ENV_API_KEY,
        P::ConfigDir => msg::ENV_CONFIG_DIR,
        P::DefaultModel => msg::ENV_DEFAULT_MODEL,
        P::Effort => msg::ENV_EFFORT,
        P::ThinkingBudget => msg::ENV_THINKING_BUDGET,
        P::MaxOutput => msg::ENV_MAX_OUTPUT,
        P::NoTelemetry => msg::ENV_NO_TELEMETRY,
        P::NoTraffic => msg::ENV_NO_TRAFFIC,
        P::NoUpdate => msg::ENV_NO_UPDATE,
        P::BaseUrl => msg::ENV_BASE_URL,
        P::Host => msg::ENV_HOST,
        P::Proxy => msg::ENV_PROXY,
        P::NoColor => msg::ENV_NO_COLOR,
        P::Offline => msg::ENV_OFFLINE,
        P::Permissions => msg::ENV_PERMISSIONS,
        P::Timeout => msg::ENV_TIMEOUT,
    }
    .get()
}

fn target(target: AiRowTarget) -> Target {
    Target::Ai(target)
}

fn button(label: &str, button: AiRowButton) -> Row {
    Row::button(label, Action::Ai(button))
}

/// The rows of the selected connection profile (the list tab's detail).
pub fn profile_rows(cx: &ProfileCtx) -> Vec<Row> {
    let ai = cx.ai;
    let mut fields: Vec<Row> = Vec::new();
    if ai.profiles.is_empty() {
        fields.push(Row::plain(
            msg::NO_PROFILE_YET.get(),
            Control::Info(msg::NO_PROFILE_YET_INFO.get().into()),
            Target::None,
        ));
        return fields;
    }
    let index = cx.selected.min(ai.profiles.len() - 1);
    let profile = &ai.profiles[index];
    fields.push(Row::plain(
        msg::NAME.get(),
        Control::Text(profile.name.clone()),
        target(AiRowTarget::ProfileName),
    ));
    fields.push(Row::plain(
        msg::PROVIDER.get(),
        Control::Choice {
            options: AiProviderKind::ALL
                .iter()
                .map(|k| provider_label(*k).to_string())
                .collect(),
            index: AiProviderKind::ALL
                .iter()
                .position(|k| *k == profile.kind)
                .unwrap_or(0),
        },
        target(AiRowTarget::ProfileKind),
    ));
    if profile.kind == AiProviderKind::LocalAgent {
        local_agent_rows(cx, profile, &mut fields);
    } else {
        provider_rows(cx, profile, &mut fields);
    }
    fields.push(button(msg::TEST_CONNECTION.get(), AiRowButton::Test));
    let test = match cx.test {
        None => None,
        Some(TestView::Running) => Some(msg::TEST_RUNNING.get().to_string()),
        Some(TestView::Ok) => Some(msg::TEST_OK.get().to_string()),
        Some(TestView::Failed(why)) => Some(msg::test_failed(why)),
    };
    if let Some(test) = test {
        fields.push(Row::plain(
            msg::LAST_TEST.get(),
            Control::Info(test),
            Target::None,
        ));
    }
    fields
}

fn local_agent_rows(cx: &ProfileCtx, profile: &AiProfile, fields: &mut Vec<Row>) {
    let harness = presets::harness_of(profile);
    // The type of agent (what the suggestions follow) and the exact command
    // (free text) are two separate rows.
    let mut kinds: Vec<(String, String)> = presets::HARNESSES
        .iter()
        .map(|h| {
            (
                format!("{}  ({})", h.name, h.command),
                h.command.to_string(),
            )
        })
        .collect();
    kinds.push((
        msg::HARNESS_OTHER.get().to_string(),
        presets::OTHER_HARNESS.to_string(),
    ));
    fields.push(
        Row::plain(
            msg::AGENT_TYPE.get(),
            Control::Combo {
                options: kinds,
                value: harness.map_or_else(
                    || presets::OTHER_HARNESS.to_string(),
                    |h| h.command.to_string(),
                ),
                custom: false,
            },
            target(AiRowTarget::ProfileHarness),
        )
        .with_help(msg::AGENT_TYPE_HELP.get()),
    );
    fields.push(
        Row::plain(
            msg::COMMAND.get(),
            Control::Text(profile.command.clone()),
            target(AiRowTarget::ProfileCommand),
        )
        .with_help(msg::COMMAND_HELP.get()),
    );
    let mode = profile.run_mode;
    let terminal_capable = harness.is_some_and(|h| h.terminal().is_some());
    if terminal_capable {
        let terminal = mode == AgentRunMode::Terminal;
        fields.push(
            Row::plain(
                msg::RUN_MODE.get(),
                Control::Combo {
                    options: vec![
                        (msg::RUN_MODE_HEADLESS.get().to_string(), "headless".into()),
                        (msg::RUN_MODE_TERMINAL.get().to_string(), "terminal".into()),
                    ],
                    value: if terminal { "terminal" } else { "headless" }.into(),
                    custom: false,
                },
                target(AiRowTarget::ProfileRunMode),
            )
            .with_help(msg::RUN_MODE_HELP.get()),
        );
    }
    fields.push(
        Row::plain(
            msg::ARGUMENTS.get(),
            Control::Text(join_args(profile.active_args())),
            target(AiRowTarget::ProfileArgs),
        )
        .with_help(msg::ARGUMENTS_HELP.get()),
    );
    if let Some(h) = harness {
        let h_options = h.options_for(mode);
        if !h_options.is_empty() {
            let active: Vec<String> = h_options
                .iter()
                .filter(|o| Harness::option_active(o, profile.active_args()))
                .map(|o| o.label())
                .collect();
            let options = h_options
                .iter()
                .enumerate()
                .map(|(n, o)| {
                    let on = Harness::option_active(o, profile.active_args());
                    (
                        format!(
                            "[{}] {}  -  {}",
                            if on { "x" } else { " " },
                            o.label(),
                            arg_purpose_text(o.purpose)
                        ),
                        n.to_string(),
                    )
                })
                .collect();
            fields.push(
                Row::plain(
                    msg::ARGUMENT_OPTIONS.get(),
                    Control::Combo {
                        options,
                        value: if active.is_empty() {
                            msg::OPTIONS_NONE.get().to_string()
                        } else {
                            active.join(", ")
                        },
                        custom: false,
                    },
                    target(AiRowTarget::ProfileOptions),
                )
                .with_help(msg::ARGUMENT_OPTIONS_HELP.get()),
            );
        }
        if !h.model_flags.is_empty() {
            let mut models = vec![(msg::MODEL_DEFAULT_NO_FLAG.get().to_string(), String::new())];
            models.extend(h.models.iter().map(|m| (m.to_string(), m.to_string())));
            fields.push(
                Row::plain(
                    msg::MODEL.get(),
                    Control::Combo {
                        options: models,
                        value: h.model_in(profile.active_args()).unwrap_or_default(),
                        custom: true,
                    },
                    target(AiRowTarget::ProfileAgentModel),
                )
                .with_help(msg::AGENT_MODEL_HELP.get()),
            );
        }
    }
    // -- Where it runs, how long it may take ------------------------------
    let key = |w: AgentWorkdir| match w {
        AgentWorkdir::Default => "default",
        AgentWorkdir::Dedicated => "dedicated",
        AgentWorkdir::Repository => "repository",
    };
    let options = vec![
        (msg::WORKDIR_DEFAULT.get().to_string(), "default".into()),
        (msg::WORKDIR_DEDICATED.get().to_string(), "dedicated".into()),
        (
            msg::WORKDIR_REPOSITORY.get().to_string(),
            "repository".into(),
        ),
    ];
    fields.push(
        Row::plain(
            msg::WORKDIR.get(),
            Control::Combo {
                options,
                value: key(profile.workdir).into(),
                custom: false,
            },
            target(AiRowTarget::ProfileWorkdir),
        )
        .with_help(msg::WORKDIR_HELP.get()),
    );
    fields.push(
        Row::plain(
            msg::TIMEOUT.get(),
            Control::Text(if profile.timeout_secs == 0 {
                String::new()
            } else {
                profile.timeout_secs.to_string()
            }),
            target(AiRowTarget::ProfileTimeout),
        )
        .with_placeholder(&msg::timeout_default(profile.effective_timeout_secs()))
        .with_help(msg::TIMEOUT_HELP.get()),
    );
    if terminal_capable {
        fields.push(
            button(msg::OPEN_AGENT.get(), AiRowButton::OpenAgent)
                .with_help(msg::OPEN_AGENT_HELP.get()),
        );
    }
    // -- Environment variables of that process only -----------------------
    for (n, (name, value)) in profile.env.iter().enumerate() {
        let shown = if presets::env_value_is_secret(name, value) {
            ENV_MASK.to_string()
        } else {
            value.clone()
        };
        let help = harness
            .and_then(|h| h.env.iter().find(|e| e.name == name))
            .map(|e| env_purpose_text(e.purpose))
            .unwrap_or_else(|| msg::ENV_VALUE_HELP.get());
        let label = format!("{} {name}", msg::ENV_PREFIX.get());
        // A small table: `KEY  [value]  [x]`. The value button types a new
        // value; the row is a plain text field for as long as that edit
        // lasts.
        let typing = cx.env_typing == Some((n, fields.len()));
        if typing {
            fields.push(
                Row::plain(
                    &label,
                    Control::Text(shown),
                    target(AiRowTarget::ProfileEnv(n)),
                )
                .with_help(help),
            );
        } else {
            let shown = if shown.is_empty() {
                "\u{2026}".to_string()
            } else {
                shown
            };
            fields.push(
                Row::buttons(
                    &label,
                    vec![
                        Btn::new(&shown, Action::Ai(AiRowButton::EnvEdit(n))).filling(),
                        Btn::new("\u{2715}", Action::Ai(AiRowButton::EnvRemove(n))),
                    ],
                )
                .with_help(help),
            );
        }
    }
    // Suggested names not set yet, each with what it is for.
    let suggestions: Vec<(String, String)> = harness
        .map(|h| h.env)
        .unwrap_or(&[])
        .iter()
        .filter(|e| !profile.env.contains_key(e.name))
        .map(|e| {
            (
                format!("{}  -  {}", e.name, env_purpose_text(e.purpose)),
                e.name.to_string(),
            )
        })
        .collect();
    fields.push(
        Row::plain(
            msg::ENV_ADD.get(),
            Control::Combo {
                options: suggestions,
                value: String::new(),
                custom: true,
            },
            target(AiRowTarget::ProfileEnvAdd),
        )
        .with_help(msg::ENV_ADD_HELP.get()),
    );
}

fn provider_rows(cx: &ProfileCtx, profile: &AiProfile, fields: &mut Vec<Row>) {
    let preset = presets::provider_for(profile);
    fields.push(
        Row::plain(
            msg::PROVIDER_PRESET.get(),
            Control::Combo {
                options: presets::PROVIDERS
                    .iter()
                    .map(|p| (p.name.to_string(), p.name.to_string()))
                    .collect(),
                value: preset
                    .map(|p| p.name.to_string())
                    .unwrap_or_else(|| msg::PRESET_CUSTOM.get().to_string()),
                custom: false,
            },
            target(AiRowTarget::ProfilePreset),
        )
        .with_help(msg::PROVIDER_PRESET_HELP.get()),
    );
    let mut models: Vec<(String, String)> = match preset {
        Some(p) => p
            .models
            .iter()
            .map(|m| (m.to_string(), m.to_string()))
            .collect(),
        None => vec![(
            profile.kind.default_model().to_string(),
            profile.kind.default_model().to_string(),
        )],
    };
    models.retain(|(_, v)| !v.is_empty());
    fields.push(
        Row::plain(
            msg::MODEL.get(),
            Control::Combo {
                options: models,
                value: profile.model.clone(),
                custom: true,
            },
            target(AiRowTarget::ProfileModel),
        )
        .with_help(&msg::model_help(profile.kind.default_model())),
    );
    fields.push(
        Row::plain(
            msg::BASE_URL.get(),
            Control::Text(profile.base_url.clone()),
            target(AiRowTarget::ProfileBaseUrl),
        )
        .with_help(&msg::base_url_help(profile.kind.default_base_url())),
    );
    // No entry at all: never probed (AI is off, so Settings does not spend a
    // credential-helper call on every open).
    fields.push(
        Row::plain(
            msg::API_KEY.get(),
            Control::Text(match cx.key_present {
                Some(Some(true)) => msg::KEY_STORED.get().to_string(),
                Some(Some(false)) => msg::KEY_NOT_SET.get().to_string(),
                Some(None) => msg::KEY_CHECKING.get().to_string(),
                None => msg::KEY_NOT_CHECKED.get().to_string(),
            }),
            target(AiRowTarget::ProfileKey),
        )
        .with_help(&msg::api_key_help(cx.enter_key_name)),
    );
}
