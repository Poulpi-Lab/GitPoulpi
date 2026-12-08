//! More of the conversation view: the unread markers and "Next unread entry", the links and Mermaid
//! diagrams of the selected entry (the list, the question before an address opens, the diagram viewer),
//! "Open code of thread", and the composer's Write / Preview / Split modes. The terminal UI's
//! `item_view` (links) and `conversation_ui` (unread, the composer) are the references; the unread rules
//! are the shared `gitpoulpi_link::conversation_unread`.

use std::rc::Rc;

use gitpoulpi_app::palette::vocab::item::CodeRef;
use gitpoulpi_hosting::conversation::{ItemKey, ItemKind, TimelineEntry};
use gitpoulpi_hosting::refs::RefKind;
use gitpoulpi_hosting::xrefs::{self, ItemTarget as XItem, XrefContext, XrefTarget};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::conversation_unread as unread;
use gpui_kit::{App, ClipboardItem, Context, Focusable as _, Window};

use super::cards::clean;
use super::ItemView;
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};
use crate::dialogs::{self, Choice, Spec};

/// What the composer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The text field.
    #[default]
    Write,
    /// The text as the host will show it.
    Preview,
    /// Both, side by side.
    Split,
}

/// A link of an entry: a web address, or a Mermaid diagram that opens in the viewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    /// Empty for a diagram.
    pub url: String,
    pub diagram: Option<String>,
    /// What a reference meant: an item of the repository's linked sources opens in this view.
    pub xref: Option<XrefTarget>,
}

/// The web addresses and the ```mermaid blocks of `markdown`, each once, in order of appearance.
pub fn links_of(markdown: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    let mut fence: Option<Vec<String>> = None;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if let Some(lines) = fence.as_mut() {
            if trimmed.starts_with("```") {
                let source = lines.join("\n");
                out.push(Link {
                    label: msg::item_view::link_diagram(
                        source.lines().next().unwrap_or("").trim().to_string(),
                    ),
                    url: String::new(),
                    diagram: Some(source),
                    xref: None,
                });
                fence = None;
            } else {
                lines.push(line.to_string());
            }
            continue;
        }
        if trimmed.starts_with("```mermaid") {
            fence = Some(Vec::new());
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("http://").or_else(|| rest.find("https://")) {
            let tail = &rest[at..];
            let end = tail
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, ')' | '>' | ']' | '"' | '\'' | '<')
                })
                .unwrap_or(tail.len());
            let url = tail[..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
            if url.len() > "https://".len() && !out.iter().any(|l| l.url == url) {
                out.push(Link {
                    label: url.to_string(),
                    url: url.to_string(),
                    diagram: None,
                    xref: None,
                });
            }
            rest = &tail[end.max(1)..];
        }
    }
    out
}

/// The words an item reference shows in the links list (the terminal's `link_label`).
fn link_label(item: &XItem) -> String {
    let key = if item.key.is_empty() {
        item.number.to_string()
    } else {
        item.key.clone()
    };
    match item.kind {
        RefKind::Issue => msg::item_view::link_issue(clean(&key)),
        RefKind::PullRequest => msg::item_view::link_request(clean(&key)),
    }
}

/// The text of an entry that can hold links.
fn entry_text(entry: &TimelineEntry) -> String {
    match entry {
        TimelineEntry::Comment(c) => c.body.text.clone(),
        TimelineEntry::Review(r) => r.body.text.clone(),
        TimelineEntry::Thread(t) => t
            .comments
            .iter()
            .map(|c| c.body.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n"),
        TimelineEntry::Event(_) => String::new(),
    }
}

impl ItemView {
    // -- unread -------------------------------------------------------------------------------------------------

    /// The viewer's login on the host (their own entries are never new to them).
    fn me(&self) -> Option<String> {
        self.identity.as_ref().and_then(|i| i.login.clone())
    }

    /// Whether the `ix`th entry shown is unread: after what was seen at the last visit, by someone else.
    pub fn is_unread_at(&self, ix: usize) -> bool {
        let me = self.me();
        self.shown()
            .get(ix)
            .is_some_and(|e| unread::is_unread(e, self.seen_at.as_deref(), &me))
    }

    pub fn has_unread(&self) -> bool {
        (0..self.shown().len()).any(|i| self.is_unread_at(i))
    }

    /// `n`: the next unread entry after the selected one, wrapping around once.
    pub fn next_unread(&mut self, cx: &mut Context<Self>) {
        let len = self.shown().len();
        let from = self.cursor.unwrap_or(len.saturating_sub(1));
        match unread::next_unread(len, from, |i| self.is_unread_at(i)) {
            Some(ix) => self.select(ix, cx),
            None => self.say(msg::item_view::WHY_NO_UNREAD.get().to_string(), cx),
        }
    }

    /// Leaves what was shown as "seen" in the repository's state, then asks the window to close the view.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.mark_seen();
        cx.emit(super::ItemEvent::Close);
    }

    fn mark_seen(&self) {
        let (Some(root), Some(page)) = (self.target.repo_root.as_deref(), self.page.as_ref())
        else {
            return;
        };
        let Some((at, id)) = unread::newest(&page.entries) else {
            return;
        };
        let path = gitpoulpi_link::repo_state_path::repo_state_path(root);
        let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        state.mark_conversation_seen(&self.target.seen_key(), &at, &id, now);
        let _ = state.save(&path);
    }

    /// What the last visit left as "seen", read when the view opens.
    pub(super) fn load_seen(target: &gitpoulpi_link::item_target::ItemTarget) -> Option<String> {
        let root = target.repo_root.as_deref()?;
        let state = gitpoulpi_session::RepoState::load(
            &gitpoulpi_link::repo_state_path::repo_state_path(root),
        )
        .ok()?;
        state
            .conversation_seen
            .get(&target.seen_key())
            .map(|s| s.at.clone())
            .filter(|a| !a.is_empty())
    }

    // -- links and diagrams ---------------------------------------------------------------------------------------

    /// The links and diagrams of the selected entry.
    pub fn selected_links(&self) -> Vec<Link> {
        let text = if self.opening_selected() {
            self.page
                .as_ref()
                .map(|p| p.header.body.text.clone())
                .unwrap_or_default()
        } else {
            let Some(entry) = self.cursor.and_then(|c| self.shown().get(c).copied()) else {
                return Vec::new();
            };
            entry_text(entry)
        };
        let mut links = links_of(&text);
        // The references the repository's linked sources give a meaning to (`#7`, `ABC-12`).
        let ctx = XrefContext {
            family: Some(self.target.integration.kind.family()),
            web_base: gitpoulpi_hosting::integration_web_base(&self.target.integration)
                .unwrap_or_default(),
            project: self.target.project.clone(),
            repo_links: self.target.bases.clone(),
            ..Default::default()
        };
        for x in xrefs::scan(&text, &ctx) {
            let (label, url) = match &x.target {
                XrefTarget::InApp(item) => (link_label(item), String::new()),
                XrefTarget::Commit { sha, url: Some(u) } if !u.is_empty() => (
                    msg::item_view::link_commit(sha.chars().take(10).collect::<String>()),
                    u.clone(),
                ),
                _ => continue,
            };
            let fresh = if url.is_empty() {
                !links.iter().any(|l| l.xref.as_ref() == Some(&x.target))
            } else {
                !links.iter().any(|l| l.url == url)
            };
            if fresh {
                links.push(Link {
                    label,
                    url,
                    diagram: None,
                    xref: Some(x.target),
                });
            }
        }
        links
    }

    /// The item `x` of a reference, when this view can read it: the profile, the project and the key to
    /// read (the terminal's `resolve`).
    fn resolve(&self, x: &XItem) -> Option<gitpoulpi_link::item_target::ItemTarget> {
        use gitpoulpi_config::ApiFamily;
        let family = x.family;
        if matches!(family, ApiFamily::LocalMarkdown | ApiFamily::Trello) {
            return None;
        }
        let same_base = |a: &str, b: &str| {
            let norm = |s: &str| s.trim().trim_end_matches('/').to_ascii_lowercase();
            !a.trim().is_empty() && norm(a) == norm(b)
        };
        let integration = if self.target.integration.kind.family() == family
            && (x.web_base.is_empty()
                || same_base(
                    &gitpoulpi_hosting::integration_web_base(&self.target.integration)
                        .unwrap_or_default(),
                    &x.web_base,
                )) {
            self.target.integration.clone()
        } else {
            self.target
                .all
                .iter()
                .find(|i| {
                    i.kind.family() == family
                        && same_base(
                            &gitpoulpi_hosting::integration_web_base(i).unwrap_or_default(),
                            &x.web_base,
                        )
                })?
                .clone()
        };
        let by_key = matches!(
            family,
            ApiFamily::Jira | ApiFamily::Linear | ApiFamily::YouTrack
        );
        let key_text = x.key.trim_start_matches(['#', '!']).to_string();
        if !by_key && x.number == 0 {
            return None;
        }
        let kind = match x.kind {
            RefKind::Issue => ItemKind::Issue,
            RefKind::PullRequest => ItemKind::PullRequest,
        };
        let key = ItemKey {
            kind,
            number: x.number,
            id: if by_key { key_text } else { String::new() },
        };
        let reference = if x.key.is_empty() {
            format!("#{}", x.number)
        } else {
            x.key.clone()
        };
        Some(gitpoulpi_link::item_target::ItemTarget {
            integration,
            all: self.target.all.clone(),
            project: if x.project.is_empty() {
                self.target.project.clone()
            } else {
                x.project.clone()
            },
            key,
            reference,
            title: String::new(),
            web_url: String::new(),
            repo_root: self.target.repo_root.clone(),
            bases: self.target.bases.clone(),
        })
    }

    /// A link was activated: an item of the linked sources opens here and this one waits on the Back
    /// stack; a diagram opens in the viewer; an address is shown first and opens on a yes.
    fn follow(&mut self, link: Link, window: &mut Window, cx: &mut Context<Self>) {
        // Inside the review the page the reviewer is on is not replaced: the address is asked (the
        // terminal's `activate_link` with `embedded`).
        if let Some(XrefTarget::InApp(x)) = &link.xref {
            if let Some(target) = self.resolve(x).filter(|_| !self.embedded) {
                return self.push_item(target, cx);
            }
        }
        // A commit reveals in the Log when the repository is here, else it is an address like the rest
        // (the terminal's `activate_link`).
        if let Some(XrefTarget::Commit { sha, url }) = &link.xref {
            if self.target.repo_root.is_some() && sha.len() >= 7 && !self.embedded {
                return cx.emit(super::ItemEvent::ShowCommit(sha.to_ascii_lowercase()));
            }
            if let Some(u) = url.clone().filter(|u| !u.is_empty()) {
                ask_open(u, window, cx);
            }
            return;
        }
        activate(link, window, cx);
    }

    // -- the Back stack -------------------------------------------------------------------------------------------

    /// Leaves the item for another one: this one waits on the stack.
    fn push_item(
        &mut self,
        target: gitpoulpi_link::item_target::ItemTarget,
        cx: &mut Context<Self>,
    ) {
        self.mark_seen();
        let seen_at = Self::load_seen(&target);
        let frame = super::Frame {
            target: std::mem::replace(&mut self.target, target),
            request: self.request.take(),
            phase: std::mem::replace(&mut self.phase, super::Phase::Loading),
            page: self.page.take(),
            caps: self.caps.take(),
            identity: self.identity.take(),
            cursor: self.cursor.take(),
            seen_at: std::mem::replace(&mut self.seen_at, seen_at),
        };
        self.stack.push(frame);
        self.reset_after_switch(cx);
        self.read(super::Mode::Open);
    }

    /// Back to the item the view came from.
    pub fn back(&mut self, cx: &mut Context<Self>) {
        let Some(frame) = self.stack.pop() else {
            return self.say(msg::item_view::WHY_NO_BACK.get().to_string(), cx);
        };
        self.mark_seen();
        self.target = frame.target;
        self.request = frame.request;
        self.phase = frame.phase;
        self.page = frame.page;
        self.caps = frame.caps;
        self.identity = frame.identity;
        self.cursor = frame.cursor;
        self.seen_at = frame.seen_at;
        self.reset_after_switch(cx);
        self.read(super::Mode::Refresh);
    }

    /// The comment box and the status start again for the item now shown.
    fn reset_after_switch(&mut self, cx: &mut Context<Self>) {
        self.compose = None;
        self.ensure_composer();
        self.clear_composer = true;
        self.internal = false;
        self.message = None;
        self.loading_older = false;
        self.read_rx = None;
        self.dismiss_ai(cx);
        cx.notify();
    }

    /// `l`: the entry's links in a list; the pick opens it.
    pub fn open_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let links = self.selected_links();
        if links.is_empty() {
            return self.say(msg::item_view::WHY_NO_LINKS.get().to_string(), cx);
        }
        self.pick_link(links, window, cx);
    }

    /// `g`: the entry's only diagram opens at once, several are chosen from a list.
    pub fn open_diagram(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut diagrams: Vec<Link> = self
            .selected_links()
            .into_iter()
            .filter(|l| l.diagram.is_some())
            .collect();
        match diagrams.len() {
            0 => self.say(msg::item_view::WHY_NO_DIAGRAM.get().to_string(), cx),
            1 => activate(diagrams.remove(0), window, cx),
            _ => self.pick_link(diagrams, window, cx),
        }
    }

    /// Where the selected entry's code is, when it is a code thread.
    pub fn selected_code(&self) -> Option<CodeRef> {
        let entry = self.shown().get(self.cursor?).copied()?;
        let TimelineEntry::Thread(t) = entry else {
            return None;
        };
        (!t.path.is_empty()).then(|| CodeRef {
            thread_id: t.id.clone(),
            path: t.path.clone(),
            line: t.line,
            original_line: t.original_line,
            old_side: t.side == gitpoulpi_hosting::DiffSide::Old,
            outdated: t.outdated || t.line.is_none(),
        })
    }

    /// Why `Shift+G` is not offered (`None`: the selected entry is a code thread of a request the app can
    /// review).
    pub fn code_why(&self) -> Option<&'static str> {
        let request =
            self.target.key.kind == gitpoulpi_hosting::conversation::ItemKind::PullRequest;
        if !request || !gitpoulpi_app::provider_caps::supports_review(self.target.integration.kind)
        {
            Some(msg::item_view::WHY_NO_CODE_HERE.get())
        } else if self.selected_code().is_none() {
            Some(msg::item_view::WHY_NO_CODE.get())
        } else {
            None
        }
    }

    /// `Shift+G`: the code of a thread opens in the in-app review of the request, on its Files page.
    pub fn open_code(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.code_why() {
            return self.say(why.to_string(), cx);
        }
        let Some(code) = self.selected_code() else {
            return;
        };
        let target = self.review_target();
        cx.emit(super::ItemEvent::OpenCode(Box::new(target), Box::new(code)));
    }

    /// The request as the review opens on it (its branches come from the list row when there is one, else
    /// from what the review reads).
    pub fn review_target(&self) -> gitpoulpi_link::review_model::ReviewTarget {
        let t = &self.target;
        let (source, target) = self
            .request
            .as_ref()
            .map(|r| (r.source_branch.clone(), r.target_branch.clone()))
            .unwrap_or_default();
        let source_project = self.request.as_ref().and_then(|r| r.source_project.clone());
        gitpoulpi_link::review_model::ReviewTarget {
            integration: t.integration.clone(),
            all: t.all.clone(),
            project: t.project.clone(),
            number: t.key.number,
            iid_label: t.reference.clone(),
            title: t.title.clone(),
            remote: String::new(),
            web_url: t.web_url.clone(),
            source_branch: source,
            source_project,
            target_branch: target,
            patch_set: None,
            compare_patch_set: None,
            repo_root: t.repo_root.clone(),
        }
    }

    fn pick_link(&mut self, links: Vec<Link>, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = links
            .into_iter()
            .map(|link| {
                let me = me.clone();
                PickRow {
                    label: link.label.clone().into(),
                    shortcut: "".into(),
                    reason: None,
                    dim: false,
                    rule_above: false,
                    run: Rc::new(move |window, cx| {
                        let _ = me.update(cx, |this, cx| this.follow(link.clone(), window, cx));
                    }),
                }
            })
            .collect();
        let title = msg::item_view::PALETTE_LINKS.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    // -- the metadata --------------------------------------------------------------------------------------------

    /// The metadata fields the provider takes for this item (reviewers only for a request).
    pub fn meta_fields(&self) -> Vec<crate::meta::MetaField> {
        use crate::meta::{supports_field, MetaField};
        let request =
            self.target.key.kind == gitpoulpi_hosting::conversation::ItemKind::PullRequest;
        MetaField::ALL
            .into_iter()
            .filter(|f| request || *f != MetaField::Reviewers)
            .filter(|f| supports_field(self.target.integration.kind, *f))
            .collect()
    }

    /// What a picker edits: this conversation's item.
    fn meta_target(&self) -> crate::meta::MetaTarget {
        crate::meta::MetaTarget {
            integration: self.target.integration.clone(),
            all: self.target.all.clone(),
            project: self.target.project.clone(),
            kind: if self.target.key.kind == gitpoulpi_hosting::conversation::ItemKind::PullRequest
            {
                gitpoulpi_hosting::MetaKind::PullRequest
            } else {
                gitpoulpi_hosting::MetaKind::Issue
            },
            number: self.target.key.number,
            caption: format!("{} {}", self.target.reference, self.target.title),
        }
    }

    /// Opens the picker of `field`; once the host took the edit the conversation is read again.
    pub fn edit_meta(
        &mut self,
        field: crate::meta::MetaField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.meta_fields().contains(&field) {
            return self.say(msg::hosting_ui::WHY_NO_META.get().to_string(), cx);
        }
        let me = cx.entity().downgrade();
        crate::meta::view::open(
            window,
            cx,
            self.factory.clone(),
            self.meta_target(),
            field,
            move |text, _, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.say(text, cx);
                    this.refresh(cx);
                });
            },
        );
    }

    /// The list of metadata fields the provider takes; the pick opens its picker.
    pub fn meta_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.meta_fields();
        if fields.is_empty() {
            return self.say(msg::hosting_ui::WHY_NO_META.get().to_string(), cx);
        }
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = fields
            .into_iter()
            .map(|field| {
                let me = me.clone();
                PickRow {
                    label: field.menu_label().into(),
                    shortcut: "".into(),
                    reason: None,
                    dim: false,
                    rule_above: false,
                    run: Rc::new(move |window, cx| {
                        let _ = me.update(cx, |this, cx| this.edit_meta(field, window, cx));
                    }),
                }
            })
            .collect();
        let title = msg::desktop::ITEM_EDIT_METADATA.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    // -- the composer's modes ------------------------------------------------------------------------------------

    /// Whether the comment box, or its AI panel, has the keyboard.
    pub fn composer_focused(&self, window: &Window, cx: &App) -> bool {
        self.composer.read(cx).focus_handle(cx).is_focused(window) || self.ai_focused(window, cx)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        cx.notify();
    }

    /// `Alt+P`: the text as the host will show it, and back.
    pub fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        if !self.avail(cx).composer {
            return self.say(msg::item_view::WHY_NO_COMPOSER.get().to_string(), cx);
        }
        self.mode = if self.mode == Mode::Preview {
            Mode::Write
        } else {
            Mode::Preview
        };
        cx.notify();
    }

    /// `Alt+L`: the text and its preview side by side, and back.
    pub fn toggle_split(&mut self, cx: &mut Context<Self>) {
        if !self.avail(cx).composer {
            return self.say(msg::item_view::WHY_NO_COMPOSER.get().to_string(), cx);
        }
        self.mode = if self.mode == Mode::Split {
            Mode::Write
        } else {
            Mode::Split
        };
        cx.notify();
    }
}

/// A link was activated: a diagram opens in the viewer, an address is shown first and opens on a yes (the
/// text is untrusted).
fn activate(link: Link, window: &mut Window, cx: &mut App) {
    match link.diagram {
        Some(source) => show_diagram(source, window, cx),
        None => ask_open(link.url, window, cx),
    }
}

pub(crate) fn ask_open(url: String, window: &mut Window, cx: &mut App) {
    if url.is_empty() {
        return;
    }
    let spec = Spec {
        title: msg::link_confirm::TITLE.get().to_string(),
        lines: vec![msg::link_confirm::BODY.get().to_string(), url.clone()],
        choices: vec![
            Choice::new(msg::link_confirm::OPEN.get()),
            Choice::new(msg::dialog::CANCEL.get()),
        ],
        hint: msg::diff_actions::CONFIRM_HINT.get().to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if ix == 0 {
                cx.open_url(&url);
            }
        },
        || {},
    );
}

/// The diagram's script in a dialog, with a Copy answer: the viewer of the terminal UI shows the script too.
pub(super) fn show_diagram(source: String, window: &mut Window, cx: &mut App) {
    let lines: Vec<String> = source.lines().map(|l| l.replace('\t', "    ")).collect();
    let spec = Spec {
        title: msg::item_view::PALETTE_OPEN_DIAGRAM.get().to_string(),
        lines,
        choices: vec![
            Choice::new(msg::mermaid::COPY_BUTTON.get()),
            Choice::new(msg::dialog::CANCEL.get()),
        ],
        hint: msg::diff_actions::CONFIRM_HINT.get().to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if ix == 0 {
                cx.write_to_clipboard(ClipboardItem::new_string(source.clone()));
            }
        },
        || {},
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_found_once_and_trimmed() {
        let links = links_of("See [docs](https://example.com/a) and https://example.com/b.\nAgain https://example.com/a");
        let urls: Vec<&str> = links.iter().map(|l| l.url.as_str()).collect();
        assert_eq!(urls, ["https://example.com/a", "https://example.com/b"]);
    }

    #[test]
    fn a_mermaid_block_is_a_diagram_and_its_text_holds_no_address() {
        let links = links_of("Intro\n```mermaid\ngraph TD\nA-->B\n```\nhttps://example.com");
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].diagram.as_deref(), Some("graph TD\nA-->B"));
        assert!(links[0].url.is_empty());
        assert_eq!(links[1].url, "https://example.com");
    }

    #[test]
    fn other_code_fences_are_not_diagrams() {
        assert!(links_of("```rust\nlet a = 1;\n```").is_empty());
    }
}
