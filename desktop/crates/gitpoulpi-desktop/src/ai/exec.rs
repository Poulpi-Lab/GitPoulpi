//! The window's side of a request: the two questions a worker can stop at, as the shared
//! `gitpoulpi_link::ai_request::AiGates`. The job (profile, instructions, privacy, limits) and the work on
//! the worker thread are `gitpoulpi_link::ai_request` (`prepare_for_root`, `prepare_remote`, `execute`).

use std::sync::Arc;

use gitpoulpi_config::AiAction;
use gitpoulpi_link::ai_request::AiGates;

pub use gitpoulpi_link::ai_request::action_label;

use super::gates::{CutGate, Questions, SentGate};

/// The two dialogs a request can stop at, queued for the window that asked.
pub struct Gates {
    pub questions: Arc<Questions>,
}

impl AiGates for Gates {
    fn limit_gate(&self) -> Arc<dyn gitpoulpi_ai::LimitGate> {
        Arc::new(CutGate {
            questions: self.questions.clone(),
        })
    }

    fn send_gate(
        &self,
        action: AiAction,
        via: String,
        action_label: String,
    ) -> Arc<dyn gitpoulpi_ai::SendGate> {
        Arc::new(SentGate {
            questions: self.questions.clone(),
            action,
            via,
            label: action_label,
        })
    }

    /// The test seam: the client `ai::set_test_client` put in, else the profile's own.
    fn client(&self) -> Option<Arc<dyn gitpoulpi_ai::AiClient>> {
        super::state::test_client()
    }
}
