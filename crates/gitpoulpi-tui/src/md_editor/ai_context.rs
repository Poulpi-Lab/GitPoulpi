//! The repository part of "Write with AI" lives in
//! `gitpoulpi_link::md_ai::context`; this keeps the two questions that read
//! the user's settings on the terminal's behalf (a test never does).

pub(crate) use gitpoulpi_link::md_ai::context::{forget, Choice, Why};

use super::ai::AiScope;

/// The user's `[ai]` table, unless this is a unit test.
fn ai_config() -> Option<gitpoulpi_config::AiConfig> {
    if cfg!(test) {
        return None;
    }
    gitpoulpi_config::Settings::resolve_ambient()
        .ok()
        .map(|s| s.config().ai.clone())
}

/// The default of the box: `ai.hosting_reply.read_repository`, repository
/// override applied. Off unless the user turned it on.
pub(crate) fn default_on(scope: &AiScope) -> bool {
    gitpoulpi_link::md_ai::context::default_on_with(scope, ai_config().as_ref())
}

/// Whether the box is offered for a text of this scope. `allows` is false
/// for a text written from something else (a pull request description).
pub(crate) fn offered(scope: &AiScope, allows: bool) -> Choice {
    gitpoulpi_link::md_ai::context::offered_with(scope, allows, ai_config().as_ref())
}
