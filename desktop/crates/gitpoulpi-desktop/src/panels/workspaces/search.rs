//! The workspace search (`Ctrl+Alt+F`, `Search: Workspace...`): a fuzzy finder over every repository of
//! the scope, the active workspace's else the open tabs, for repositories, branches, tags, worktrees,
//! stashes, commit messages and the pull requests and issues of the hosting caches. The terminal UI's
//! popup (`workspace_search`) over the shared pure half (`gitpoulpi_link::workspace_search`: the scope, the
//! kinds a query asks for, the merging and grouping of the answers).
//!
//! Matching is the shared controller's (`gitpoulpi_link::workspace_search::controller::WorkspaceSearch`): the
//! daemon's `Search` read, one per repository on the window's connection, sent 60 ms after the last
//! keystroke; a generation number tags every fan-out, so the answer of an older one is dropped. Repositories
//! and hosting kinds are matched in memory. This file is the paint and the keys. Enter hands the chosen result to the window
//! ([`SearchEvent::Go`]), which opens the repository's tab and shows the ref, stash or commit.
//!
//! Keyboard: type, Up / Down (Ctrl+J / Ctrl+K) move, Enter goes there, Alt+1 to Alt+8 toggle the kinds,
//! Alt+0 turns them all on, Escape and the close control close it.

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use crate::zoom::zpx;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{SearchKind, SearchTarget};
use gitpoulpi_hosting::cache_search::{self, CachedItems};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::workspace_search::controller::WorkspaceSearch;
use gitpoulpi_link::workspace_search::model::{self, Item, Row};
use gitpoulpi_link::workspace_search::scope::Scope;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity, Window,
};

use crate::daemon::Shared;
use crate::theme::Skin;

pub const CONTEXT: &str = "GpWsSearch";

/// How often the controller is ticked while a debounce, a request or a retry is out.
const PUMP_EVERY: Duration = Duration::from_millis(20);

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

pub struct SearchView {
    /// The shared controller: the debounce, the fan-out over the scope's repositories, the generation
    /// that drops stale answers, the retry of partial ones, the grouping of what came back.
    search: WorkspaceSearch,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    follow: bool,
    /// Ticks the controller while something is out (a debounce, a request, a retry); `None` when idle.
    pump: Option<Task<()>>,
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
        crate::hints::follow(
            &input,
            || msg::search::EMPTY_NOTHING_YET.get().to_string(),
            cx,
        );
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut SearchView, input, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    this.search.draft = input.read(cx).value().to_string();
                    this.edited(cx)
                }
                InputEvent::PressEnter { .. } => this.go(cx),
                _ => {}
            },
        )];
        let roots: Vec<PathBuf> = scope.repos.iter().map(|r| r.path.clone()).collect();
        // The hosting caches are read once, off the render thread, into the slot the controller reads.
        let caches = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&caches);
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
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(loaded);
            }
            let _ = this.update(cx, |t, cx| t.kick(cx));
        });
        let mut view = Self {
            search: WorkspaceSearch::with_parts(scope, backend.requester(), caches),
            input,
            scroll: ScrollHandle::new(),
            follow: false,
            pump: None,
            _loading: Some(loading),
            _subs: subs,
        };
        // The terminal UI's `WorkspaceSearch::open`: the empty query goes out at once (after the debounce),
        // so every kind's results are listed on opening, not only the repositories matched in memory.
        view.edited(cx);
        view
    }

    pub fn scope(&self) -> &Scope {
        self.search.scope()
    }

    pub fn items(&self) -> &[Item] {
        self.search.items()
    }

    pub fn rows(&self) -> &[Row] {
        self.search.rows()
    }

    pub fn query(&self) -> &str {
        &self.search.draft
    }

    /// Which kinds are searched, in [`gitpoulpi_link::workspace_search::model::ORDER`].
    pub fn chips(&self) -> [bool; 8] {
        self.search.chips
    }

    /// The fan-outs that went out (tests).
    pub fn dispatched(&self) -> u64 {
        self.search.generation()
    }

    /// The labels of the listed results, in order (tests).
    pub fn labels(&self) -> Vec<String> {
        self.search
            .items()
            .iter()
            .map(|i| i.label.clone())
            .collect()
    }

    pub fn selected_item(&self) -> Option<&Item> {
        self.search.selected_item()
    }

    /// The row the cursor is on (an index in [`Self::rows`]).
    pub fn selected(&self) -> usize {
        self.search.selected
    }

    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        // Typing reaches `edited` through the field's event; a program setting the text does it here.
        if self.search.draft != text {
            self.search.draft = text.to_string();
            self.edited(cx);
        }
    }

    /// Whether a fan-out is still waiting for answers.
    pub fn busy(&self) -> bool {
        self.search.busy()
    }

    // ---- changes ---------------------------------------------------------------------------------------

    /// The text changed: the controller recomputes what is local, asks the daemon again after the
    /// debounce and puts the highlight back on the first result.
    fn edited(&mut self, cx: &mut Context<Self>) {
        self.search.edited();
        self.follow = true;
        self.kick(cx);
        cx.notify();
    }

    pub fn toggle_chip(&mut self, slot: usize, cx: &mut Context<Self>) {
        self.search.toggle_chip(slot);
        self.follow = true;
        self.kick(cx);
        cx.notify();
    }

    pub fn reset_chips(&mut self, cx: &mut Context<Self>) {
        self.search.reset_chips();
        self.follow = true;
        self.kick(cx);
        cx.notify();
    }

    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = self.search.rows().len() as isize - 1;
        let to = (self.search.selected as isize + delta).clamp(0, last.max(0)) as usize;
        self.search.move_to(to);
        self.follow = true;
        cx.notify();
    }

    /// Makes sure the controller is ticked while it has something to wait for. Idle, nothing runs: no
    /// timer, no poll.
    fn kick(&mut self, cx: &mut Context<Self>) {
        if self.pump.is_some() {
            return;
        }
        self.pump = Some(cx.spawn(async move |this, cx| loop {
            let wait = this.update(cx, |t, cx| {
                t.search.tick(Instant::now());
                cx.notify();
                (t.search.animating() || t.search.next_deadline().is_some()).then_some(PUMP_EVERY)
            });
            match wait {
                Ok(Some(every)) => cx.background_executor().timer(every).await,
                Ok(None) => {
                    let _ = this.update(cx, |t, _| t.pump = None);
                    return;
                }
                Err(_) => return,
            }
        }));
    }

    /// Enter: show the highlighted result.
    pub fn go(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.search.selected_item().cloned() else {
            return;
        };
        let Some(repo) = self
            .search
            .scope()
            .repos
            .get(item.repo)
            .map(|r| r.path.clone())
        else {
            return;
        };
        cx.emit(SearchEvent::Go {
            target: item.target,
            repo,
        });
    }

    fn click(&mut self, row: usize, double: bool, cx: &mut Context<Self>) {
        if !self.search.is_heading(row) && row < self.search.rows().len() {
            self.search.selected = row;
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

/// The kind's glyph on its chip, the terminal UI's (`workspace_search::view::icon`, `theme::*_ICON`).
fn kind_icon(kind: SearchKind) -> &'static str {
    match kind {
        SearchKind::Repo => "\u{1F4C1}",        // file folder
        SearchKind::Branch => LOCAL_ICON,       // computer: a local branch
        SearchKind::Tag => "\u{1F516}",         // bookmark
        SearchKind::Worktree => "\u{1F33F}",    // herb
        SearchKind::Stash => "\u{1F4E6}",       // package
        SearchKind::Commit => "\u{25CF}",       // black circle
        SearchKind::PullRequest => "\u{1F500}", // shuffle arrows
        SearchKind::Issue => "\u{1F41B}",       // bug
    }
}

const LOCAL_ICON: &str = "\u{1F4BB}";
/// A remote-tracking branch's row: the terminal UI's globe.
const REMOTE_ICON: &str = "\u{1F310}";

/// A result row's glyph: the kind's, a remote branch's globe for a branch under `refs/remotes/` (the terminal
/// UI's `icon`).
pub fn item_icon(item: &Item) -> &'static str {
    match (&item.kind, &item.target) {
        (SearchKind::Branch, SearchTarget::Ref { name }) if name.starts_with("refs/remotes/") => {
            REMOTE_ICON
        }
        (kind, _) => kind_icon(*kind),
    }
}

/// The byte ranges of `label` the query matched (`positions` index its characters), merged into runs: the
/// terminal UI's `highlighted`, which paints them in the accent, bold. Nothing when lower-casing changes the
/// character count (the positions would not index the label).
pub fn match_ranges(label: &str, positions: &[u32]) -> Vec<std::ops::Range<usize>> {
    if label.to_lowercase().chars().count() != label.chars().count() {
        return Vec::new();
    }
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, (at, c)) in label.char_indices().enumerate() {
        if positions.binary_search(&(i as u32)).is_err() {
            continue;
        }
        let end = at + c.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == at => last.end = end,
            _ => out.push(at..end),
        }
    }
    out
}

/// How a kind chip is painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChipLook {
    pub fill: Option<gpui_kit::Hsla>,
    pub text: gpui_kit::Hsla,
    pub border: gpui_kit::Hsla,
}

/// A chip as the terminal UI paints it: a searched kind is filled with the accent (the text on it in
/// `on_accent`, bold), a kind turned off is plain muted text. Every kind starts searched; a chip is unticked
/// to leave its kind out.
pub fn chip_look(on: bool, skin: &Skin) -> ChipLook {
    if on {
        ChipLook {
            fill: Some(skin.accent),
            text: skin.on_accent,
            border: skin.accent,
        }
    } else {
        ChipLook {
            fill: None,
            text: skin.muted,
            border: skin.border,
        }
    }
}

impl Focusable for SearchView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        // The list takes what the popup's share of the window (`POPUP_H`) leaves under the title, the
        // field, the chips and the key lines.
        let list_h = (window.viewport_size().height * POPUP_H - zpx(LIST_CHROME)).max(zpx(280.0));
        let scope = self.search.scope();
        let title = match &scope.workspace {
            Some(name) => msg::search::title_workspace(name, scope.repos.len() as u64),
            None => msg::search::title_tabs(scope.repos.len() as u64),
        };
        let chips = h_flex()
            .gap_1()
            .flex_wrap()
            .children(model::ORDER.iter().enumerate().map(|(slot, kind)| {
                let (me, on) = (me.clone(), self.search.chips[slot]);
                let look = chip_look(on, &skin);
                let hover = skin.hover;
                div()
                    .id(("ws-search-chip", slot))
                    .debug_selector(move || format!("ws-search-chip-{slot}"))
                    .px_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    .border_1()
                    .border_color(look.border)
                    .when_some(look.fill, |d, fill| d.bg(fill))
                    .text_xs()
                    .text_color(look.text)
                    .when(on, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                    .cursor_pointer()
                    .when(!on, move |d| d.hover(move |d| d.bg(hover)))
                    .child(format!("{} {}", kind_icon(*kind), kind_label(*kind)))
                    .nav_spot()
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| this.toggle_chip(slot, cx));
                    })
            }));
        let mut list = v_flex();
        for (ix, row) in self.search.rows().iter().enumerate() {
            match *row {
                Row::Heading(kind, count) => {
                    // The terminal UI's heading: the kind bold in the accent, its count plain and dim.
                    list = list.child(
                        h_flex()
                            .px_3()
                            .gap_1()
                            .h(zpx(24.0))
                            .items_center()
                            .text_xs()
                            .child(
                                crate::weight::set(div(), format!("ws-search-heading-{ix}"), true)
                                    .text_color(skin.accent)
                                    .child(kind_label(kind)),
                            )
                            .child(div().text_color(skin.muted).child(format!("({count})"))),
                    );
                }
                Row::Item(i) => {
                    let item = &self.search.items()[i];
                    let repo = self
                        .search
                        .scope()
                        .repos
                        .get(item.repo)
                        .map(|r| r.name.clone())
                        .unwrap_or_default();
                    let (sel, hover) = (skin.selection, skin.hover);
                    let me = me.clone();
                    let selected = ix == self.search.selected;
                    // The matched characters in the accent, bold (the terminal UI's `highlighted`).
                    let hi = gpui_kit::HighlightStyle {
                        color: Some(skin.accent),
                        font_weight: Some(gpui_kit::FontWeight::BOLD),
                        ..Default::default()
                    };
                    let label = gpui_kit::StyledText::new(SharedString::from(item.label.clone()))
                        .with_highlights(
                            match_ranges(&item.label, &item.positions)
                                .into_iter()
                                .map(|r| (r, hi)),
                        );
                    list = list.child(
                        h_flex()
                            .id(("ws-search-row", ix))
                            .h(zpx(26.0))
                            .px_3()
                            .gap_3()
                            .items_center()
                            .text_sm()
                            .cursor_pointer()
                            .when(selected, |d| d.bg(sel))
                            .hover(move |d| d.bg(hover))
                            // The selected row's label is bold (the terminal UI's highlight).
                            .child(
                                div()
                                    .debug_selector(move || format!("ws-search-icon-{ix}"))
                                    .flex_none()
                                    .child(item_icon(item)),
                            )
                            .child(
                                crate::weight::set(
                                    div(),
                                    format!("ws-search-label-{ix}"),
                                    selected,
                                )
                                .min_w_0()
                                .truncate()
                                .child(label),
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
                                    // The repository in the accent, as the terminal UI's chip.
                                    .text_color(skin.accent)
                                    .child(repo),
                            )
                            .nav_spot_row("ws-search-rows")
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
            self.scroll.scroll_to_item(self.search.selected);
        }
        let empty = if self.search.scope().repos.is_empty() {
            Some(msg::search::EMPTY_NO_REPOSITORIES.get())
        } else if self.search.items().is_empty() && self.busy() {
            Some(msg::search::EMPTY_SEARCHING.get())
        } else if self.search.items().is_empty() && self.search.draft.trim().is_empty() {
            Some(msg::search::EMPTY_NOTHING_YET.get())
        } else if self.search.items().is_empty() {
            Some(msg::search::EMPTY_NO_MATCH.get())
        } else {
            None
        };
        v_flex()
            .key_context(CONTEXT)
            .w_full()
            .fills_frame()
            .p_3()
            .gap_2()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .child(Input::new(&self.input).cleanable(true))
                    .nav_spot(),
            )
            .child(chips)
            .child(
                div()
                    .id("ws-search-list")
                    .debug_selector(|| "ws-search-list".into())
                    .frame_body(list_h)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(3.0))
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

/// The popup's share of the window, the terminal UI's `centered_rect(86, 72, ..)`.
const POPUP_W: f32 = 0.86;
const POPUP_H: f32 = 0.72;
/// The popup's height around its list: padding, title, field, chips, the key lines and the gaps.
const LIST_CHROME: f32 = 200.0;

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
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        // The terminal UI's popup: wide and tall over the window's centre (`workspace_search::view`).
        let room = window.viewport_size();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(room.width * POPUP_W)
            .centered()
            .p_0()
            .framed(
                crate::movable::Frame::resizable("workspace_search", 50, 12).centered(),
                view.clone(),
                window,
                cx,
            )
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}
