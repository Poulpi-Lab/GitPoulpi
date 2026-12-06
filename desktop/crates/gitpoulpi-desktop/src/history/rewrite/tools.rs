//! The external tools a rule or the run needs and the machine lacks, worded as the terminal UI words
//! them (`crates/gitpoulpi-tui/src/rewrite_view/tools.rs`): the tool's name, what the check found and the
//! install hint for this system. Nothing is greyed before the daemon's check answered.

use gitpoulpi_core::domain::rewrite::{
    OsFamily, Recipe, RewriteTools, Rule, SigningFormat, Tool, ToolStatus,
};
use gitpoulpi_i18n::{msg::rewrite_tools as hint, M};
use gitpoulpi_link::rewrite_rules::rule_tools_unmet;

/// The install hint of `tool` on this system (the terminal UI's `tool_hint`).
pub fn tool_hint(tool: Tool) -> M {
    use OsFamily::{Linux, MacOs, Windows};
    match (tool, OsFamily::current()) {
        (Tool::Gpg, Windows) => hint::TOOL_HINT_GPG_WINDOWS,
        (Tool::Gpg, Linux) => hint::TOOL_HINT_GPG_LINUX,
        (Tool::Gpg, MacOs) => hint::TOOL_HINT_GPG_MACOS,
        (Tool::SshKeygen, Windows) => hint::TOOL_HINT_SSH_KEYGEN_WINDOWS,
        (Tool::SshKeygen, Linux) => hint::TOOL_HINT_SSH_KEYGEN_LINUX,
        (Tool::SshKeygen, MacOs) => hint::TOOL_HINT_SSH_KEYGEN_MACOS,
        (Tool::Gpgsm, Windows) => hint::TOOL_HINT_GPGSM_WINDOWS,
        (Tool::Gpgsm, Linux) => hint::TOOL_HINT_GPGSM_LINUX,
        (Tool::Gpgsm, MacOs) => hint::TOOL_HINT_GPGSM_MACOS,
        (Tool::GitLfs, Windows) => hint::TOOL_HINT_GIT_LFS_WINDOWS,
        (Tool::GitLfs, Linux) => hint::TOOL_HINT_GIT_LFS_LINUX,
        (Tool::GitLfs, MacOs) => hint::TOOL_HINT_GIT_LFS_MACOS,
        (Tool::Python, Windows) => hint::TOOL_HINT_PYTHON_WINDOWS,
        (Tool::Python, Linux) => hint::TOOL_HINT_PYTHON_LINUX,
        (Tool::Python, MacOs) => hint::TOOL_HINT_PYTHON_MACOS,
        (Tool::Lua, Windows) => hint::TOOL_HINT_LUA_WINDOWS,
        (Tool::Lua, Linux) => hint::TOOL_HINT_LUA_LINUX,
        (Tool::Lua, MacOs) => hint::TOOL_HINT_LUA_MACOS,
        (Tool::Bash, Windows) => hint::TOOL_HINT_BASH_WINDOWS,
        (Tool::Bash, Linux) => hint::TOOL_HINT_BASH_LINUX,
        (Tool::Bash, MacOs) => hint::TOOL_HINT_BASH_MACOS,
        (Tool::Pwsh, Windows) => hint::TOOL_HINT_PWSH_WINDOWS,
        (Tool::Pwsh, Linux) => hint::TOOL_HINT_PWSH_LINUX,
        (Tool::Pwsh, MacOs) => hint::TOOL_HINT_PWSH_MACOS,
        (Tool::Sh, Windows) => hint::TOOL_HINT_SH_WINDOWS,
        (Tool::Sh, Linux) => hint::TOOL_HINT_SH_LINUX,
        (Tool::Sh, MacOs) => hint::TOOL_HINT_SH_MACOS,
    }
}

/// A tool the machine lacks, with what the check found and how to install it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTool {
    pub tool: Tool,
    pub status: ToolStatus,
    pub hint: M,
}

impl MissingTool {
    /// "<tool> is needed and was not found. <hint>" (the terminal UI's line).
    pub fn line(&self) -> String {
        gitpoulpi_i18n::msg::rewrite_view::tool_missing(self.tool.name(), self.hint.get())
    }
}

/// The tools `rule` needs that the machine lacks; empty while the check has not answered.
pub fn missing_for_rule(tools: Option<&RewriteTools>, rule: &Rule) -> Vec<MissingTool> {
    let Some(tools) = tools else {
        return Vec::new();
    };
    describe(tools, rule_tools_unmet(rule, tools))
}

/// The tools the whole recipe (its rules and its signature choice) needs that the machine lacks.
pub fn missing_for_recipe(
    tools: Option<&RewriteTools>,
    recipe: &Recipe,
    format: SigningFormat,
) -> Vec<MissingTool> {
    let Some(tools) = tools else {
        return Vec::new();
    };
    let unmet = tools.unmet(&recipe.required_tools(format));
    describe(tools, unmet.iter().flat_map(|r| r.candidates()).collect())
}

fn describe(tools: &RewriteTools, wanted: Vec<Tool>) -> Vec<MissingTool> {
    let mut out: Vec<MissingTool> = Vec::new();
    for tool in wanted {
        if out.iter().any(|m| m.tool == tool) {
            continue;
        }
        let status = tools
            .get(tool)
            .map(|c| c.status.clone())
            .unwrap_or(ToolStatus::Missing);
        out.push(MissingTool {
            tool,
            status,
            hint: tool_hint(tool),
        });
    }
    out
}
