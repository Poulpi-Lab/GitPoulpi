//! The result panel's push half, as the terminal UI's (`rewrite_view/push.rs`): after an Apply, the refs
//! the run moved that a remote has, ticked to be pushed back with their leases; "Copy note for
//! collaborators"; where the commit map is; "Push LFS objects" when the run moved files into or out of LFS.
//!
//! A protected branch starts unticked even when the recipe included it: including it rewrote it locally,
//! ticking it here is the second gate, the one that publishes. The answer of the push replaces the ticks with
//! one row per ref; a rejected row offers "Fetch and review" (the workbench closes and the remotes are
//! fetched, so the Log shows what moved).
//!
//! Keys while the result is up: Up / Down move the cursor, Space or Enter tick, `p` push, `c` copy the note,
//! `m` the commit map, `l` push LFS objects, `e` purge old history, `1` / `2` copy a map path, `f` fetch and
//! review a rejected row.

use gitpoulpi_core::domain::rewrite::{
    NoteRef, NoteRefKind, PushRefResult, PushRefStatus, PushRewritten, PushRewrittenOutcome,
    PushState, RewriteMaps, RewriteNote, RewriteOutcome, RunId,
};
use gitpoulpi_core::domain::{Oid, OperationKind};
use gitpoulpi_i18n::msg::{rewrite_note as n, rewrite_push as p, rewrite_view as t};
use gitpoulpi_ipc::rewrite::{MapsArgs, NoteArgs};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, ClipboardItem, Context, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _,
};

use super::preview_text::{ref_line, ref_short, short};
use super::render::button;
use super::{RewriteEvent, RewriteView, Run};
use crate::theme::Skin;
use crate::zoom::zpx;

/// A ref the run moved that a remote has: one line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushPick {
    pub name: String,
    pub remote: String,
    pub old: Oid,
    pub new: Option<Oid>,
    pub protected: bool,
    pub ticked: bool,
}

#[derive(Default)]
pub struct PushPanel {
    pub picks: Vec<PushPick>,
    pub cursor: usize,
    sending: bool,
    /// The answer of the last push.
    pub sent: Option<PushRewrittenOutcome>,
    note_wait: bool,
    maps_wait: bool,
    /// Where the two maps are, once asked.
    pub maps: Option<RewriteMaps>,
    /// The run moved files into or out of LFS: the note says so and "Push LFS objects" is offered.
    pub lfs: bool,
    lfs_wait: bool,
}

impl PushPanel {
    /// The panel of a run that just finished.
    pub fn of(outcome: &RewriteOutcome, lfs: bool) -> Self {
        let picks = outcome
            .moved
            .iter()
            .filter_map(|c| {
                let PushState::OnRemote { remote, .. } = &c.pushed else {
                    return None;
                };
                Some(PushPick {
                    name: c.name.clone(),
                    remote: remote.clone(),
                    old: c.old,
                    new: c.new,
                    protected: c.protected,
                    ticked: !c.protected,
                })
            })
            .collect();
        Self {
            picks,
            lfs,
            ..Self::default()
        }
    }

    /// Rows the cursor can stand on: the picks, or the answer's rows.
    fn rows(&self) -> usize {
        match &self.sent {
            Some(s) => s.results.len(),
            None => self.picks.len(),
        }
    }

    pub fn sending(&self) -> bool {
        self.sending
    }

    fn ticked(&self) -> Vec<&PushPick> {
        self.picks.iter().filter(|p| p.ticked).collect()
    }

    /// The request for the ticked refs. Protected ones are named in `include_protected`, the list's ticks
    /// being the whole decision.
    pub fn request(&self, run: &RunId) -> PushRewritten {
        let ticked = self.ticked();
        let mut req = PushRewritten::new(run.clone());
        req.refs = Some(ticked.iter().map(|p| p.name.clone()).collect());
        req.include_protected = ticked
            .iter()
            .filter(|p| p.protected)
            .map(|p| p.name.clone())
            .collect();
        req
    }
}

/// The status of a pushed ref, in words, and whether it is bad (danger) or a warning.
fn status_text(status: PushRefStatus, skin: &Skin) -> (gitpoulpi_i18n::M, Hsla) {
    match status {
        PushRefStatus::Pushed => (n::PUSH_PUSHED, skin.text),
        PushRefStatus::WouldPush => (n::PUSH_WOULD, skin.text),
        PushRefStatus::UpToDate => (n::PUSH_UP_TO_DATE, skin.muted),
        PushRefStatus::RejectedRemoteMoved => (n::PUSH_REMOTE_MOVED, skin.danger),
        PushRefStatus::RejectedProtectedByHost => (n::PUSH_PROTECTED_HOST, skin.danger),
        PushRefStatus::RejectedOther => (n::PUSH_REJECTED, skin.danger),
        PushRefStatus::SkippedProtected => (n::PUSH_SKIPPED_PROTECTED, skin.warning),
        PushRefStatus::NotPushed => (n::PUSH_NOT_PUSHED, skin.warning),
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim()
}

/// The note for collaborators in the interface language, with the LFS paragraph when the run moved files
/// into or out of LFS (the terminal UI's `note_text_with`). Git commands stay as they are.
pub fn note_text_with(note: &RewriteNote, lfs: bool) -> String {
    if note.refs.is_empty() {
        return format!("{}\n", n::NOTHING.get());
    }
    let mut out = format!("{}\n\n", n::INTRO.get());
    for r in &note.refs {
        out.push_str(&note_ref(r));
        out.push('\n');
    }
    if lfs {
        out.push_str(n::LFS.get());
        out.push_str("\n    git lfs install\n    git lfs pull\n\n"); // i18n-english: git commands
    }
    out.push_str(n::OUTRO.get());
    out.push('\n');
    out
}

fn note_ref(r: &NoteRef) -> String {
    let (old, new) = (twelve(&r.old), twelve(&r.new));
    let (b, rem) = (&r.short, &r.remote);
    match r.kind {
        NoteRefKind::Branch => format!(
            "{head}\n  {clean}\n    git fetch {rem}\n    git checkout {b}\n    git reset --hard {rem}/{b}\n  {local}\n    git fetch {rem}\n    git rebase --onto {rem}/{b} {old} {b}\n", // i18n-english: git commands
            head = n::branch_head(b, rem, &old, &new),
            clean = n::BRANCH_CLEAN.get(),
            local = n::branch_local(b),
        ),
        NoteRefKind::Tag => format!(
            "{head}\n  {replace}\n    git fetch {rem} +refs/tags/{b}:refs/tags/{b}\n", // i18n-english: git commands
            head = n::tag_head(b, rem, &old, &new),
            replace = n::TAG_REPLACE.get(),
        ),
    }
}

fn twelve(oid: &Oid) -> String {
    let hex = oid.to_hex();
    hex[..hex.len().min(12)].to_string()
}

/// The one-line echo of a copy (the terminal UI's clipboard `preview`): control characters become spaces,
/// anything past 40 characters is cut.
fn echo(value: &str) -> String {
    const MAX: usize = 40;
    let flat: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX {
        return flat.to_string();
    }
    let cut: String = flat.chars().take(MAX - 1).collect();
    format!("{}\u{2026}", cut.trim_end())
}

impl RewriteView {
    pub fn push_panel(&self) -> &PushPanel {
        &self.push
    }

    fn done_run(&self) -> Option<RunId> {
        match &self.run {
            Run::Done(outcome) => Some(outcome.run.clone()),
            _ => None,
        }
    }

    fn copy_said(&mut self, what: &str, value: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
        self.say(
            gitpoulpi_i18n::msg::input::copied(what, echo(value)),
            false,
            cx,
        );
    }

    /// "Push rewritten branches": the ticked refs, with their leases.
    pub fn push_send(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.done_run() else {
            return;
        };
        if self.busy() || self.push.sending {
            return;
        }
        if self.push.ticked().is_empty() {
            return self.say(p::NONE_TICKED.get(), true, cx);
        }
        let req = self.push.request(&run);
        self.notice = None;
        self.push.sending = true;
        let fut = self.backend.call_typed::<PushRewrittenOutcome>(
            OperationKind::RewritePush,
            serde_json::to_value(req).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.push.sending = false;
                match answer {
                    Ok(out) => {
                        this.push.cursor = 0;
                        this.push.sent = Some(out);
                        this.backend.with_link(|l| l.request_refresh());
                    }
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), true, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// "Push LFS objects": the existing LFS push, for every ref, to the remote the rewritten refs are on.
    pub fn lfs_push(&mut self, cx: &mut Context<Self>) {
        if !self.push.lfs || self.push.lfs_wait || self.busy() {
            return;
        }
        let remote = self
            .push
            .picks
            .first()
            .map_or_else(|| "origin".to_string(), |p| p.remote.clone());
        self.say(p::LFS_PUSHING.get(), false, cx);
        self.push.lfs_wait = true;
        let fut = self.backend.call_typed::<serde_json::Value>(
            OperationKind::LfsPush,
            serde_json::json!({ "remote": remote, "opts": { "all_refs": true } }),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.push.lfs_wait = false;
                match answer {
                    Ok(_) => this.say(p::LFS_PUSHED.get(), false, cx),
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), true, cx),
                }
            });
        })
        .detach();
    }

    /// "Copy note for collaborators": asks the daemon for the note, then copies it.
    pub fn copy_note(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.done_run() else {
            return;
        };
        if self.push.note_wait {
            return;
        }
        self.push.note_wait = true;
        let fut = self.backend.call_typed::<RewriteNote>(
            OperationKind::RewriteNote,
            serde_json::to_value(NoteArgs { run }).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.push.note_wait = false;
                match answer {
                    Ok(note) => {
                        let text = note_text_with(&note, this.push.lfs);
                        this.copy_said(p::WHAT_NOTE.get(), &text, cx);
                    }
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), true, cx),
                }
            });
        })
        .detach();
    }

    /// "Open the commit map": where the two files are.
    pub fn open_maps(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.done_run() else {
            return;
        };
        if self.push.maps_wait {
            return;
        }
        self.push.maps_wait = true;
        let fut = self.backend.call_typed::<RewriteMaps>(
            OperationKind::RewriteMaps,
            serde_json::to_value(MapsArgs { run, out: None }).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.push.maps_wait = false;
                match answer {
                    Ok(maps) => this.push.maps = Some(maps),
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Copies one of the two map paths (0: commit map, 1: ref map).
    pub fn copy_map_path(&mut self, which: usize, cx: &mut Context<Self>) {
        let Some(maps) = &self.push.maps else {
            return;
        };
        let path = if which == 0 {
            &maps.commit_map
        } else {
            &maps.ref_map
        };
        let path = path.display().to_string();
        self.copy_said(p::WHAT_PATH.get(), &path, cx);
    }

    fn move_push_cursor(&mut self, delta: isize) {
        let last = self.push.rows().saturating_sub(1);
        self.push.cursor = (self.push.cursor as isize + delta).clamp(0, last as isize) as usize;
    }

    pub fn toggle_pick(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.push.sent.is_none() {
            if let Some(pick) = self.push.picks.get_mut(index) {
                pick.ticked = !pick.ticked;
            }
        }
        cx.notify();
    }

    /// "Check all" (`true`) / "Uncheck all": every protected branch of the list.
    fn tick_protected(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.push.sent.is_none() {
            for pick in self.push.picks.iter_mut().filter(|p| p.protected) {
                pick.ticked = on;
            }
        }
        cx.notify();
    }

    fn rejected_at(&self, index: usize) -> bool {
        self.push
            .sent
            .as_ref()
            .and_then(|s| s.results.get(index))
            .is_some_and(|r| r.status.is_rejected())
    }

    /// "Fetch and review" on a rejected row: the workbench closes and the remotes are fetched.
    fn fetch_review(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        crate::commands::run_id_later("palette.fetch", window, cx);
        cx.emit(RewriteEvent::Close);
    }

    /// A key while the result panel is up; `true` when it was used (the terminal UI's `on_result_key`).
    pub(super) fn result_key(
        &mut self,
        key: &str,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(self.run, Run::Done(_)) {
            return false;
        }
        match key {
            "up" | "k" => self.move_push_cursor(-1),
            "down" | "j" => self.move_push_cursor(1),
            "space" | "enter" => self.toggle_pick(self.push.cursor, cx),
            "p" => self.push_send(cx),
            "c" => self.copy_note(cx),
            "m" => self.open_maps(cx),
            "l" => self.lfs_push(cx),
            "e" => self.open_purge(false, cx),
            "1" => self.copy_map_path(0, cx),
            "2" => self.copy_map_path(1, cx),
            "f" if self.rejected_at(self.push.cursor) => self.fetch_review(window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    // ---- the screen ------------------------------------------------------------------------------------

    /// The push list and its buttons, above the result's hint (the terminal UI's `paint_result` with
    /// something to push), or the moved refs and "nothing to push".
    pub(super) fn push_part(
        &self,
        outcome: &RewriteOutcome,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = skin.muted;
        let line = |text: String, color: Hsla| div().text_sm().text_color(color).child(text);
        if self.push.picks.is_empty() {
            return v_flex()
                .id("rewrite-done-moved")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(outcome.moved.iter().map(|m| line(ref_line(m), skin.text)))
                .child(line(n::PUSH_NOTHING.get().to_string(), muted))
                .into_any_element();
        }
        let (hover, sel) = (skin.hover, skin.selection);
        let cursor = self.keys_in_preview().then_some(self.push.cursor);
        let busy = self.busy();
        let mut head = h_flex().items_center().gap_1().child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .child(p::HEADING.get()),
        );
        if self.push.sent.is_none() && self.push.picks.iter().any(|p| p.protected) {
            head = head
                .child(
                    button(skin, "rewrite-push-all", t::PROTECTED_ALL.get(), false)
                        .on_click(cx.listener(|this, _, _, cx| this.tick_protected(true, cx))),
                )
                .child(
                    button(skin, "rewrite-push-none", t::PROTECTED_NONE.get(), false)
                        .on_click(cx.listener(|this, _, _, cx| this.tick_protected(false, cx))),
                );
        }
        let rows: Vec<AnyElement> = match &self.push.sent {
            Some(sent) if sent.results.is_empty() => {
                vec![line(n::PUSH_NOTHING.get().to_string(), muted).into_any_element()]
            }
            Some(sent) => sent
                .results
                .iter()
                .enumerate()
                .map(|(ix, r)| self.result_row(ix, r, cursor == Some(ix), skin, cx))
                .collect(),
            None => self
                .push
                .picks
                .iter()
                .enumerate()
                .map(|(ix, pick)| {
                    let new = match &pick.new {
                        Some(id) => short(id),
                        None => t::REF_DELETED.get().to_string(),
                    };
                    let text = format!(
                        "{} {}  {} \u{2192} {}  {}",
                        if pick.ticked { "[x]" } else { "[ ]" },
                        ref_short(&pick.name),
                        short(&pick.old),
                        new,
                        pick.remote
                    );
                    let tag = pick.protected.then(|| {
                        self.host()
                            .and_then(|h| gitpoulpi_app::rewrite_host::host_label(h, &pick.name))
                            .unwrap_or_else(|| p::PROTECTED_TAG.get().to_string())
                    });
                    h_flex()
                        .id(("rewrite-push-row", ix))
                        .debug_selector(move || format!("rewrite-push-row-{ix}"))
                        .flex_none()
                        .h(zpx(20.0))
                        .px_1()
                        .gap_2()
                        .text_sm()
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .when(cursor == Some(ix), move |d| d.bg(sel))
                        .child(div().whitespace_nowrap().child(text))
                        .when_some(tag, |d, tag| {
                            d.child(div().truncate().text_color(skin.danger).child(tag))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.preview_focus = true;
                            this.push.cursor = ix;
                            this.toggle_pick(ix, cx)
                        }))
                        .into_any_element()
                })
                .collect(),
        };
        let mut part = v_flex()
            .id("rewrite-push")
            .flex_1()
            .min_h_0()
            .child(head)
            .child(
                v_flex()
                    .id("rewrite-push-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            );
        if let Some(maps) = &self.push.maps {
            part = part.child(line(p::MAPS_HINT.get().to_string(), muted));
            for (which, label, path) in [
                (0usize, p::MAPS_COMMIT.get(), &maps.commit_map),
                (1, p::MAPS_REF.get(), &maps.ref_map),
            ] {
                part = part.child(
                    h_flex()
                        .id(("rewrite-map", which))
                        .debug_selector(move || format!("rewrite-map-{which}"))
                        .gap_2()
                        .text_sm()
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .child(div().text_color(muted).child(label))
                        .child(div().truncate().child(path.display().to_string()))
                        .on_click(cx.listener(move |this, _, _, cx| this.copy_map_path(which, cx))),
                );
            }
        }
        if self.push.sent.as_ref().is_some_and(|s| s.atomic_fallback) {
            part = part.child(line(n::PUSH_ATOMIC_FALLBACK.get().to_string(), muted));
        }
        part.child(line(n::PUSH_UNDO_WARNING.get().to_string(), skin.warning))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        button(
                            skin,
                            "rewrite-push-send",
                            p::BTN_PUSH.get(),
                            self.push.sent.is_none(),
                        )
                        .debug_selector(|| "rewrite-push-send".into())
                        .when(busy || self.push.sending, |d| d.opacity(0.5))
                        .on_click(cx.listener(|this, _, _, cx| this.push_send(cx))),
                    )
                    .child(
                        button(skin, "rewrite-push-note", p::BTN_NOTE.get(), false)
                            .debug_selector(|| "rewrite-push-note".into())
                            .on_click(cx.listener(|this, _, _, cx| this.copy_note(cx))),
                    )
                    .child(
                        button(skin, "rewrite-push-maps", p::BTN_MAPS.get(), false)
                            .debug_selector(|| "rewrite-push-maps".into())
                            .on_click(cx.listener(|this, _, _, cx| this.open_maps(cx))),
                    )
                    .when(self.push.lfs, |d| {
                        d.child(
                            button(skin, "rewrite-push-lfs", p::BTN_LFS.get(), false)
                                .when(busy || self.push.lfs_wait, |d| d.opacity(0.5))
                                .on_click(cx.listener(|this, _, _, cx| this.lfs_push(cx))),
                        )
                    })
                    .when(self.push.sending, |d| {
                        d.child(line(p::PUSHING.get().to_string(), muted))
                    }),
            )
            .into_any_element()
    }

    /// One row of the push's answer: the ref, its remote and what happened; a rejected one offers "Fetch
    /// and review".
    fn result_row(
        &self,
        ix: usize,
        result: &PushRefResult,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (status, color) = status_text(result.status, skin);
        let mut text = format!(
            "{}  {}  {}",
            ref_short(&result.name),
            result.remote,
            status.get()
        );
        if matches!(
            result.status,
            PushRefStatus::RejectedOther | PushRefStatus::NotPushed
        ) {
            if let Some(detail) = result.detail.as_deref().map(first_line) {
                if !detail.is_empty() {
                    text.push_str(": ");
                    text.push_str(detail);
                }
            }
        }
        let sel = skin.selection;
        h_flex()
            .id(("rewrite-push-result", ix))
            .debug_selector(move || format!("rewrite-push-result-{ix}"))
            .flex_none()
            .h(zpx(22.0))
            .px_1()
            .gap_2()
            .items_center()
            .text_sm()
            .when(selected, move |d| d.bg(sel))
            .child(div().flex_1().truncate().text_color(color).child(text))
            .when(result.status.is_rejected(), |d| {
                d.child(
                    button(skin, ("rewrite-push-fetch", ix), p::BTN_FETCH.get(), false)
                        .on_click(cx.listener(|this, _, window, cx| this.fetch_review(window, cx))),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.preview_focus = true;
                this.push.cursor = ix;
                cx.notify();
            }))
            .into_any_element()
    }
}
