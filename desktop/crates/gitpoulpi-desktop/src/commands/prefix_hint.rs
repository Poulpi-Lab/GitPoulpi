//! The hint a prefix chord (`Ctrl+G`, `Ctrl+N`) puts in the status line while it waits for its second key:
//! the same `key=name` list, in the same order and wording, as the terminal UI's footer
//! (`chrome::prefix_hint`), so the person sees what the next key does.

use gitpoulpi_app::keymap::{Action as A, Ctx, Keymap};
use gitpoulpi_i18n::msg::footer_hint as h;
use gitpoulpi_i18n::M;

/// The Ctrl+G keys, with whether the row needs AI.
fn git_items() -> [(A, M, bool); 18] {
    [
        (A::GitStageFile, h::STAGE, false),
        (A::GitUnstageFile, h::UNSTAGE, false),
        (A::GitStageAll, h::STAGE_ALL, false),
        (A::GitDiscardAll, h::DISCARD_ALL, false),
        (A::GitCompose, h::COMMIT, false),
        (A::GitAiCommitMessage, h::AI_MESSAGE, true),
        (A::GitAiExplain, h::AI_EXPLAIN, true),
        (A::GitPull, h::PULL, false),
        (A::GitPush, h::PUSH, false),
        (A::GitPushTags, h::PUSH_ALL_TAGS, false),
        (A::GitOpenLinkedPr, h::OPEN_PR, false),
        (A::GitFetchAll, h::FETCH, false),
        (A::GitNewBranch, h::BRANCH, false),
        (A::GitNewTag, h::TAG, false),
        (A::GitStashPush, h::STASH, false),
        (A::GitStashMessage, h::STASH_WITH_MESSAGE, false),
        (A::GitStashPop, h::POP, false),
        (A::GitDeleteRef, h::DELETE, false),
    ]
}

/// Every bound action of the Ctrl+N mode as `key=name`, the most useful first.
pub fn nav_items(km: &Keymap) -> Vec<String> {
    let mut items = Vec::new();
    let mut push = |action: A, name: &str| {
        let key = km.shown_key(action);
        if !key.is_empty() {
            items.push(format!("{key}={name}"));
        }
    };
    push(A::NavCollapseLeft, h::COLLAPSE_REFS.get());
    push(A::NavCollapseRight, h::COLLAPSE_STATUS.get());
    push(A::NavChangeTheme, h::THEME.get());
    push(A::NavChangeLanguage, h::LANGUAGE.get());
    push(A::NavOpenSettings, h::SETTINGS.get());
    push(A::NavSelectTab, h::SELECT_TAB.get());
    push(A::NavOpenActivityLog, h::ACTIVITY.get());
    push(A::NavShowJobs, h::JOBS.get());
    push(A::NavShowUpdates, h::UPDATES.get());
    push(A::NavOpenAbout, h::ABOUT.get());
    push(A::NavChangeGraphColorTheme, h::GRAPH_COLORS.get());
    push(A::NavToggleGraphRowTints, h::ROW_TINTS.get());
    push(A::NavOpenGlobalLog, h::GLOBAL_LOG.get());
    push(A::NavGrowSection, h::RESIZE_SECTION.get());
    push(A::NavGrowMessage, h::RESIZE_MESSAGE.get());
    push(A::NavRefsWider, h::RESIZE_REFS.get());
    push(A::NavStatusWider, h::RESIZE_STATUS.get());
    items
}

/// The hint of `ctx` (`Ctx::GitPrefix` or the navigation prefix): the lead, every bound key with what it
/// does, and `Esc` to cancel. The AI keys are listed when `ai_on`.
pub fn prefix_hint(km: &Keymap, ctx: Ctx, ai_on: bool) -> String {
    if ctx == Ctx::NavPrefix {
        let mut items = nav_items(km);
        let help = km.shown_key(A::NavToggleHelp);
        if !help.is_empty() {
            items.push(format!("{help}={}", h::HELP.get()));
        }
        return format!(
            "{}{}  {}",
            h::lead(km.shown(A::GlobalNavPrefix)),
            items.join("  "),
            h::ESC_CANCEL.get()
        );
    }
    let parts: Vec<String> = git_items()
        .into_iter()
        .filter(|(_, _, ai)| !ai || ai_on)
        .filter_map(|(action, name, _)| {
            let key = km.shown_key(action);
            (!key.is_empty()).then(|| format!("{key}={}", name.get()))
        })
        .collect();
    format!(
        "{}{}  {}",
        h::lead(km.shown(A::GlobalGitPrefix)),
        parts.join(" "),
        h::ESC_CANCEL.get()
    )
}
