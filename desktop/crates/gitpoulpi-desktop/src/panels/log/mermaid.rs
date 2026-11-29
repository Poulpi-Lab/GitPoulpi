//! `Copy as Mermaid gitGraph` (`Shift+Y`): the selected commits (or the one under the cursor) as a Mermaid
//! `gitGraph` script, the text the CLI's `log --format mermaid` prints too. A dialog shows the start of
//! the script and offers to copy it; with a run to HEAD longer than the selection it offers that run as
//! well. The level of detail, the direction and the fence are the `ui.mermaid_*` settings.

use gitpoulpi_core::domain::{
    attach_refs, commits_to_tip, mermaid_git_graph, CommitNode, MermaidOptions, Oid,
};
use gitpoulpi_i18n::msg;
use gpui_kit::{ClipboardItem, Context, Window};

use super::LogPanel;
use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;

/// How many lines of the script the dialog shows.
const PREVIEW_LINES: usize = 14;

/// The script for `commits`.
pub(super) fn script(commits: &[CommitNode], head: Option<Oid>, opts: &MermaidOptions) -> String {
    mermaid_git_graph(commits, head, opts)
}

impl LogPanel {
    /// The settings' options for the script.
    fn mermaid_options(cx: &gpui_kit::App) -> MermaidOptions {
        let ui = &PrefsStore::get(cx).common().ui;
        MermaidOptions {
            detail: ui.mermaid_detail,
            orientation: ui.mermaid_orientation,
            fence: ui.mermaid_fence,
            subject_width: ui.mermaid_subject_width as usize,
        }
    }

    /// Opens the dialog for the selected commits.
    pub fn copy_mermaid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut nodes: Vec<CommitNode> = self.data.nodes.as_ref().clone();
        attach_refs(&mut nodes, &self.data.refs);
        let mut selected = self.target_commits();
        selected.retain(|id| nodes.iter().any(|n| n.id == *id));
        if selected.is_empty() {
            return self.say(msg::mermaid::NO_COMMITS.get(), cx);
        }
        let head = self.data.head;
        let picked: Vec<CommitNode> = nodes
            .iter()
            .filter(|n| selected.contains(&n.id))
            .cloned()
            .collect();
        let to_head = head
            .map(|h| commits_to_tip(&nodes, &selected, h))
            .unwrap_or_default();
        let opts = Self::mermaid_options(cx);
        let text = script(&picked, head, &opts);
        let mut lines: Vec<String> = text
            .lines()
            .take(PREVIEW_LINES)
            .map(str::to_string)
            .collect();
        if text.lines().count() > PREVIEW_LINES {
            lines.push("...".into());
        }
        let mut choices = vec![Choice::new(msg::mermaid::scope_selection(
            picked.len() as u64
        ))];
        let mut texts = vec![text];
        if head.is_some() && to_head.len() > picked.len() {
            choices.push(Choice::new(msg::mermaid::scope_to_head(
                to_head.len() as u64
            )));
            texts.push(script(&to_head, head, &opts));
        }
        choices.push(Choice::new(msg::undo_safety::BTN_CLOSE.get()));
        let copies = texts.len();
        let spec = Spec {
            title: msg::mermaid::VIEW_TITLE.get().to_string(),
            lines,
            choices,
            hint: msg::desktop::INFO_HINT.get().to_string(),
            highlight_first: true,
            yes_no_keys: false,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix < copies {
                    let echo = texts[ix].lines().next().unwrap_or_default().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(texts[ix].clone()));
                    crate::commands::status::set(
                        cx,
                        msg::input::copied(msg::mermaid::COPIED_WHAT.get(), echo),
                    );
                }
            },
            || {},
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_is_a_git_graph() {
        let node = CommitNode {
            id: Oid([1; 20]),
            parents: vec![],
            summary: "first".into(),
            message: "first".into(),
            author_name: "Ada".into(),
            author_email: String::new(),
            timestamp: 0,
            refs: vec![],
        };
        let opts = MermaidOptions {
            detail: Default::default(),
            orientation: Default::default(),
            fence: false,
            subject_width: 40,
        };
        assert!(script(&[node], None, &opts).contains("gitGraph"));
    }
}
