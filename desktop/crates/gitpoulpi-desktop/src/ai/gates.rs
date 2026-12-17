//! The two questions a request can ask before it goes out, and the queue that carries them from the
//! worker thread to the window that asked.
//!
//! The worker builds and cleans its request, then asks through the job's gates
//! ([`gitpoulpi_ai::SendGate`] "What is sent", [`gitpoulpi_ai::LimitGate`] "Over the AI limit") and waits
//! for the answer. A gate only queues a [`Question`] and wakes the window; the window's task opens the
//! dialog (`questions.rs`). A dialog closed without an answer, or a request canceled meanwhile, drops
//! the reply and the worker reads that as Cancel: nothing is sent.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gitpoulpi_ai::{Cut, LimitAnswer, LimitGate, Prepared, SendGate};
use gitpoulpi_config::AiAction;
use tokio::sync::oneshot;

use crate::daemon::Notifier;

/// What the user chose in "What is sent".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentAnswer {
    Send,
    /// Send, and write `[ai.sent_preview] <action> = false`.
    SendAndHide,
    Cancel,
}

/// One question for the window.
pub enum Question {
    Sent {
        action: AiAction,
        /// The profile's name.
        via: String,
        /// The action's name in the UI language.
        label: String,
        sent: Box<Prepared>,
        reply: oneshot::Sender<SentAnswer>,
    },
    Limit {
        cuts: Vec<Cut>,
        reply: oneshot::Sender<LimitAnswer>,
    },
}

/// The questions waiting for the window.
pub struct Questions {
    queue: Mutex<VecDeque<Question>>,
    notifier: Arc<Notifier>,
}

impl Questions {
    pub fn new(notifier: Arc<Notifier>) -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::new(VecDeque::new()),
            notifier,
        })
    }

    fn push(&self, question: Question) {
        self.queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(question);
        self.notifier.bump();
    }

    /// The questions that arrived since the last call, oldest first.
    pub fn take(&self) -> Vec<Question> {
        self.queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
            .collect()
    }
}

/// The worker's side of "What is sent".
pub struct SentGate {
    pub questions: Arc<Questions>,
    pub action: AiAction,
    pub via: String,
    pub label: String,
}

#[async_trait::async_trait]
impl SendGate for SentGate {
    async fn confirm(&self, sent: &Prepared) -> bool {
        let (reply, answer) = oneshot::channel();
        self.questions.push(Question::Sent {
            action: self.action,
            via: self.via.clone(),
            label: self.label.clone(),
            sent: Box::new(sent.clone()),
            reply,
        });
        // A dropped window or a canceled request drops the sender.
        matches!(answer.await, Ok(SentAnswer::Send | SentAnswer::SendAndHide))
    }
}

/// The worker's side of "Over the AI limit".
pub struct CutGate {
    pub questions: Arc<Questions>,
}

#[async_trait::async_trait]
impl LimitGate for CutGate {
    async fn ask(&self, cuts: &[Cut]) -> LimitAnswer {
        let (reply, answer) = oneshot::channel();
        self.questions.push(Question::Limit {
            cuts: cuts.to_vec(),
            reply,
        });
        answer.await.unwrap_or(LimitAnswer::Cancel)
    }
}
