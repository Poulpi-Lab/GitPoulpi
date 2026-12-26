//! Fetching the Log: the first page with refs, stashes and working changes, then further pages as the
//! list is scrolled. When to ask, how much and what to do with the answer is the shared
//! `LazyLog`; the graph layout is computed on a background thread, and a page only continues it
//! (`GraphLayout::relaid`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use gitpoulpi_app::graph::{lookahead_rows, refs_key, CommitTotal};
use gitpoulpi_core::domain::{CommitNode, Ref, Stash};
use gpui_kit::{AppContext as _, Context, Task};

use super::data::{compute_layout, continue_layout, shown_nodes, LogData};
use super::{load_settings, LogEvent, LogPanel, Summary};
use crate::daemon::Walk;
use crate::prefs::PrefsStore;

/// A count in flight: the answer lands in `reply`, dropping this cancels it.
pub struct PendingCount {
    reply: Arc<Mutex<Option<Option<u64>>>>,
    _task: Task<()>,
}

/// How many loads reached the Log, by how they were read: a guard against the same data being rebuilt
/// over and over (each is a full graph layout), counted, never timed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadCounts {
    /// Loads taken from the link's first refresh.
    pub from_first_refresh: u64,
    /// Loads the panel read itself (`reload`).
    pub own_reads: u64,
}

impl LogPanel {
    /// The loads that reached the panel so far, by how they were read.
    pub fn load_counts(&self) -> LoadCounts {
        self.counts
    }
}

/// What a load hands the panel once its graph is laid out.
struct Landed {
    generation: u64,
    ms: u128,
    real: Arc<Vec<Ref>>,
    merge_names: Arc<gitpoulpi_app::graph::ghost_ref::MergeNames>,
    remotes: Vec<gitpoulpi_core::domain::Remote>,
    held: Arc<Vec<CommitNode>>,
    shown: Arc<Vec<CommitNode>>,
    refs: Arc<Vec<Ref>>,
    stashes: Arc<Vec<Stash>>,
    status: Vec<gitpoulpi_core::domain::StatusEntry>,
    walk: Option<Walk>,
    head: Option<gitpoulpi_core::domain::Oid>,
    layout: crate::graph::GraphLayout,
    asked: usize,
    error: Option<String>,
    /// `held` is the link's provisional first page (`FirstLoad::provisional`): not the exact order, and
    /// no later page is asked for until the exact one replaces it.
    provisional: bool,
}

/// The parts of the link's first refresh the Log is made of (`Workspace` takes them out of the outcome).
pub struct FirstLoad {
    /// Each part is `None` when its read failed.
    pub log: Option<gitpoulpi_core::domain::CommitGraph>,
    pub log_limit: usize,
    pub refs: Option<Vec<Ref>>,
    pub merge_names: Arc<gitpoulpi_app::graph::ghost_ref::MergeNames>,
    pub stashes: Option<Vec<Stash>>,
    pub status: Option<gitpoulpi_core::domain::WorkingTree>,
    pub remotes: Option<Vec<gitpoulpi_core::domain::Remote>>,
    /// `log` is the provisional first page (`RefreshOutcome::log_provisional`).
    pub provisional: bool,
}

/// The commit total of the status line (`CommitTotal` decides when to count and what to show).
pub type CommitCount = CommitTotal<PendingCount>;

impl LogPanel {
    /// Loads (or reloads) the current repository from the top.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let started = Instant::now();
        self.counts.own_reads += 1;
        self.take_stored_widths(cx);
        let (settings, method) = load_settings(cx);
        self.lazy.apply_settings(settings);
        self.count_method = method;
        self.generation += 1;
        let generation = self.generation;
        self.reloading = true;
        self._page = None;
        let backend = self.backend.clone();
        let refs = backend.refs();
        // The `HEAD` reflog's merge entries name the branch of a merge whose subject does not (the ghost
        // refs of deleted branches): read with the refs, as the terminal UI's refresh reads them.
        let reflog = backend.reflog_page(
            "HEAD",
            0,
            gitpoulpi_app::graph::ghost_ref::REFLOG_MERGE_LIMIT,
        );
        let stashes = backend.stashes();
        let status = backend.status();
        let head = backend.head();
        let remotes = backend.remotes();
        // Sent with the others, not after them: the commits are what the graph waits for, and the status
        // walk (the slowest of the rest on a big working tree) must not delay their request.
        let history = backend.history_refresh(self.filter.clone(), self.lazy.refresh_depth());
        let integrations = PrefsStore::get(cx).common().integrations.clone();
        let pictures = self.pictures.clone();
        let solo = self.solo.clone();
        let hidden = self.hidden.clone();
        let depth = self.lazy.refresh_depth();
        let palette_len = Self::palette_len(cx);
        let show_stashes = gitpoulpi_app::graph::stash_rows_shown(
            PrefsStore::get(cx).ui().graph_show_stashes,
            &solo,
        );
        self._load = Some(cx.spawn(async move |this, cx| {
            let real: Arc<Vec<Ref>> = Arc::new(refs.await.unwrap_or_default());
            // An unreadable reflog (none yet, an unborn branch) names nothing.
            let merge_names = Arc::new(
                reflog
                    .await
                    .map(|page| gitpoulpi_app::graph::ghost_ref::reflog_merge_names(&page.entries))
                    .unwrap_or_default(),
            );
            // The ref actions shown in advance (`general.optimistic_display`) are drawn as if done.
            let refs: Vec<Ref> = crate::pending_refs::shown(&backend, &real);
            let stashes: Vec<Stash> = stashes.await.unwrap_or_default();
            let status = match status.await {
                Ok(tree) => {
                    // Who the repository signs in as: the Push dropdown's line and the Activity Log's.
                    backend
                        .host()
                        .note_identity(&backend.repo_root(), tree.repo_auth.as_ref());
                    tree.files
                }
                Err(_) => Vec::new(),
            };
            let head = head.await.ok();
            // Where the authors' pictures may be asked of a code host.
            let remotes: Vec<gitpoulpi_core::domain::Remote> = remotes.await.unwrap_or_default();
            pictures.set_remotes(&remotes, &integrations);
            let refresh = history.await;
            let (held, asked, walk, error) = match refresh {
                Ok(r) => (r.nodes, r.asked, Some(r.walk), None),
                Err(e) => (Vec::new(), depth, None, Some(e)),
            };
            let dirty = !status.is_empty();
            let (held, refs, stashes) = (Arc::new(held), Arc::new(refs), Arc::new(stashes));
            let shown = shown_nodes(&held, &refs, &solo);
            // The graph is laid out with the refs it draws (the terminal UI's `refs_for_pills`).
            let refs_bg = Arc::new(super::data::pill_refs(&refs, &hidden, &solo));
            let (shown_bg, stashes_bg) = (shown.clone(), stashes.clone());
            let layout = cx
                .background_spawn(async move {
                    compute_layout(
                        &shown_bg,
                        &refs_bg,
                        if show_stashes { &stashes_bg } else { &[] },
                        dirty,
                        head,
                        palette_len,
                    )
                })
                .await;
            let landed = Landed {
                generation,
                ms: started.elapsed().as_millis(),
                real,
                merge_names,
                remotes,
                held,
                shown,
                refs,
                stashes,
                status,
                walk,
                head,
                layout,
                asked,
                error,
                provisional: false,
            };
            let _ = this.update(cx, |this, cx| this.land(landed, cx));
        }));
    }

    /// Takes the first load from the link's first refresh instead of asking the daemon again: the refresh
    /// carries the commits, refs, stashes, status and remotes the Log is made of (the terminal UI draws
    /// from it too). `false` when it cannot stand in for the Log's own read (the walk leaves out refs, the
    /// depth differs, a part failed, no ref says where HEAD is); nothing is changed then and the caller
    /// reads it the ordinary way.
    pub fn load_first(&mut self, first: FirstLoad, cx: &mut Context<Self>) -> bool {
        let started = Instant::now();
        let depth = self.lazy.refresh_depth();
        if self.loaded_once
            || self.filter != gitpoulpi_core::domain::RefFilter::default()
            || first.log_limit != depth
        {
            return false;
        }
        let (Some(graph), Some(refs), Some(stashes), Some(tree), Some(remotes)) = (
            first.log,
            first.refs,
            first.stashes,
            first.status,
            first.remotes,
        ) else {
            return false;
        };
        let Some(head) = refs.iter().find(|r| r.is_head).map(|r| r.target) else {
            return false;
        };
        self.counts.from_first_refresh += 1;
        // Held from now, not from the landing: the exact page can reach the window before this one has
        // laid its rows out, and must still find a provisional page to end.
        let provisional = first.provisional;
        self.lazy.set_provisional(provisional);
        self.take_stored_widths(cx);
        let (settings, method) = load_settings(cx);
        self.lazy.apply_settings(settings);
        self.count_method = method;
        self.generation += 1;
        let generation = self.generation;
        self.reloading = true;
        self._page = None;
        let backend = self.backend.clone();
        let integrations = PrefsStore::get(cx).common().integrations.clone();
        self.pictures.set_remotes(&remotes, &integrations);
        backend
            .host()
            .note_identity(&backend.repo_root(), tree.repo_auth.as_ref());
        let palette_len = Self::palette_len(cx);
        let show_stashes = gitpoulpi_app::graph::stash_rows_shown(
            PrefsStore::get(cx).ui().graph_show_stashes,
            &self.solo,
        );
        let real: Arc<Vec<Ref>> = Arc::new(refs);
        let shown_refs: Vec<Ref> = crate::pending_refs::shown(&backend, &real);
        let (hidden, solo) = (self.hidden.clone(), self.solo.clone());
        let merge_names = first.merge_names;
        let status = tree.files;
        let dirty = !status.is_empty();
        let (held, refs, stashes) = (
            Arc::new(graph.nodes),
            Arc::new(shown_refs),
            Arc::new(stashes),
        );
        let shown = shown_nodes(&held, &refs, &solo);
        let refs_bg = Arc::new(super::data::pill_refs(&refs, &hidden, &solo));
        let (shown_bg, stashes_bg) = (shown.clone(), stashes.clone());
        let walk = Some(Walk {
            filter: self.filter.clone(),
        });
        let asked = depth;
        let head = Some(head);
        self._load = Some(cx.spawn(async move |this, cx| {
            let layout = cx
                .background_spawn(async move {
                    compute_layout(
                        &shown_bg,
                        &refs_bg,
                        if show_stashes { &stashes_bg } else { &[] },
                        dirty,
                        head,
                        palette_len,
                    )
                })
                .await;
            let landed = Landed {
                generation,
                ms: started.elapsed().as_millis(),
                real,
                merge_names,
                remotes,
                held,
                shown,
                refs,
                stashes,
                status,
                walk,
                head,
                layout,
                asked,
                error: None,
                provisional,
            };
            let _ = this.update(cx, |this, cx| this.land(landed, cx));
        }));
        true
    }

    /// The first row in view, from the list's scroll offset and the height of its rows; `None` at the top
    /// and before the list has been laid out.
    pub(super) fn top_row(&self) -> Option<usize> {
        let state = self.scroll.0.borrow();
        let row = state.last_item_size?.item.height;
        let scrolled = -state.base_handle.offset().y;
        (row > gpui_kit::px(0.0) && scrolled > gpui_kit::px(0.0)).then(|| (scrolled / row) as usize)
    }

    /// The Log holds the link's provisional first page: the exact one is on its way and replaces it.
    pub fn is_provisional(&self) -> bool {
        self.lazy.is_provisional()
    }

    /// A load's answer reaches the panel: the rows, the layout and everything the panel keeps beside them.
    fn land(&mut self, l: Landed, cx: &mut Context<Self>) {
        if self.generation != l.generation {
            return;
        }
        let Landed {
            ms,
            real,
            merge_names,
            remotes,
            held,
            shown,
            refs,
            stashes,
            status,
            walk,
            head,
            layout,
            asked,
            error,
            provisional,
            ..
        } = l;
        crate::open_trace::mark(crate::open_trace::Mark::LogLoaded);
        crate::open_trace::note(|| {
            format!(
                "log load landed ({} from the first refresh, {} read by the panel)",
                self.counts.from_first_refresh, self.counts.own_reads
            )
        });
        let loaded = held.len();
        self.reloading = false;
        self.loaded_once = true;
        self.load_error = error;
        self.refs_real = real;
        self.remotes = remotes;
        // A Log that gave its commits back goes back to the row it had (`cool.rs`).
        let kept = match self.take_cold_key() {
            Some(key) => key,
            None => self.data.key_at(self.selected),
        };
        let old_row = self.selected;
        // The exact page replacing the provisional one: the commit at the top of the view stays on top,
        // as the selection stays on its commit (the rows under a given offset are other commits now).
        let top_key = if self.lazy.is_provisional() {
            self.top_row().and_then(|ix| self.data.key_at(ix))
        } else {
            None
        };
        self.data = LogData::new(
            held,
            shown,
            refs,
            stashes,
            status.clone(),
            walk,
            head,
            layout,
        );
        self.data.merge_names = merge_names;
        self.data
            .set_visibility(self.hidden.clone(), self.solo.clone());
        // Everything the old list had in flight (a page, the "end of history" latch) described it.
        self.lazy.restart();
        self.lazy.set_provisional(provisional);
        self.lazy.on_refresh_asked(loaded, asked);
        self.last_ms = ms;
        // The selection follows its commit; when that is gone the nearest row stays selected.
        self.selected = kept
            .and_then(|k| self.data.position_of_key(&k))
            .unwrap_or_else(|| old_row.min(self.data.entry_count().saturating_sub(1)));
        if let Some(ix) = top_key.and_then(|k| self.data.position_of_key(&k)) {
            self.scroll
                .scroll_to_item(ix, gpui_kit::ScrollStrategy::Top);
        }
        self.recompute_matches(cx);
        self.tick_total(cx);
        self.emit_summary(cx);
        self.recompute_marks();
        self.sync_right(cx);
    }

    /// The Refs sidebar changed which refs are hidden or soloed. What the daemon walks changes with the
    /// hidden set (reload from the top); solo only filters what is held.
    pub fn set_visibility(
        &mut self,
        hidden: HashSet<String>,
        solo: HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        let filter = gitpoulpi_app::graph::walk_filter(&hidden, &solo);
        let walk_changed = filter != self.filter;
        let solo_changed = solo != self.solo;
        self.hidden = hidden;
        self.solo = solo;
        self.data
            .set_visibility(self.hidden.clone(), self.solo.clone());
        if walk_changed {
            self.filter = filter;
            self.lazy.restart();
            self.total.forget();
            self.reload(cx);
        } else if solo_changed {
            self.relayout(cx);
        }
    }

    /// Fetches the next page whatever the scroll position (an agent asked for a commit the Log has not
    /// loaded yet).
    pub fn request_page(&mut self, cx: &mut Context<Self>) {
        self.load_more(0, 30, cx);
    }

    /// Fetches the next page when the list nears its end. `rows_below_view` and `visible_rows` are in
    /// Log rows as shown (the soloed list is shorter than the held one).
    pub(super) fn load_more(
        &mut self,
        rows_below_view: usize,
        visible_rows: usize,
        cx: &mut Context<Self>,
    ) {
        if self.reloading {
            return;
        }
        let Some(request) = self.lazy.next_page(rows_below_view, visible_rows) else {
            return;
        };
        let Some(walk) = self.data.walk.clone() else {
            return;
        };
        self.lazy.mark_requested(request);
        let page = self.backend.history_page(&walk, request);
        let generation = self.generation;
        self._page = Some(cx.spawn(async move |this, cx| {
            // A failed page ends the walk like a short one: nothing is asked again until the next reload.
            let page: Vec<CommitNode> = page.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                let mut held = std::mem::take(&mut this.data.held);
                // With nothing soloed the shown list is the held one: let go of it, or the page is
                // appended to a copy of every commit held (13 ms with 5,000 held, under load). The rows
                // still draw from the layout's entries, which reach only the commits laid out.
                let shown_is_held = Arc::ptr_eq(&held, &this.data.nodes);
                if shown_is_held {
                    this.data.nodes = Arc::default();
                }
                let appended = this.lazy.on_page(request, page, Arc::make_mut(&mut held));
                if shown_is_held {
                    this.data.nodes = held.clone();
                }
                this.data.held = held;
                if appended {
                    this.relayout(cx);
                } else {
                    this.emit_summary(cx);
                }
            });
        }));
    }

    /// The ref actions shown in advance changed: the pills are built again from the real refs at once,
    /// and the graph laid out again.
    pub fn reapply_pending_refs(&mut self, cx: &mut Context<Self>) {
        let shown = crate::pending_refs::shown(&self.backend, &self.refs_real);
        self.data.set_refs(Arc::new(shown));
        cx.notify();
        self.relayout(cx);
    }

    /// Lays the held commits out again (a page arrived, or the solo set changed).
    pub(super) fn relayout(&mut self, cx: &mut Context<Self>) {
        let generation = self.generation;
        let held = self.data.held.clone();
        let (refs, stashes) = (Arc::new(self.data.drawn_refs()), self.data.stashes.clone());
        let shown = shown_nodes(&held, &refs, &self.solo);
        let dirty = self.data.dirty();
        let head = self.data.head_target();
        let palette_len = Self::palette_len(cx);
        // `ui.graph_show_stashes`, and never while soloing (the terminal UI's rule).
        let show_stashes = gitpoulpi_app::graph::stash_rows_shown(
            PrefsStore::get(cx).ui().graph_show_stashes,
            &self.solo,
        );
        let shown_bg = shown.clone();
        // Laid out on from the held layout: a page appended under its commits is all that is laid out.
        let base = self.data.layout.clone();
        let held_layout = base.clone();
        self._layout = Some(cx.spawn(async move |this, cx| {
            let layout = cx
                .background_spawn(async move {
                    continue_layout(
                        &held_layout,
                        &shown_bg,
                        &refs,
                        if show_stashes { &stashes } else { &[] },
                        dirty,
                        head,
                        palette_len,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                if !Arc::ptr_eq(&base, &this.data.layout) {
                    // Laid out on from a layout replaced since: again, from the one held now.
                    this.relayout(cx);
                    return;
                }
                this.data.set_nodes(shown, layout);
                let rows = this.data.entry_count();
                this.selected = this.selected.min(rows.saturating_sub(1));
                this.recompute_matches(cx);
                this.tick_total(cx);
                this.emit_summary(cx);
                cx.notify();
            });
        }));
    }

    /// Asks for the total when the refs moved, and takes the answer once it arrived.
    pub(super) fn tick_total(&mut self, cx: &mut Context<Self>) {
        let Some(walk) = self.data.walk.clone() else {
            return;
        };
        let backend = self.backend.clone();
        let key = refs_key(&self.data.refs);
        self.total.tick(
            self.count_method,
            key,
            self.lazy.is_exhausted(),
            || {
                let reply: Arc<Mutex<Option<Option<u64>>>> = Arc::default();
                let answer = reply.clone();
                let count = backend.history_total(&walk);
                let task = cx.spawn(async move |this, cx| {
                    let n = count.await.ok();
                    *answer.lock().unwrap() = Some(n);
                    let _ = this.update(cx, |this, cx| {
                        this.tick_total(cx);
                        this.emit_summary(cx);
                    });
                });
                PendingCount { reply, _task: task }
            },
            |pending| pending.reply.lock().unwrap().take(),
        );
    }

    /// Tells the window what the status line shows.
    pub(super) fn emit_summary(&self, cx: &mut Context<Self>) {
        let loaded = self.data.held.len();
        cx.emit(LogEvent::Loaded(Summary {
            loaded,
            total: self.total.shown(loaded, self.lazy.is_exhausted()),
            branch: self.data.head_branch.clone(),
            ms: self.last_ms,
            status: self.data.status.to_vec(),
        }));
    }

    /// Rows below which the next page is due, for the row painter.
    pub(super) fn lookahead(visible_rows: usize) -> usize {
        lookahead_rows(visible_rows)
    }
}
