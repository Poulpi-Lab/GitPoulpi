//! The Log's author filter (`Shift+A`, the funnel in the Author header): not a second mechanism, it feeds the
//! same match set the find bar paints, so the commits of the chosen authors are the hits and every other
//! row dims; a text search open at the same time narrows the hits further. Nothing is removed from the
//! graph and nothing is fetched: the authors are those of the commits the Log holds.
//!
//! The choice is per repository and kept in its state file (`log_author_filter`, the terminal UI's own
//! list), so it survives a restart and both frontends agree.

use crate::zoom::zpx;
use gpui_kit::{px, Hsla};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use gitpoulpi_core::domain::CommitNode;
use gitpoulpi_i18n::msg::author_filter as m;
use gitpoulpi_session::RepoState;
use gpui_kit::{
    div, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::LogPanel;
use crate::commands::picker::{self, PickRow, Provider, RunFn};
use crate::theme::Skin;

/// The funnel of the Author header, as fractions of its square: a wide rim, the cone, the spout. The
/// terminal UI can only print a triangle (`\u{25BD}` / `\u{25BC}`); here it is drawn as a real funnel,
/// so it never reads as a sort arrow. Outline: no filter; filled: active, as the terminal glyphs.
const FUNNEL: [(f32, f32); 6] = [
    (0.06, 0.14),
    (0.94, 0.14),
    (0.59, 0.54),
    (0.59, 0.80),
    (0.41, 0.92),
    (0.41, 0.54),
];
/// The funnel's side, before the zoom.
const FUNNEL_SIDE: f32 = 10.0;

/// A painted funnel: `(filled, the outline's points relative to its square, the side)`.
#[cfg(test)]
type Painted = (bool, Vec<(f32, f32)>, f32);

#[cfg(test)]
thread_local! {
    /// The funnels painted, for the tests.
    static PAINTED: std::cell::RefCell<Vec<Painted>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The funnel icon: [`FUNNEL`] stroked (no filter) or filled (`on`) in `color`.
fn funnel_icon(on: bool, color: Hsla) -> impl IntoElement {
    let side = zpx(FUNNEL_SIDE);
    gpui_kit::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let s = bounds.size.width.min(bounds.size.height).as_f32();
            let at = |(x, y): (f32, f32)| bounds.origin + gpui_kit::point(px(x * s), px(y * s));
            let mut b = if on {
                gpui_kit::PathBuilder::fill()
            } else {
                gpui_kit::PathBuilder::stroke(px((s * 0.1).max(1.0)))
            };
            b.move_to(at(FUNNEL[0]));
            for p in &FUNNEL[1..] {
                b.line_to(at(*p));
            }
            b.close();
            #[cfg(test)]
            PAINTED.with(|v| {
                v.borrow_mut().push((
                    on,
                    FUNNEL
                        .iter()
                        .map(|p| {
                            let q = at(*p) - bounds.origin;
                            (q.x.as_f32(), q.y.as_f32())
                        })
                        .collect(),
                    s,
                ))
            });
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(side)
}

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
            m::CLEAR.get().to_string(),
            String::new(),
            Rc::new(move |_, cx| {
                let _ = clear_me.update(cx, |this, cx| {
                    let text = this.clear_author_filter(cx);
                    this.say(text, cx);
                });
            }),
        ));
        for a in build_authors(&self.data.nodes, &self.authors) {
            let mark = if self.authors.contains(&a.key) {
                "*"
            } else {
                ""
            };
            let label = if a.email.is_empty() {
                a.name.clone()
            } else {
                format!("{} <{}>", a.name, a.email)
            };
            let who = me.clone();
            let key = a.key.clone();
            rows.push((
                label,
                format!("{mark} {}", a.commits).trim().to_string(),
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
            title: Rc::new(|shown, total| format!("{} ({shown}/{total})", m::TITLE.get())),
            placeholder: m::PLACEHOLDER.get().into(),
            empty: m::EMPTY.get().into(),
        };
        window.defer(cx, move |window, cx| {
            picker::open(window, cx, texts, provider);
        });
    }

    /// The funnel in the Author header: filled while a filter is on.
    pub(super) fn funnel(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = (skin.accent, skin.muted, skin.hover);
        funnel_button(self.author_filter_on(), colors)
            // The press stays on the funnel: the header around it would take it as the start of a column
            // carry (and its click as picking the column). The funnel's own click still fires: gpui
            // records the pending click before the element's mouse-down listeners run.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.open_author_filter(window, cx);
            }))
    }
}

/// The Author header's filter button: the funnel, in `accent` while a filter is on, else `muted`.
fn funnel_button(
    on: bool,
    (accent, muted, hover): (Hsla, Hsla, Hsla),
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id("author-funnel")
        .debug_selector(|| "author-funnel".into())
        .ml_1()
        .px_1()
        .py(zpx(2.0))
        .flex()
        .items_center()
        .rounded(zpx(2.0))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(funnel_icon(on, if on { accent } else { muted }))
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

    /// The Author header's filter is a funnel (rim, cone and spout: six points, a spout with two
    /// parallel sides), never the triangle a sort arrow is drawn with; outline when off, filled when on.
    #[gpui_kit::test]
    fn the_filter_icon_is_a_funnel_not_a_triangle(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{div, ParentElement as _, Styled as _};
        struct Header;
        impl gpui_kit::Render for Header {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let c = Hsla::default();
                div()
                    .flex()
                    .child(funnel_button(false, (c, c, c)))
                    .child(funnel_button(true, (c, c, c)))
            }
        }
        PAINTED.with(|v| v.borrow_mut().clear());
        let _ = cx.add_window_view(|_, _| Header);
        let painted = PAINTED.with(|v| v.borrow().clone());
        assert_eq!(
            painted.iter().map(|p| p.0).collect::<Vec<_>>(),
            [false, true],
            "outline, then filled"
        );
        for (_, pts, s) in &painted {
            assert_eq!(*s, FUNNEL_SIDE);
            assert_eq!(pts.len(), 6, "a triangle has three corners: {pts:?}");
            let top = pts[1].0 - pts[0].0;
            let spout = pts[3].0 - pts[5].0;
            assert!(top > 0.8 * s, "a wide rim: {top}");
            assert!(
                spout > 0.1 * s && spout < 0.3 * top,
                "a narrow spout: {spout}"
            );
            // The spout's sides are vertical and have length: a stem, not a point.
            assert_eq!(pts[2].0, pts[3].0);
            assert_eq!(pts[4].0, pts[5].0);
            assert!(pts[3].1 - pts[2].1 > 0.2 * s && pts[4].1 - pts[5].1 > 0.2 * s);
        }
    }
}
