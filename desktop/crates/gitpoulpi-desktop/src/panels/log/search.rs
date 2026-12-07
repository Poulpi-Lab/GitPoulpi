//! The Log's find bar: matches by summary, author or SHA prefix; the other rows dim.

use crate::zoom::zpx;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gitpoulpi_core::domain::{CommitNode, Oid, Ref, RefKind};
use gitpoulpi_i18n::msg;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    Sizable as _,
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
        crate::hints::follow(
            &input,
            || msg::search::EMPTY_NOTHING_YET.get().to_string(),
            cx,
        );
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
        if self.search.open {
            self.close_search(window, cx);
        } else {
            self.open_search(window, cx);
        }
    }

    /// Closes the find bar: nothing is lit any more and the keyboard is back in the rows.
    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = false;
        self.search.query.clear();
        self.recompute_matches(cx);
        self.focus.focus(window, cx);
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

    /// Whether the find bar's field has the keyboard (the terminal UI's `InputMode::SearchingLog`).
    pub fn search_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.search.open
            && self
                .search
                .input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
    }

    /// Whether the find bar is open.
    pub fn search_is_open(&self) -> bool {
        self.search.open
    }

    /// Opens the find bar empty, as the terminal UI's (a new `LogSearch` per `InputMode::SearchingLog`):
    /// the query of an earlier search is not kept.
    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.open = true;
        self.search
            .input
            .update(cx, |i, cx| i.set_value("", window, cx));
        self.search.query.clear();
        self.recompute_matches(cx);
        self.search
            .input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// The terminal UI's find bar: a compact strip at the right end of the Log's top border row, with the
    /// magnifier, the field, the "3 of 16" counter and the previous / next / close buttons. The desktop's Log
    /// has no border row of its own, so the bar brings one (one terminal row high) over the header: drawn
    /// over the header it covered its titles. The keys it takes are named by the status line
    /// (`Workspace::mode_hint`).
    pub(super) fn search_bar(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.search;
        let counter = gitpoulpi_i18n::msg::find_bar::counter(
            if s.matches.is_empty() {
                0
            } else {
                s.match_ix + 1
            },
            s.matches.len(),
        );
        let no_hits = s.matches.is_empty() && s.active();
        let (accent, selection, hover, text) = (skin.accent, skin.selection, skin.hover, skin.text);
        let button = |id: &'static str, glyph: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .flex_none()
                .h_full()
                .px(zpx(6.0))
                .flex()
                .items_center()
                .text_xs()
                .text_color(accent)
                .bg(selection)
                .cursor_pointer()
                .hover(move |d| d.bg(hover).text_color(text))
                .child(glyph)
        };
        let bar = h_flex()
            .id("log-search-bar")
            .debug_selector(|| "log-search-bar".into())
            .flex_none()
            .h_full()
            .pl(zpx(6.0))
            .gap(zpx(6.0))
            .items_center()
            .bg(skin.dropdown_bg)
            .border_1()
            .border_color(skin.border_focused)
            .rounded(zpx(2.0))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child("\u{2315}"),
            )
            .child(
                div()
                    .debug_selector(|| "log-search-field".into())
                    .w(zpx(200.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .bg(skin.input_bg)
                    .text_color(if no_hits { skin.warning } else { skin.accent })
                    .child(
                        Input::new(&s.input)
                            .xsmall()
                            .appearance(false)
                            .bordered(false),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "log-search-counter".into())
                    .flex_none()
                    .min_w(zpx(56.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(counter)),
            )
            .child(
                h_flex()
                    .h_full()
                    .gap(zpx(1.0))
                    .child(button("log-search-prev", "\u{2191}").on_click(cx.listener(
                        |this, _, _, cx| {
                            cx.stop_propagation();
                            this.step_match(-1, cx);
                        },
                    )))
                    .child(button("log-search-next", "\u{2193}").on_click(cx.listener(
                        |this, _, _, cx| {
                            cx.stop_propagation();
                            this.step_match(1, cx);
                        },
                    )))
                    .child(button("log-search-close", "\u{2715}").on_click(cx.listener(
                        |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_search(window, cx);
                        },
                    ))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );
        // Floating over the top of the Log, right-aligned (the terminal UI paints it over the table's top
        // border, after the table): it takes no row, the header and the rows stay where they are. Deferred
        // above the column edges' grab bands (priority 1), so a press on the bar never grabs an edge.
        let float = h_flex()
            .id("log-search-float")
            .debug_selector(|| "log-search-row".into())
            .absolute()
            .top(zpx(1.0))
            .right(zpx(8.0))
            .h(zpx(SEARCH_BAR_H))
            .rounded(zpx(2.0))
            .shadow_md()
            .occlude()
            .child(bar);
        gpui_kit::deferred(float).with_priority(2)
    }
}

/// The find bar's height at 100 %: one terminal row (the terminal UI's bar is one row of its border).
const SEARCH_BAR_H: f32 = 24.0;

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
