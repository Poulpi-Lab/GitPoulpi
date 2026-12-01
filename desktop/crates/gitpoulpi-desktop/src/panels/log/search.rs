//! The Log's find bar: matches by summary, author or SHA prefix; the other rows dim.

use crate::zoom::zpx;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gitpoulpi_core::domain::{CommitNode, Oid, Ref, RefKind};
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    Icon, Sizable as _,
};
use gpui_kit::{
    div, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window,
};

use super::LogPanel;
use crate::graph::Entry;
use crate::theme::Skin;

pub(super) struct SearchState {
    pub input: Entity<InputState>,
    pub open: bool,
    pub query: String,
    /// Display indices of the matching rows.
    pub matches: Vec<usize>,
    pub match_ix: usize,
}

impl SearchState {
    pub fn new(window: &mut Window, cx: &mut Context<LogPanel>) -> (Self, Vec<Subscription>) {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(msg::search::EMPTY_NOTHING_YET.get())
        });
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut LogPanel, input, ev: &InputEvent, _window, cx| match ev {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    // Enter reports a change too: the same text must not start the tour over.
                    if text == this.search.query {
                        return;
                    }
                    this.search.query = text;
                    this.recompute_matches(cx);
                    // Typing lands on the first hit, as in the terminal UI.
                    if this.search.active() {
                        if let Some(&ix) = this.search.matches.first() {
                            this.select(ix, cx);
                        }
                    }
                }
                InputEvent::PressEnter { shift, .. } => {
                    this.step_match(if *shift { -1 } else { 1 }, cx)
                }
                _ => {}
            },
        )];
        (
            Self {
                input,
                open: false,
                query: String::new(),
                matches: Vec::new(),
                match_ix: 0,
            },
            subs,
        )
    }

    pub fn active(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub fn match_set(&self) -> Arc<HashSet<usize>> {
        Arc::new(self.matches.iter().copied().collect())
    }
}

/// The terminal UI's rule (`commit_matches`): the whole message, the author's name and email, the hash
/// anywhere in it, or the name of a ref on the commit, case-insensitively.
fn node_matches(n: &CommitNode, lowercase_query: &str, ref_names: &[String]) -> bool {
    n.message.to_lowercase().contains(lowercase_query)
        || n.author_name.to_lowercase().contains(lowercase_query)
        || n.author_email.to_lowercase().contains(lowercase_query)
        || n.id.to_hex().contains(lowercase_query)
        || ref_names
            .iter()
            .any(|r| r.to_lowercase().contains(lowercase_query))
}

/// The names the terminal UI's search reads of a ref (`origin/main` for a remote branch).
fn ref_name(r: &Ref) -> String {
    match &r.kind {
        RefKind::LocalBranch { name } | RefKind::Tag { name } => name.clone(),
        RefKind::RemoteBranch { remote, name } => format!("{remote}/{name}"),
    }
}

/// Display indices of the commit rows matching `query` (a blank query: none).
pub(super) fn matching_rows(
    entries: &[Entry],
    nodes: &[CommitNode],
    refs: &[Ref],
    by_commit: &HashMap<Oid, Vec<usize>>,
    query: &str,
) -> Vec<usize> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let q = query.to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter_map(|(ix, e)| match e {
            Entry::Commit(i) => {
                let n = &nodes[*i];
                let names: Vec<String> = by_commit
                    .get(&n.id)
                    .into_iter()
                    .flatten()
                    .map(|r| ref_name(&refs[*r]))
                    .collect();
                node_matches(n, &q, &names).then_some(ix)
            }
            _ => None,
        })
        .collect()
}

impl LogPanel {
    /// The rows that match: the text hits, narrowed to the chosen authors' commits; with no text search
    /// the author filter's own commits are the hits. No filter and no text is no hits.
    pub(super) fn recompute_matches(&mut self, cx: &mut Context<Self>) {
        let entries = self.data.layout.entries();
        let nodes = &self.data.nodes;
        let text = (!self.search.query.trim().is_empty()).then(|| {
            matching_rows(
                entries,
                nodes,
                &self.data.refs,
                &self.data.refs_by_commit,
                &self.search.query,
            )
        });
        self.search.matches = if self.authors.is_empty() {
            text.unwrap_or_default()
        } else {
            let by_author = |ix: &usize| {
                matches!(entries.get(*ix), Some(Entry::Commit(i))
                    if super::authors::commit_by(&nodes[*i], &self.authors))
            };
            match text {
                Some(t) => t.into_iter().filter(by_author).collect(),
                None => (0..entries.len()).filter(by_author).collect(),
            }
        };
        self.search.match_ix = 0;
        cx.notify();
    }

    pub(super) fn step_match(&mut self, dir: isize, cx: &mut Context<Self>) {
        if self.search.matches.is_empty() {
            return;
        }
        let n = self.search.matches.len() as isize;
        self.search.match_ix = (self.search.match_ix as isize + dir).rem_euclid(n) as usize;
        let ix = self.search.matches[self.search.match_ix];
        self.select(ix, cx);
    }

    pub fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = !self.search.open;
        if self.search.open {
            self.search
                .input
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        } else {
            self.search.query.clear();
            self.recompute_matches(cx);
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// An agent's `ui show search`: the find bar open with `query` in it (Enter is the user's) and the first
    /// hit selected.
    pub fn agent_search(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = true;
        let text = query.to_string();
        self.search
            .input
            .update(cx, |i, cx| i.set_value(text.clone(), window, cx));
        self.search.query = text;
        self.recompute_matches(cx);
        if let Some(&ix) = self.search.matches.first() {
            self.select(ix, cx);
        }
        self.search
            .input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// The display rows the find (and the author filter) lit.
    pub fn search_hits(&self) -> Vec<usize> {
        self.search.matches.clone()
    }

    /// The text in the find bar (empty when none is open).
    pub fn search_query(&self) -> &str {
        if self.search.open {
            &self.search.query
        } else {
            ""
        }
    }

    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = true;
        self.search
            .input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// The counter of the find bar, as the terminal UI words it: `3 of 16`, `0 of 0` when nothing matches.
    pub fn search_counter(&self) -> String {
        let s = &self.search;
        if s.matches.is_empty() {
            msg::find_bar::counter(0, 0)
        } else {
            msg::find_bar::counter(s.match_ix + 1, s.matches.len())
        }
    }

    pub(super) fn search_bar(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.search;
        // The terminal UI's counter: `3 of 16`, `0 of 0` when nothing matches (also while the field is empty).
        let counter: SharedString = self.search_counter().into();
        // The terminal UI's three buttons, after the counter: previous, next, close.
        let button = |id: &'static str, glyph: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px(zpx(8.0))
                .rounded(zpx(3.0))
                .cursor_pointer()
                .bg(skin.selection)
                .text_color(skin.accent)
                .hover(|d| d.opacity(0.8))
                .child(glyph)
        };
        h_flex()
            .flex_none()
            .h(zpx(34.0))
            .px_3()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(
                Icon::new(AssetIcon::Search)
                    .small()
                    .text_color(skin.toolbar[7]),
            )
            .child(
                div()
                    .w(zpx(340.0))
                    .child(Input::new(&s.input).small().cleanable(true)),
            )
            .child(
                div()
                    .debug_selector(|| "log-search-counter".to_string())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(counter),
            )
            .child(div().flex_1())
            .child(
                button("log-search-prev", "\u{2191}")
                    .on_click(cx.listener(|this, _, _, cx| this.step_match(-1, cx))),
            )
            .child(
                button("log-search-next", "\u{2193}")
                    .on_click(cx.listener(|this, _, _, cx| this.step_match(1, cx))),
            )
            .child(
                button("log-search-close", "\u{2715}")
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_search(window, cx))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::Oid;

    fn node(n: u8, summary: &str, author: &str) -> CommitNode {
        CommitNode {
            id: Oid([n; 20]),
            parents: vec![],
            summary: summary.into(),
            message: summary.into(),
            author_name: author.into(),
            author_email: String::new(),
            timestamp: 0,
            refs: vec![],
        }
    }

    #[test]
    fn matches_message_author_email_sha_and_ref_names_but_not_other_rows() {
        let mut nodes = vec![
            node(0xab, "Fix the parser", "Alice"),
            node(0xcd, "Add docs", "Bob"),
        ];
        nodes[0].message = "Fix the parser\n\nlong body about lexers".into();
        nodes[1].author_email = "bob@example.org".into();
        let entries = [Entry::Wip, Entry::Commit(0), Entry::Commit(1)];
        let refs = vec![Ref {
            kind: RefKind::RemoteBranch {
                remote: "origin".into(),
                name: "release".into(),
            },
            target: Oid([0xcd; 20]),
            visibility: Default::default(),
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }];
        let by: HashMap<Oid, Vec<usize>> = HashMap::from([(Oid([0xcd; 20]), vec![0])]);
        let find = |q: &str| matching_rows(&entries, &nodes, &refs, &by, q);
        assert_eq!(find("PARSER"), vec![1]);
        assert_eq!(find("lexers"), vec![1], "the body, not only the summary");
        assert_eq!(find("bob"), vec![2]);
        assert_eq!(find("example.org"), vec![2], "the email");
        assert_eq!(find("abab"), vec![1]);
        assert_eq!(find("babab"), vec![1], "the hash anywhere in it");
        assert_eq!(find("origin/rel"), vec![2], "a ref name");
        assert!(find("").is_empty());
        assert!(find("   ").is_empty(), "a blank query lights nothing");
        assert!(find("zzz").is_empty());
    }
}
