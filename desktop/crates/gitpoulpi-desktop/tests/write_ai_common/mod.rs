//! What the "Write with AI" window tests of the review and of the forms share: a fake model behind the
//! `ai::set_test_client` seam (it answers a text, or hangs until the request is stopped, and keeps what it
//! was asked), and the temporary config directory's `[ai]` table. No process, no socket.

use std::sync::{Arc, Mutex, MutexGuard};

use gitpoulpi_desktop::ai;

/// The AI state is process-wide (the config, the running request, the client): one test at a time.
static SERIAL: Mutex<()> = Mutex::new(());

pub fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Fake {
    answer: String,
    hangs: bool,
    seen: Mutex<Vec<(String, String)>>,
}

#[async_trait::async_trait]
impl gitpoulpi_ai::AiClient for Fake {
    async fn complete(&self, system: &str, user: &str) -> gitpoulpi_ai::Result<String> {
        self.seen
            .lock()
            .unwrap()
            .push((system.to_string(), user.to_string()));
        if self.hangs {
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        }
        Ok(self.answer.clone())
    }
}

impl Fake {
    pub fn new(answer: &str) -> Arc<Self> {
        Arc::new(Self {
            answer: answer.to_string(),
            hangs: false,
            seen: Mutex::default(),
        })
    }

    #[allow(dead_code)]
    pub fn hanging() -> Arc<Self> {
        Arc::new(Self {
            answer: "never".into(),
            hangs: true,
            seen: Mutex::default(),
        })
    }

    /// The requests it was asked, oldest first (system text, user text).
    pub fn calls(&self) -> Vec<(String, String)> {
        self.seen.lock().unwrap().clone()
    }
}

/// Writes the isolated config directory's `config.toml`: AI `enabled`, and the fake behind the client
/// seam. "What is sent" is switched off for hosting replies: the tests that look at it say so.
#[allow(dead_code)]
pub fn configure(enabled: bool, fake: &Arc<Fake>) {
    ai::set_test_client(None);
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    // The Recent list is kept in the config directory, which the tests of a process share.
    let _ = std::fs::remove_file(std::path::Path::new(&dir).join("ai-hints.toml"));
    let text = format!(
        "[ai]\nenabled = {enabled}\n[ai.sent_preview]\nhosting_reply = false\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '/bin/true'\nargs = []\n"
    );
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
    ai::set_test_client(Some(fake.clone() as Arc<dyn gitpoulpi_ai::AiClient>));
}
