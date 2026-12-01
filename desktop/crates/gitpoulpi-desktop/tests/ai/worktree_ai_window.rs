//! "Name with AI" of the Create worktree form: the button exists only while AI is on, it asks for a
//! description first (the terminal UI's wording), and the answer fills the Name and the branch. A fake
//! client (the `ai::set_test_client` seam) stands in for the model; the config is a temporary directory's.
#![cfg(feature = "ai")]

use crate::gesture_common;
use crate::refs_ops_common;

use std::sync::Arc;

use gesture_common::{centre, click_at};
use gpui_kit::{Modifiers, TestAppContext};
use refs_ops_common::*;

struct Fake(String);

#[async_trait::async_trait]
impl gitpoulpi_ai::AiClient for Fake {
    async fn complete(&self, _system: &str, _user: &str) -> gitpoulpi_ai::Result<String> {
        Ok(self.0.clone())
    }
}

fn ai_on(answer: &str) {
    gitpoulpi_desktop::ai::set_test_client(None);
    gitpoulpi_testkit::isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let text = "[ai]\nenabled = true\n[ai.sent_preview]\nworktree_name = false\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '/bin/true'\nargs = []\n";
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
    let client: Arc<dyn gitpoulpi_ai::AiClient> = Arc::new(Fake(answer.to_string()));
    gitpoulpi_desktop::ai::set_test_client(Some(client));
}

fn click(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = centre(cx, window, sel);
    click_at(cx, window, at, Modifiers::default());
}

#[gpui_kit::test]
fn the_ai_button_asks_for_a_description_and_the_answer_fills_the_names(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    ai_on(r#"{"name": "fix empty config", "branch": "fix/empty-config"}"#);
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    let f = form(cx);
    assert!(
        f.read_with(cx, |f, _| f.spec().fields.len()) == 6,
        "the description field is there while AI is on"
    );
    // No description: the form says so and asks nothing.
    click(cx, window, "form-extra");
    assert_eq!(form_error(cx).as_deref(), Some("describe the work first"));
    type_into(cx, window, 4, "fix the crash when the config file is empty");
    click(cx, window, "form-extra");
    wait_until(cx, "the names", |cx| {
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[3] == "fix/empty-config")
    });
    let name = form(cx).read_with(cx, |f, cx| f.values(cx).texts[0].clone());
    assert_eq!(name, "worktree-fix-empty-config");
    let folder = form(cx).read_with(cx, |f, cx| f.values(cx).texts[1].clone());
    assert!(folder.ends_with("-worktree-fix-empty-config"), "{folder}");
    gitpoulpi_desktop::ai::set_test_client(None);
}
