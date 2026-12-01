//! The Log's author filter (`Shift+A`, the funnel in the Author header): not a second mechanism, it feeds the
//! same match set the find bar paints, so the commits of the chosen authors are the hits and every other
//! row dims; a text search open at the same time narrows the hits further. Nothing is removed from the
//! graph and nothing is fetched: the authors are those of the commits the Log holds.
//!
//! The choice is per repository and kept in its state file (`log_author_filter`, the terminal UI's own
//! list), so it survives a restart and both frontends agree.

use crate::zoom::zpx;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use gitpoulpi_core::domain::CommitNode;
use gitpoulpi_i18n::msg::author_filter as m;
use gitpoulpi_session::RepoState;
use gpui_kit::{
    div, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::LogPanel;
use crate::commands::picker::{self, PickRow, Provider, RunFn};
use crate::theme::Skin;

/// The funnel glyph of the Author header (outline: no filter; filled: active).
const FUNNEL: &str = "\u{25BD}";
const FUNNEL_ACTIVE: &str = "\u{25BC}";

/// One author of the loaded history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AuthorEntry {
    pub key: String,
    pub name: String,
    pub email: String,
    /// Loaded commits by this author (0: chosen earlier, none loaded now).
    pub commits: usize,
}

/// What identifies an author: the lower-cased email, else the lower-cased name.
pub(super) fn author_key(name: &str, email: &str) -> String {
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        name.trim().to_lowercase()
    } else {
        email
    }
}

/// The authors of `nodes`, most commits first, then by name, then by key. Chosen keys with no loaded
/// commit are appended with 0 commits, so a filter set earlier can always be undone from the list.
pub(super) fn build_authors(nodes: &[CommitNode], chosen: &BTreeSet<String>) -> Vec<AuthorEntry> {
    let mut by_key: BTreeMap<String, AuthorEntry> = BTreeMap::new();
    for c in nodes {
        let key = author_key(&c.author_name, &c.author_email);
        by_key
            .entry(key.clone())
            .and_modify(|e| e.commits += 1)
            .or_insert_with(|| AuthorEntry {
                key,
                name: c.author_name.clone(),
                email: c.author_email.clone(),
                commits: 1,
            });
    }
    for key in chosen {
        by_key.entry(key.clone()).or_insert_with(|| AuthorEntry {
            key: key.clone(),
            name: key.clone(),
            email: String::new(),
            commits: 0,
        });
    }
    let mut out: Vec<AuthorEntry> = by_key.into_values().collect();
    out.sort_by(|a, b| {
        b.commits
            .cmp(&a.commits)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.key.cmp(&b.key))
    });
    out
}

/// Whether `commit` is by one of the chosen authors.
pub(super) fn commit_by(commit: &CommitNode, chosen: &BTreeSet<String>) -> bool {
    chosen.contains(&author_key(&commit.author_name, &commit.author_email))
}

/// The display names of the chosen authors: the name a loaded commit carries, else the stored key.
pub(super) fn chosen_names(nodes: &[CommitNode], chosen: &BTreeSet<String>) -> Vec<String> {
    let mut names: BTreeMap<String, String> =
        chosen.iter().map(|k| (k.clone(), k.clone())).collect();
    let mut left = chosen.len();
    for c in nodes {
        if left == 0 {
            break;
        }
        let key = author_key(&c.author_name, &c.author_email);
        if let Some(slot) = names.get_mut(&key) {
            if *slot == key {
                *slot = c.author_name.clone();
                left -= 1;
            }
        }
    }
    let mut out: Vec<String> = names.into_values().collect();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// The note the Log shows while a filter is on: the first name and how many more.
pub(super) fn note_text(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => m::note_one(one),
        [first, rest @ ..] => m::note_many(first, rest.len()),
    }
}

/// The filter saved for the repository.
pub(super) fn load(repo_root: &Path) -> BTreeSet<String> {
    RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(repo_root))
        .unwrap_or_default()
        .log_author_filter
        .into_iter()
        .collect()
}

/// Load-modify-save: the file also holds the folds and the ref filters.
fn save(repo_root: &Path, chosen: &BTreeSet<String>) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo_root);
    let mut state = RepoState::load(&path).unwrap_or_default();
    state.log_author_filter = chosen.iter().cloned().collect();
    let _ = state.save(&path);
}

fn status_text(count: usize) -> String {
    if count == 0 {
        m::STATUS_CLEARED.get().to_string()
    } else {
        m::status_on(count)
    }
}

impl LogPanel {
    /// Whether an author filter is on.
    pub fn author_filter_on(&self) -> bool {
        !self.authors.is_empty()
    }

    /// The display rows the search or the author filter matches.
    pub fn match_rows(&self) -> &[usize] {
        &self.search.matches
    }

    /// The columns on screen, left to right.
    pub fn shown_columns(&self) -> Vec<gitpoulpi_app::palette::vocab::log_table::LogColumn> {
        self.columns.order.shown()
    }

    /// The chosen authors' names, for the note and the tooltip.
    pub fn author_filter_names(&self) -> Vec<String> {
        chosen_names(&self.data.nodes, &self.authors)
    }

    /// The line the Log shows while the filter is on.
    pub fn author_filter_note(&self) -> Option<String> {
        self.author_filter_on()
            .then(|| note_text(&self.author_filter_names()))
    }

    /// Adds `key` to the chosen authors, or takes it out. Returns the status line.
    pub fn toggle_author(&mut self, key: &str, cx: &mut Context<Self>) -> String {
        if !self.authors.remove(key) {
            self.authors.insert(key.to_string());
        }
        save(&self.backend.repo_root(), &self.authors);
        self.recompute_matches(cx);
        status_text(self.authors.len())
    }

    /// Drops the whole filter. Returns the status line.
    pub fn clear_author_filter(&mut self, cx: &mut Context<Self>) -> String {
        if self.authors.is_empty() {
            return m::STATUS_NONE.get().to_string();
        }
        self.authors.clear();
        save(&self.backend.repo_root(), &self.authors);
        self.recompute_matches(cx);
        m::STATUS_CLEARED.get().to_string()
    }

    /// The rows of the author list: Clear, then every author with a mark on the chosen ones.
    fn author_rows(&self, me: WeakEntity<LogPanel>) -> Vec<(String, String, RunFn)> {
        let mut rows: Vec<(String, String, RunFn)> = Vec::new();
        let clear_me = me.clone();
        rows.push((
            // A cross, then the label (the terminal UI's Clear row).
            format!("\u{2715} {}", m::CLEAR.get()),
            String::new(),
            Rc::new(move |_, cx| {
                let _ = clear_me.update(cx, |this, cx| {
                    let text = this.clear_author_filter(cx);
                    this.say(text, cx);
                });
            }),
        ));
        for a in build_authors(&self.data.nodes, &self.authors) {
            // The terminal UI's row: the tick of a chosen author, the name, the email after it.
            let tick = if self.authors.contains(&a.key) {
                "\u{2713}"
            } else {
                " "
            };
            let label = if a.email.is_empty() {
                format!("{tick} {}", a.name)
            } else {
                format!("{tick} {}  {}", a.name, a.email)
            };
            let who = me.clone();
            let key = a.key.clone();
            rows.push((
                label,
                String::new(),
                Rc::new(move |window, cx| {
                    let _ = who.update(cx, |this, cx| {
                        let text = this.toggle_author(&key, cx);
                        this.say(text, cx);
                        // Several authors can be chosen: the list comes back.
                        this.open_author_filter(window, cx);
                    });
                }),
            ));
        }
        rows
    }

    /// Opens the list of authors: Enter on one adds or removes it, Clear drops the filter.
    pub fn open_author_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let provider: Provider = Rc::new(move |query, cx| {
            let rows: Vec<PickRow> = me
                .upgrade()
                .map(|panel| panel.read(cx).author_rows(me.clone()))
                .unwrap_or_default()
                .into_iter()
                .map(|(label, shortcut, run)| PickRow {
                    label: label.into(),
                    shortcut: shortcut.into(),
                    reason: None,
                    dim: false,
                    rule_above: false,
                    run,
                })
                .collect();
            crate::commands::palette::filtered(rows, query)
        });
        let texts = picker::Texts {
            title: Rc::new(|_, _| m::TITLE.get().to_string()),
            placeholder: m::PLACEHOLDER.get().into(),
            empty: m::EMPTY.get().into(),
        };
        window.defer(cx, move |window, cx| {
            picker::open(window, cx, texts, provider);
        });
    }

    /// The funnel in the Author header: filled while a filter is on.
    pub(super) fn funnel(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.author_filter_on();
        let (accent, muted, hover) = (skin.accent, skin.muted, skin.hover);
        // The terminal UI's tooltip: what the funnel does, or the chosen authors one per line.
        let tip = self.author_filter_tip();
        let funnel = div()
            .id("author-funnel")
            .debug_selector(|| "author-funnel".to_string())
            .ml_1()
            .px_1()
            .text_xs()
            .rounded(zpx(2.0))
            .cursor_pointer()
            .text_color(if on { accent } else { muted })
            .hover(move |d| d.bg(hover))
            .child(if on { FUNNEL_ACTIVE } else { FUNNEL })
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.open_author_filter(window, cx);
            }));
        super::tips::with_tip(funnel, tip)
    }

    /// The funnel's tooltip (the terminal UI's `tip_lines`): `Filter the Log by author` while no author is
    /// chosen, else `Author filter (2):` and the chosen names, one per line.
    pub fn author_filter_tip(&self) -> String {
        let names = self.author_filter_names();
        if names.is_empty() {
            return m::TIP_OFF.get().to_string();
        }
        let mut lines = vec![m::tip_on(names.len())];
        lines.extend(names.into_iter().map(|n| format!("  {n}")));
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::Oid;

    fn node(n: u8, name: &str, email: &str) -> CommitNode {
        CommitNode {
            id: Oid([n; 20]),
            parents: vec![],
            summary: format!("c{n}"),
            message: format!("c{n}"),
            author_name: name.into(),
            author_email: email.into(),
            timestamp: 0,
            refs: vec![],
        }
    }

    #[test]
    fn authors_are_keyed_by_email_else_name_and_ordered_by_commits() {
        let nodes = vec![
            node(1, "Ada", "ADA@example.org"),
            node(2, "Bob", ""),
            node(3, "Ada L.", "ada@example.org"),
        ];
        let list = build_authors(&nodes, &BTreeSet::new());
        assert_eq!(list[0].key, "ada@example.org");
        assert_eq!(list[0].commits, 2);
        assert_eq!(list[1].key, "bob");
    }

    #[test]
    fn a_chosen_author_with_no_loaded_commit_stays_in_the_list() {
        let chosen: BTreeSet<String> = ["gone@example.org".to_string()].into();
        let list = build_authors(&[node(1, "Ada", "ada@example.org")], &chosen);
        assert!(list
            .iter()
            .any(|a| a.key == "gone@example.org" && a.commits == 0));
    }

    #[test]
    fn the_note_names_the_first_author_and_counts_the_rest() {
        assert_eq!(note_text(&["Ada".into()]), m::note_one("Ada"));
        assert_eq!(
            note_text(&["Ada".into(), "Bob".into(), "Cy".into()]),
            m::note_many("Ada", 2)
        );
        assert!(note_text(&[]).is_empty());
    }
}
