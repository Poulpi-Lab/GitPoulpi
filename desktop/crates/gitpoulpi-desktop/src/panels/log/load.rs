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
use crate::prefs::PrefsStore;

/// A count in flight: the answer lands in `reply`, dropping this cancels it.
pub struct PendingCount {
    reply: Arc<Mutex<Option<Option<u64>>>>,
    _task: Task<()>,
}

/// The commit total of the status line (`CommitTotal` decides when to count and what to show).
pub type CommitCount = CommitTotal<PendingCount>;

impl LogPanel {
    /// Loads (or reloads) the current repository from the top.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let started = Instant::now();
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
        let integrations = PrefsStore::get(cx).common().integrations.clone();
        let pictures = self.pictures.clone();
        let filter = self.filter.clone();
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
            let refresh = backend.history_refresh(filter, depth).await;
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
            let ms = started.elapsed().as_millis();
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                let loaded = held.len();
                this.reloading = false;
                this.loaded_once = true;
                this.load_error = error;
                this.refs_real = real;
                this.remotes = remotes;
                // A Log that gave its commits back goes back to the row it had (`cool.rs`).
                let kept = match this.take_cold_key() {
                    Some(key) => key,
                    None => this.data.key_at(this.selected),
                };
                let old_row = this.selected;
                this.data = LogData::new(
                    held,
                    shown,
                    refs,
                    stashes,
                    status.clone(),
                    walk,
                    head,
                    layout,
                );
                this.data.merge_names = merge_names;
                this.data
                    .set_visibility(this.hidden.clone(), this.solo.clone());
                // Everything the old list had in flight (a page, the "end of history" latch) described it.
                this.lazy.restart();
                this.lazy.on_refresh_asked(loaded, asked);
                this.last_ms = ms;
                // The selection follows its commit; when that is gone the nearest row stays selected.
                this.selected = kept
                    .and_then(|k| this.data.position_of_key(&k))
                    .unwrap_or_else(|| old_row.min(this.data.entry_count().saturating_sub(1)));
                this.recompute_matches(cx);
                this.tick_total(cx);
                this.emit_summary(cx);
                this.recompute_marks();
                this.sync_right(cx);
            });
        }));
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
