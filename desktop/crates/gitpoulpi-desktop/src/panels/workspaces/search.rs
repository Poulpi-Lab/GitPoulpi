//! The workspace search (`Ctrl+Alt+F`, `Search: Workspace...`): a fuzzy finder over every repository of
//! the scope, the active workspace's else the open tabs, for repositories, branches, tags, worktrees,
//! stashes, commit messages and the pull requests and issues of the hosting caches. The terminal UI's
//! popup (`workspace_search`) over the shared pure half (`gitpoulpi_link::workspace_search`: the scope, the
//! kinds a query asks for, the merging and grouping of the answers).
//!
//! Matching is the daemon's `Search` read, one per repository on the window's connection, sent 60 ms after
//! the last keystroke; a generation number tags every fan-out, so the answer of an older one is dropped.
//! Repositories and hosting kinds are matched here, in memory. Enter hands the chosen result to the window
//! ([`SearchEvent::Go`]), which opens the repository's tab and shows the ref, stash or commit.
//!
//! Keyboard: type, Up / Down (Ctrl+J / Ctrl+K) move, Enter goes there, Alt+1 to Alt+8 toggle the kinds,
//! Alt+0 turns them all on, Escape and the close control close it.

use std::path::PathBuf;
use std::time::Duration;

use gitpoulpi_core::domain::{
    parse_query, OperationKind, SearchHits, SearchKind, SearchRequest, SearchTarget,
};
use gitpoulpi_hosting::cache_search::{self, CachedItems};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::workspace_search::model::{self, Item, Row};
use gitpoulpi_link::workspace_search::scope::Scope;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity, Window,
};

use crate::daemon::Shared;
use crate::theme::Skin;

pub const CONTEXT: &str = "GpWsSearch";

/// How long after the last keystroke the fan-out goes out.
pub const DEBOUNCE: Duration = Duration::from_millis(60);
/// A `partial` answer (a commit index still building) is asked again after this long, doubling up to
/// the cap, and at most [`RETRY_MAX`] times for one query.
const RETRY_FIRST: Duration = Duration::from_millis(300);
const RETRY_CAP: Duration = Duration::from_secs(2);
const RETRY_MAX: u32 = 12;
/// Hits asked of each repository.
const ASK_LIMIT: usize = 40;

struct Active(WeakEntity<SearchView>);
impl Global for Active {}

/// The search that has the keyboard, if one is open (tests drive it).
pub fn current(cx: &App) -> Option<Entity<SearchView>> {
    cx.try_global::<Active>().and_then(|a| a.0.upgrade())
}

/// Moves the highlight or toggles a kind for a key typed while the search is open (the text field would
/// take Up and Down for itself). `true` when the key was taken.
pub fn navigate(key: &str, ctrl: bool, alt: bool, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    match (key, ctrl, alt) {
        ("up", false, false) | ("k", true, false) => view.update(cx, |v, cx| v.step(-1, cx)),
        ("down", false, false) | ("j", true, false) => view.update(cx, |v, cx| v.step(1, cx)),
        ("pageup", false, false) => view.update(cx, |v, cx| v.step(-8, cx)),
        ("pagedown", false, false) => view.update(cx, |v, cx| v.step(8, cx)),
        ("0", false, true) => view.update(cx, |v, cx| v.reset_chips(cx)),
        (digit, false, true) if digit.len() == 1 && ("1"..="8").contains(&digit) => {
            let slot = digit.parse::<usize>().unwrap_or(1) - 1;
            view.update(cx, |v, cx| v.toggle_chip(slot, cx))
        }
        _ => return false,
    }
    true
}

/// What the search asks the window to do.
#[derive(Debug, Clone)]
pub enum SearchEvent {
    /// Show this result: its repository's tab, and the ref, stash or commit in it.
    Go { target: SearchTarget, repo: PathBuf },
}

impl EventEmitter<SearchEvent> for SearchView {}

/// One repository's last answer.
#[derive(Debug, Clone, Default)]
struct Answer {
    hits: Vec<gitpoulpi_core::domain::SearchHit>,
    partial: bool,
}

struct Pending {
    generation: u64,
    repo: usize,
    reply: gitpoulpi_link::Reply<SearchHits>,
}

pub struct SearchView {
    backend: Shared,
    scope: Scope,
    input: Entity<InputState>,
    /// What the field holds.
    text: String,
    /// Which kinds are searched, in [`model::ORDER`].
    pub chips: [bool; 8],
    answers: Vec<Option<Answer>>,
    loaded_caches: Vec<CachedItems>,
    items: Vec<Item>,
    rows: Vec<Row>,
    pub selected: usize,
    generation: u64,
    pending: Vec<Pending>,
    retries: u32,
    /// The fan-outs that went out (tests).
    pub dispatched: u64,
    scroll: ScrollHandle,
    follow: bool,
    debounce: Option<Task<()>>,
    collect: Option<Task<()>>,
    _loading: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl SearchView {
    fn new(
        backend: Shared,
        scope: Scope,
        state_dir: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(msg::search::EMPTY_NOTHING_YET.get())
        });
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut SearchView, input, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    this.text = input.read(cx).value().to_string();
                    this.edited(cx)
                }
                InputEvent::PressEnter { .. } => this.go(cx),
                _ => {}
            },
        )];
        let n = scope.repos.len();
        let roots: Vec<PathBuf> = scope.repos.iter().map(|r| r.path.clone()).collect();
        // The hosting caches are read once, off the render thread.
        let loading = cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    roots
                        .iter()
                        .map(|root| {
                            cache_search::load(
                                &gitpoulpi_session::RepoState::hosting_cache_path_for(
                                    root, &state_dir,
                                ),
                            )
                        })
                        .collect::<Vec<CachedItems>>()
                })
                .await;
            let _ = this.update(cx, |t, cx| {
                t.loaded_caches = loaded;
                t.rebuild(true);
                cx.notify();
            });
        });
        let mut this = Self {
            backend,
            scope,
            input,
            text: String::new(),
            chips: [true; 8],
            answers: vec![None; n],
            loaded_caches: Vec::new(),
            items: Vec::new(),
            rows: Vec::new(),
            selected: 0,
            generation: 0,
            pending: Vec::new(),
            retries: 0,
            dispatched: 0,
            scroll: ScrollHandle::new(),
            follow: false,
            debounce: None,
            collect: None,
            _loading: Some(loading),
            _subs: subs,
        };
        this.rebuild(false);
        this
    }

    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn query(&self) -> &str {
        &self.text
    }

    /// The labels of the listed results, in order (tests).
    pub fn labels(&self) -> Vec<String> {
        self.items.iter().map(|i| i.label.clone()).collect()
    }

    pub fn selected_item(&self) -> Option<&Item> {
        match self.rows.get(self.selected)? {
            Row::Item(i) => self.items.get(*i),
            Row::Heading(..) => None,
        }
    }

    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        // Typing reaches `edited` through the field's event; a program setting the text does it here.
        if self.text != text {
            self.text = text.to_string();
            self.edited(cx);
        }
    }

    /// Whether a fan-out is still waiting for answers.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    // ---- changes ---------------------------------------------------------------------------------------

    /// The text changed: the list is recomputed for what is local, the daemon is asked again after the
    /// debounce, the highlight goes back to the first result.
    fn edited(&mut self, cx: &mut Context<Self>) {
        self.retries = 0;
        self.rebuild(false);
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |t, cx| t.dispatch(cx));
        }));
        cx.notify();
    }

    pub fn toggle_chip(&mut self, slot: usize, cx: &mut Context<Self>) {
        if let Some(chip) = self.chips.get_mut(slot) {
            *chip = !*chip;
            self.edited(cx);
        }
    }

    pub fn reset_chips(&mut self, cx: &mut Context<Self>) {
        self.chips = [true; 8];
        self.edited(cx);
    }

    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = self.rows.len() as isize - 1;
        let to = (self.selected as isize + delta).clamp(0, last.max(0)) as usize;
        self.selected = model::skip_headings(&self.rows, self.selected, to);
        self.follow = true;
        cx.notify();
    }

    /// Rebuilds items and rows from what is known now; `keep` leaves the highlight on the same result.
    fn rebuild(&mut self, keep: bool) {
        let parsed = parse_query(&self.text);
        let kinds = model::effective_kinds(&self.text, &self.chips);
        let wants = |k: SearchKind| kinds.contains(&k);
        let mut items: Vec<Item> = Vec::new();
        if wants(SearchKind::Repo) {
            items.extend(model::repo_items(&self.scope, &parsed.text));
        }
        for (repo, answer) in self.answers.iter().enumerate() {
            let Some(answer) = answer else { continue };
            items.extend(
                answer
                    .hits
                    .iter()
                    .filter(|h| wants(h.kind))
                    .cloned()
                    .map(|h| Item::from_hit(h, repo)),
            );
        }
        let hosting: Vec<SearchKind> = kinds.iter().copied().filter(|k| k.is_hosting()).collect();
        if !hosting.is_empty() {
            items.extend(model::hosting_items(
                &self.loaded_caches,
                &hosting,
                &parsed.text,
            ));
        }
        let before = keep.then(|| self.selected_item().cloned()).flatten();
        let (items, rows) = model::group(items);
        self.items = items;
        self.rows = rows;
        self.selected = before
            .and_then(|b| {
                self.rows.iter().position(|r| match r {
                    Row::Item(i) => self.items[*i].same_as(&b),
                    Row::Heading(..) => false,
                })
            })
            .or_else(|| model::first_item_row(&self.rows))
            .unwrap_or(0);
        self.follow = true;
    }

    // ---- the fan-out -------------------------------------------------------------------------------------

    /// Asks every repository of the scope for the current query: a new generation, so whatever is still
    /// on its way is stale.
    fn dispatch(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.pending.clear();
        let git: Vec<SearchKind> = model::effective_kinds(&self.text, &self.chips)
            .into_iter()
            .filter(|k| !k.is_hosting() && *k != SearchKind::Repo)
            .collect();
        if git.is_empty() {
            // Nothing a daemon answers: what it said before no longer applies.
            self.answers.iter_mut().for_each(|a| *a = None);
            self.rebuild(true);
            return cx.notify();
        }
        let args = serde_json::json!(SearchRequest {
            query: self.text.clone(),
            kinds: git,
            limit: ASK_LIMIT,
            wait: false,
        });
        let requester = self.backend.requester();
        for (i, repo) in self.scope.repos.iter().enumerate() {
            let reply = requester.call_in::<SearchHits>(
                Some(repo.repo.clone()),
                OperationKind::Search,
                args.clone(),
            );
            self.pending.push(Pending {
                generation: self.generation,
                repo: i,
                reply,
            });
        }
        self.dispatched += 1;
        self.watch(cx);
        cx.notify();
    }

    /// Collects the answers as the link wakes the window, until the fan-out has none left to wait for.
    fn watch(&mut self, cx: &mut Context<Self>) {
        let notifier = self.backend.notifier().clone();
        let mut seen = notifier.epoch();
        self.collect = Some(cx.spawn(async move |this, cx| loop {
            let more = this
                .update(cx, |t, cx| t.collect_answers(cx))
                .unwrap_or(false);
            if !more {
                break;
            }
            notifier.changed(&mut seen).await;
        }));
    }

    /// Takes the answers that have arrived; `true` while some are still on their way.
    fn collect_answers(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        let mut still = Vec::new();
        for p in std::mem::take(&mut self.pending) {
            match p.reply.take() {
                Some(result) => {
                    changed |=
                        self.apply_answer(p.generation, p.repo, result.map_err(|e| e.to_string()));
                }
                None => still.push(p),
            }
        }
        self.pending = still;
        if changed {
            self.rebuild(true);
            cx.notify();
        }
        if self.pending.is_empty() {
            self.retry_partial(cx);
            return false;
        }
        true
    }

    /// Takes one repository's answer for `generation`; an older generation is dropped.
    pub fn apply_answer(
        &mut self,
        generation: u64,
        repo: usize,
        answer: Result<SearchHits, String>,
    ) -> bool {
        if generation != self.generation || repo >= self.answers.len() {
            return false;
        }
        self.answers[repo] = Some(match answer {
            Ok(found) => Answer {
                hits: found.hits,
                partial: found.partial,
            },
            // A repository that cannot answer (gone, locked) lists nothing.
            Err(_) => Answer::default(),
        });
        true
    }

    /// A `partial` answer (a commit index still building) is asked again, with a growing delay.
    fn retry_partial(&mut self, cx: &mut Context<Self>) {
        let partial = self.answers.iter().flatten().any(|a| a.partial);
        if !partial || self.retries >= RETRY_MAX {
            return;
        }
        let wait = (RETRY_FIRST * 2u32.saturating_pow(self.retries)).min(RETRY_CAP);
        self.retries += 1;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |t, cx| t.dispatch(cx));
        }));
    }

    /// Enter: show the highlighted result.
    pub fn go(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let Some(repo) = self.scope.repos.get(item.repo).map(|r| r.path.clone()) else {
            return;
        };
        cx.emit(SearchEvent::Go {
            target: item.target,
            repo,
        });
    }

    fn click(&mut self, row: usize, double: bool, cx: &mut Context<Self>) {
        if matches!(self.rows.get(row), Some(Row::Item(_))) {
            self.selected = row;
            cx.notify();
            if double {
                self.go(cx);
            }
        }
    }
}

fn kind_label(kind: SearchKind) -> &'static str {
    match kind {
        SearchKind::Repo => msg::search::KIND_REPO.get(),
        SearchKind::Branch => msg::search::KIND_BRANCH.get(),
        SearchKind::Tag => msg::search::KIND_TAG.get(),
        SearchKind::Worktree => msg::search::KIND_WORKTREE.get(),
        SearchKind::Stash => msg::search::KIND_STASH.get(),
        SearchKind::Commit => msg::search::KIND_COMMIT.get(),
        SearchKind::PullRequest => msg::search::KIND_PULL_REQUEST.get(),
        SearchKind::Issue => msg::search::KIND_ISSUE.get(),
    }
}

impl Focusable for SearchView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for SearchView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let title = match &self.scope.workspace {
            Some(name) => msg::search::title_workspace(name, self.scope.repos.len() as u64),
            None => msg::search::title_tabs(self.scope.repos.len() as u64),
        };
        let chips = h_flex()
            .gap_1()
            .flex_wrap()
            .children(model::ORDER.iter().enumerate().map(|(slot, kind)| {
                let (me, on) = (me.clone(), self.chips[slot]);
                let (border, accent, muted, hover) =
                    (skin.border, skin.accent, skin.muted, skin.hover);
                div()
                    .id(("ws-search-chip", slot))
                    .px_2()
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(if on { accent } else { border })
                    .text_xs()
                    .text_color(if on { accent } else { muted })
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(format!("{} {}", slot + 1, kind_label(*kind)))
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| this.toggle_chip(slot, cx));
                    })
            }));
        let mut list = v_flex();
        for (ix, row) in self.rows.iter().enumerate() {
            match *row {
                Row::Heading(kind, count) => {
                    list = list.child(
                        div()
                            .px_3()
                            .h(px(24.0))
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(skin.muted)
                            .child(format!("{} ({count})", kind_label(kind))),
                    );
                }
                Row::Item(i) => {
                    let item = &self.items[i];
                    let repo = self
                        .scope
                        .repos
                        .get(item.repo)
                        .map(|r| r.name.clone())
                        .unwrap_or_default();
                    let (sel, hover) = (skin.selection, skin.hover);
                    let me = me.clone();
                    list = list.child(
                        h_flex()
                            .id(("ws-search-row", ix))
                            .h(px(26.0))
                            .px_3()
                            .gap_3()
                            .items_center()
                            .text_sm()
                            .cursor_pointer()
                            .when(ix == self.selected, |d| d.bg(sel))
                            .hover(move |d| d.bg(hover))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .child(SharedString::from(item.label.clone())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .child(SharedString::from(item.detail.clone())),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .child(repo),
                            )
                            .on_click(move |ev, _, cx| {
                                let double = ev.click_count() >= 2;
                                let _ = me.update(cx, |this, cx| this.click(ix, double, cx));
                            }),
                    );
                }
            }
        }
        if self.follow {
            self.follow = false;
            self.scroll.scroll_to_item(self.selected);
        }
        let empty = if self.scope.repos.is_empty() {
            Some(msg::search::EMPTY_NO_REPOSITORIES.get())
        } else if self.items.is_empty() && self.busy() {
            Some(msg::search::EMPTY_SEARCHING.get())
        } else if self.items.is_empty() && self.text.trim().is_empty() {
            Some(msg::search::EMPTY_NOTHING_YET.get())
        } else if self.items.is_empty() {
            Some(msg::search::EMPTY_NO_MATCH.get())
        } else {
            None
        };
        v_flex()
            .key_context(CONTEXT)
            .w_full()
            .p_3()
            .gap_2()
            .child(
                div()
                    .pr(px(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(Input::new(&self.input).cleanable(true))
            .child(chips)
            .child(
                div()
                    .id("ws-search-list")
                    .h(px(280.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_1()
                    .border_color(skin.border)
                    .rounded(px(3.0))
                    .child(list)
                    .when_some(empty, |d, text| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_sm()
                                .text_color(skin.muted)
                                .child(text),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(msg::search::HINT.get())),
            )
    }
}

/// Opens the search over `scope`. Enter, a double click: the window shows the result.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    scope: Scope,
    state_dir: String,
) -> Entity<SearchView> {
    let view = cx.new(|cx| SearchView::new(backend, scope, state_dir, window, cx));
    cx.set_global(Active(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(px(680.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}
