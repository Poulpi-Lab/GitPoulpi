//! The review view: a pull / merge request opened for review in the centre of the window (or of the
//! Radar tab), at parity with the terminal UI's `review_view`. Overview and Files pages: the Files page
//! lists the changed files with their viewed marks, shows the file's diff in the desktop diff pane
//! (syntax colours, selection, layout toggles) and, under it, what hangs on that file: the host's code
//! threads (read, reply, resolve), the pending comments of the review being written, and the suggestions
//! an earlier run left in the draft (accept, dismiss).
//!
//! New code comments are **pending**: kept in the draft file (`gitpoulpi_link::review_model::DraftStore`,
//! shared with the terminal UI, so a pending review survives a restart and shows in both) until Finish
//! review sends them with the verdict in one call. Replies, resolving and conversation comments go to the
//! host at once and say so. None of it is journaled: the host owns the result, as in the terminal UI.
//!
//! The code of the request comes from git in a repository's window (the request's refs fetched and diffed
//! by the daemon, the terminal UI's `CodeSource::Git`), else through the host's API (the Radar, no clone:
//! the diff's lines are the host's own). Every mouse gesture has a key (`GpReview`, the same keys the
//! palette's `Review:` rows list) and a palette command through the one dispatcher.

mod ai;
mod ai_write;
mod cards;
mod cmds;
mod code_jump;
mod compose;
mod diffbar;
mod extra;
mod finish;
pub use cards::heading_color;
pub use finish::SummaryMode;
mod header;
mod meta_edit;
pub mod model;
mod notes;
#[cfg(feature = "ai")]
pub mod options;
mod overview;
mod patchset;
mod render;
mod resume;
pub mod worker;

use std::collections::HashSet;
use std::sync::{mpsc, Arc};

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_core::domain::FileDiff;
use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_link::hosting_task::ClientFactory;
use gitpoulpi_link::review_ai::Draft;
use gitpoulpi_link::review_model::{DraftStore, ReviewTarget};
use gitpoulpi_session::ReviewDraft;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::{
    actions, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    KeyBinding, ScrollHandle, Subscription, Task, Window,
};

use crate::panels::diff::{DiffPane, DiffPaneEvent, DiffSource};
use model::NoteKind;
use worker::{Code, Done, Loaded};

actions!(
    gp_review,
    [
        Close,
        NextFile,
        PrevFile,
        NextNote,
        PrevNote,
        Comment,
        ConversationComment,
        Reply,
        Resolve,
        Fold,
        Edit,
        Delete,
        Viewed,
        Finish,
        Refresh,
        Browser,
        Checkout,
        TabOverview,
        TabFiles,
        TabCommits,
        SubmitChange,
        AbandonChange,
        ChooseEncoding,
        Accept,
        Dismiss,
        AcceptAll,
        DismissAll,
        Suggest,
        UseSummary,
        UseDraft,
        EditDraft,
        Layout,
        Whitespace,
        IgnoreWhitespace,
        Wrap,
        NextHunk,
        PrevHunk,
        Copy,
        PatchSets,
        ComparePatchSets,
        CancelCompose
    ]
);

/// Key context of the review; the composer sits outside it so typing a letter there stays typing.
pub(crate) const CONTEXT: &str = "GpReview";
/// Key context around the composer: Esc cancels it.
pub(crate) const COMPOSE_CONTEXT: &str = "GpReviewCompose";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("]", NextFile, Some(CONTEXT)),
        KeyBinding::new("[", PrevFile, Some(CONTEXT)),
        KeyBinding::new("tab", NextNote, Some(CONTEXT)),
        KeyBinding::new("shift-tab", PrevNote, Some(CONTEXT)),
        KeyBinding::new("c", Comment, Some(CONTEXT)),
        KeyBinding::new("shift-c", ConversationComment, Some(CONTEXT)),
        KeyBinding::new("r", Reply, Some(CONTEXT)),
        KeyBinding::new("x", Resolve, Some(CONTEXT)),
        KeyBinding::new("z", Fold, Some(CONTEXT)),
        KeyBinding::new("e", Edit, Some(CONTEXT)),
        KeyBinding::new("d", Delete, Some(CONTEXT)),
        KeyBinding::new("v", Viewed, Some(CONTEXT)),
        KeyBinding::new("f", Finish, Some(CONTEXT)),
        KeyBinding::new("f5", Refresh, Some(CONTEXT)),
        KeyBinding::new("o", Browser, Some(CONTEXT)),
        KeyBinding::new("b", Checkout, Some(CONTEXT)),
        KeyBinding::new("alt-1", TabOverview, Some(CONTEXT)),
        KeyBinding::new("alt-2", TabFiles, Some(CONTEXT)),
        KeyBinding::new("alt-3", TabCommits, Some(CONTEXT)),
        KeyBinding::new("shift-u", SubmitChange, Some(CONTEXT)),
        KeyBinding::new("shift-q", AbandonChange, Some(CONTEXT)),
        KeyBinding::new("shift-e", ChooseEncoding, Some(CONTEXT)),
        KeyBinding::new("y", Accept, Some(CONTEXT)),
        KeyBinding::new("n", Dismiss, Some(CONTEXT)),
        KeyBinding::new("shift-a", AcceptAll, Some(CONTEXT)),
        KeyBinding::new("shift-n", DismissAll, Some(CONTEXT)),
        KeyBinding::new("s", Suggest, Some(CONTEXT)),
        KeyBinding::new("i", UseSummary, Some(CONTEXT)),
        KeyBinding::new("u", UseDraft, Some(CONTEXT)),
        KeyBinding::new("t", EditDraft, Some(CONTEXT)),
        KeyBinding::new("shift-v", Layout, Some(CONTEXT)),
        KeyBinding::new("shift-s", Whitespace, Some(CONTEXT)),
        KeyBinding::new("shift-i", IgnoreWhitespace, Some(CONTEXT)),
        KeyBinding::new("shift-w", Wrap, Some(CONTEXT)),
        KeyBinding::new("shift-j", NextHunk, Some(CONTEXT)),
        KeyBinding::new("shift-k", PrevHunk, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", Copy, Some(CONTEXT)),
        KeyBinding::new("shift-p", PatchSets, Some(CONTEXT)),
        KeyBinding::new("shift-d", ComparePatchSets, Some(CONTEXT)),
        KeyBinding::new("escape", CancelCompose, Some(COMPOSE_CONTEXT)),
    ]);
    // On the Overview the conversation has the keyboard; the review's own keys come first where the
    // terminal's `overview_key` keeps them (pages, refresh, finish, check out, the ✦ ones; `y` / `n` / `e`
    // while a suggestion is there, else they fall through to the conversation).
    let over = "GpReview > GpItem";
    cx.bind_keys([
        KeyBinding::new("f5", Refresh, Some(over)),
        KeyBinding::new("f", Finish, Some(over)),
        KeyBinding::new("b", Checkout, Some(over)),
        KeyBinding::new("s", Suggest, Some(over)),
        KeyBinding::new("shift-a", AcceptAll, Some(over)),
        KeyBinding::new("shift-n", DismissAll, Some(over)),
        KeyBinding::new("i", UseSummary, Some(over)),
        KeyBinding::new("u", UseDraft, Some(over)),
        KeyBinding::new("t", EditDraft, Some(over)),
        KeyBinding::new("shift-p", PatchSets, Some(over)),
        KeyBinding::new("shift-d", ComparePatchSets, Some(over)),
        KeyBinding::new("shift-u", SubmitChange, Some(over)),
        KeyBinding::new("y", Accept, Some(over)),
        KeyBinding::new("n", Dismiss, Some(over)),
        KeyBinding::new("alt-1", TabOverview, Some(over)),
        KeyBinding::new("alt-2", TabFiles, Some(over)),
        KeyBinding::new("alt-3", TabCommits, Some(over)),
    ]);
}

/// What the view tells the window.
pub enum ReviewViewEvent {
    /// Leave the view.
    Close,
    Say(String),
    /// Check out the request (`number`) the view is about.
    Checkout(u64),
    /// The host took a metadata edit: the lists of requests are out of date.
    MetaSaved,
}

/// Where the view is in reading the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Ready,
    Failed(String),
}

/// What the composer is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compose {
    /// A pending comment on `anchor` of the current file.
    Line {
        path: String,
        anchor: crate::panels::diff::review::Anchor,
    },
    /// Changing the pending comment `ix` of the draft.
    EditPending(usize),
    /// A reply to a thread of the host, posted at once.
    Reply { thread: String, who: String },
    /// A comment of the conversation, posted at once.
    Conversation,
    /// Changing the words of suggestion `ix` before it is accepted.
    EditSuggestion(usize),
    /// Changing the review text of the ✦ draft.
    DraftText,
    /// Finish review: the summary and the verdict.
    Finish,
}

pub struct ReviewView {
    target: ReviewTarget,
    factory: Arc<dyn ClientFactory>,
    /// Where the request's code comes from: the window's clone, or the host's API.
    code: Code,
    /// Stops the code's half (a fetch through the daemon) when the view is gone.
    cancel: Arc<std::sync::atomic::AtomicBool>,
    store: DraftStore,
    phase: Phase,
    loaded: Option<Loaded>,
    files: Arc<Vec<FileDiff>>,
    /// The pending review (comments, viewed marks), as the draft file has it. Its `ai` is kept in step
    /// with [`Self::ai`] by [`Self::save`].
    draft: ReviewDraft,
    /// The ✦ draft: suggestions, review text and verdict (the shared `gitpoulpi_link::review_ai::Draft`).
    ai: Draft,
    /// The ✦ run in flight, and the task that answers its questions and takes its answer.
    ai_run: Option<ai::Run>,
    ai_task: Option<Task<()>>,
    /// The session the run's workspace instructions are read for.
    ai_session: String,
    /// The "Write with AI" panel of the comment box (made when it first opens).
    #[cfg(feature = "ai")]
    write_ai: Option<Entity<crate::ai::write::WriteAi>>,
    #[cfg(feature = "ai")]
    _write_sub: Option<Subscription>,
    /// A test's stand-in for the model (no profile, no process, no socket).
    #[cfg(feature = "ai")]
    ai_fake: Option<gitpoulpi_link::review_ai_worker::FakeModel>,
    tab: Tab,
    diff: Entity<DiffPane>,
    /// The Commits page's own diff pane: what the selected commit changed.
    commit_diff: Entity<DiffPane>,
    /// The Files page was reached from a comment of the Overview (that thread's id).
    ov_return: Option<String>,
    commits: extra::CommitsState,
    composer: Entity<TextareaState>,
    compose: Option<Compose>,
    /// The text the box opened with: closing a box that still holds it asks nothing.
    compose_initial: String,
    verdict: ReviewEvent,
    /// The note the keyboard is on (a thread, a pending comment or a suggestion of the current file).
    note: Option<NoteKind>,
    /// The file the diff showed last: a different one drops the selected note.
    shown: usize,
    /// A jump to the code of a conversation thread, waiting for the request to be read.
    goto: Option<gitpoulpi_app::palette::vocab::item::CodeRef>,
    /// Threads folded to their first line, by id.
    folded: HashSet<String>,
    /// The review was submitted: nothing to come back to (`resume.rs`).
    submitted: bool,
    /// A reopened review's place, landed once the request is read (`resume.rs`).
    resume: Option<gitpoulpi_session::ResumePos>,
    /// The landed place had the keyboard in the diff: the next paint gives it back.
    focus_diff_on_paint: bool,
    /// The diff had the keyboard at the last paint (what the marker records).
    diff_had_keys: std::cell::Cell<bool>,
    /// The marker as last written.
    last_mark: Option<gitpoulpi_session::ReviewResume>,
    /// The Files page's diff bar: the width it was last painted at, where its `⋯` was, and the list of the
    /// buttons it had no room for while it is open (the terminal UI's `BarMenu::overflow`).
    bar_width: std::rc::Rc<std::cell::Cell<f32>>,
    bar_more_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    bar_more: Option<crate::combo_popup::Open<()>>,
    /// Where the header's Compare and Patch set fields were drawn, and the list hanging from one of them while
    /// it is open (`true`: Compare), the terminal UI's combobox.
    compare_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    patch_set_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    patch_list: Option<crate::combo_popup::Open<bool>>,
    load_rx: Option<mpsc::Receiver<Result<Loaded, String>>>,
    call_rx: Option<mpsc::Receiver<Result<Done, String>>>,
    calling: bool,
    scroll_files: ScrollHandle,
    scroll_overview: ScrollHandle,
    /// The Overview's conversation: the request's timeline and its docked composer, the same view an issue
    /// has (the terminal's `ItemView::open_embedded`).
    conversation: Entity<crate::panels::item::ItemView>,
    /// What the view said last, on its own status row above the keys (the terminal's `status_line`): the
    /// window's status line is under the full-window view.
    message: Option<String>,
    /// The Finish review box: its summary editor's mode, its verdict list open, the host's refusal.
    finish_mode: SummaryMode,
    /// The box is wide enough for Split (the terminal's `MdEditor` needs 100 columns; its boxes are 84
    /// wide), as it was last drawn; and the bar's note when Split was refused.
    finish_split_fits: std::cell::Cell<bool>,
    finish_note: Option<String>,
    verdict_open: bool,
    finish_error: Option<String>,
    /// The files' texts read for the whole-file layout (the Hunks toggle off): for the Commits page's
    /// pane (`true`) or the Files page's, the read on its way.
    wholes: Vec<(bool, std::sync::mpsc::Receiver<worker::WholeText>)>,
    /// The files read again in a chosen encoding, for the Commits page's pane (`true`) or the Files page's.
    recodes: Vec<(bool, std::sync::mpsc::Receiver<worker::RecodedText>)>,
    /// The bar's encoding button as last painted, and its list while it is open.
    bar_enc_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    enc_menu: Option<crate::combo_popup::Open<bool>>,
    /// Where the open page's code was last painted (the encoding list hangs there without a button).
    code_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    focus: FocusHandle,
    _pump: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<ReviewViewEvent> for ReviewView {}

impl Drop for ReviewView {
    fn drop(&mut self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Focusable for ReviewView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ReviewView {
    /// `code`: [`Code::Git`] for a request of the window's repository (its clone), [`Code::Api`] without
    /// one (the Radar).
    pub fn new(
        target: ReviewTarget,
        factory: Arc<dyn ClientFactory>,
        code: Code,
        store: DraftStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder(gitpoulpi_i18n::msg::review_view::COMPOSE_PLACEHOLDER.get())
        });
        crate::hints::follow_area(
            &composer,
            || {
                gitpoulpi_i18n::msg::review_view::COMPOSE_PLACEHOLDER
                    .get()
                    .to_string()
            },
            cx,
        );
        // The Files page frames the code itself (its path and the Diff view's bar over it, as the
        // terminal's diff pane): the pane draws neither a frame nor its own title row.
        let diff = cx.new(|cx| {
            let mut d = DiffPane::new(window, cx).keeping_choices_to_itself();
            d.set_bare(true, cx);
            d.set_embedded(true, cx);
            d
        });
        let commit_diff = cx.new(|cx| DiffPane::new(window, cx).keeping_choices_to_itself());
        let subs = vec![
            cx.subscribe_in(
                &composer,
                window,
                |this, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::PressEnter {
                        secondary: true, ..
                    } => this.send(window, cx),
                    InputEvent::Change => {
                        this.finish_error = None;
                        cx.notify()
                    }
                    _ => {}
                },
            ),
            // Esc in the diff goes back to the list (the terminal UI's Esc on the diff), the pane's own
            // back arrow too; the review closes with its own cross or Esc on the list.
            cx.subscribe_in(
                &diff,
                window,
                |this, _, ev: &DiffPaneEvent, window, cx| match ev {
                    DiffPaneEvent::Close | DiffPaneEvent::CloseToGraph => {
                        this.focus.focus(window, cx)
                    }
                    DiffPaneEvent::Rebuilt => cx.notify(),
                    DiffPaneEvent::Say(text) => cx.emit(ReviewViewEvent::Say(text.clone())),
                    DiffPaneEvent::WantWhole { at, path } => {
                        this.read_whole(false, at.clone(), path.clone())
                    }
                    DiffPaneEvent::WantRecoded { at, path, charset } => {
                        this.read_recoded(false, at.clone(), path.clone(), *charset)
                    }
                    DiffPaneEvent::Part(_)
                    | DiffPaneEvent::Read(_)
                    | DiffPaneEvent::MergeEditor
                    | DiffPaneEvent::Menu { .. } => {}
                },
            ),
            cx.subscribe_in(
                &commit_diff,
                window,
                |this, _, ev: &DiffPaneEvent, _, cx| match ev {
                    DiffPaneEvent::Say(text) => this.say(text.clone(), cx),
                    DiffPaneEvent::WantWhole { at, path } => {
                        this.read_whole(true, at.clone(), path.clone())
                    }
                    DiffPaneEvent::WantRecoded { at, path, charset } => {
                        this.read_recoded(true, at.clone(), path.clone(), *charset)
                    }
                    _ => {}
                },
            ),
            // The pane moved to another file (its arrows, `[` and `]`): the notes follow.
            cx.observe(&diff, |this, diff, cx| {
                let shown = diff.read(cx).selected_index();
                if shown != this.shown {
                    this.shown = shown;
                    this.note = None;
                }
                cx.notify();
            }),
        ];
        let conversation = cx.new(|cx| {
            let mut v = crate::panels::item::ItemView::new(
                target.item_target(),
                None,
                factory.clone(),
                window,
                cx,
            );
            v.embed();
            v
        });
        let mut subs = subs;
        subs.push(cx.subscribe_in(
            &conversation,
            window,
            |this, _, ev: &crate::panels::item::ItemEvent, _, cx| {
                use crate::panels::item::ItemEvent as E;
                match ev {
                    E::Close => cx.emit(ReviewViewEvent::Close),
                    E::Say(text) => this.say(text.clone(), cx),
                    E::Checkout(n) => cx.emit(ReviewViewEvent::Checkout(*n)),
                    // Embedded, a commit link is asked as an address (never emitted).
                    E::ShowCommit(_) => {}
                    // A code thread of the conversation: its code on the Files page, Esc comes back.
                    E::OpenCode(_, code) => this.open_code((**code).clone(), cx),
                }
            },
        ));
        let draft = store.load(&target);
        let mut ai = Draft::default();
        if let Some(kept) = draft.ai.clone() {
            ai.restore(kept);
        }
        let mut this = Self {
            draft,
            ai,
            ai_run: None,
            ai_task: None,
            ai_session: String::new(),
            #[cfg(feature = "ai")]
            write_ai: None,
            #[cfg(feature = "ai")]
            _write_sub: None,
            #[cfg(feature = "ai")]
            ai_fake: None,
            target,
            factory,
            code,
            cancel: Arc::default(),
            store,
            phase: Phase::Loading,
            loaded: None,
            files: Arc::default(),
            tab: Tab::Overview,
            diff,
            commit_diff,
            ov_return: None,
            commits: Default::default(),
            composer,
            compose: None,
            compose_initial: String::new(),
            verdict: ReviewEvent::Comment,
            note: None,
            shown: 0,
            goto: None,
            folded: HashSet::new(),
            submitted: false,
            resume: None,
            focus_diff_on_paint: false,
            diff_had_keys: std::cell::Cell::new(false),
            last_mark: None,
            bar_width: Default::default(),
            bar_more_at: std::rc::Rc::new(std::cell::Cell::new(gpui_kit::Bounds::default())),
            bar_more: None,
            compare_at: Default::default(),
            patch_set_at: Default::default(),
            patch_list: None,
            load_rx: None,
            call_rx: None,
            calling: false,
            scroll_files: ScrollHandle::new(),
            scroll_overview: ScrollHandle::new(),
            conversation,
            message: None,
            finish_mode: SummaryMode::Write,
            finish_split_fits: std::cell::Cell::new(false),
            finish_note: None,
            verdict_open: false,
            finish_error: None,
            wholes: Vec::new(),
            recodes: Vec::new(),
            bar_enc_at: std::rc::Rc::new(std::cell::Cell::new(gpui_kit::Bounds::default())),
            enc_menu: None,
            code_at: std::rc::Rc::new(std::cell::Cell::new(gpui_kit::Bounds::default())),
            focus: cx.focus_handle(),
            _pump: None,
            _subs: subs,
        };
        this.load();
        this.start_pump(cx);
        this
    }

    fn load(&mut self) {
        self.load_rx = Some(worker::start(
            self.factory.clone(),
            self.target.clone(),
            self.code.clone(),
            self.cancel.clone(),
        ));
    }

    fn start_pump(&mut self, cx: &mut Context<Self>) {
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        self._pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this.update(cx, |this, cx| this.drain(cx)).is_err() {
                break;
            }
        }));
    }

    /// Takes what the workers answered.
    pub fn drain(&mut self, cx: &mut Context<Self>) {
        let loaded = self.load_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = loaded {
            self.load_rx = None;
            match result {
                Ok(loaded) => self.take_loaded(loaded, cx),
                Err(why) => {
                    crate::problem::report(cx, crate::problem::Source::Hosting, &why, None);
                    if self.resume_failed(&why, cx) {
                        // A reopened review that cannot be read again closes (`resume.rs`).
                    } else if self.loaded.is_none() {
                        self.phase = Phase::Failed(why);
                    } else {
                        cx.emit(ReviewViewEvent::Say(
                            gitpoulpi_i18n::msg::review_view::load_failed(&why),
                        ));
                    }
                }
            }
            cx.notify();
        }
        self.drain_commits(cx);
        self.drain_wholes(cx);
        self.drain_recodes(cx);
        let done = self.call_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = done {
            self.call_rx = None;
            self.calling = false;
            match result {
                Ok(done) => self.apply(done, cx),
                Err(why) => {
                    crate::problem::report(cx, crate::problem::Source::Hosting, &why, None);
                    // The Finish box keeps the host's refusal in it, as it came, and the status row
                    // stays as it was (the terminal's `poll_call`: `dialog.message = Some(why)`), less
                    // the "sending..." the terminal only draws while the call is in flight.
                    if self.compose == Some(Compose::Finish) {
                        self.finish_error = Some(why);
                        if self.message.as_deref()
                            == Some(gitpoulpi_i18n::msg::review_view::SENDING.get())
                        {
                            self.message = None;
                        }
                    } else {
                        self.say(gitpoulpi_i18n::msg::review_view::call_failed(&why), cx);
                    }
                }
            }
            cx.notify();
        }
    }

    fn take_loaded(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        let keep = self.diff.read(cx).selected_index();
        let files: Vec<FileDiff> = if loaded.code_err.is_some() {
            // The code could not be read: the host's file list still shows, each file without its code,
            // as the terminal UI's file list comes from the host's half (`h.files`).
            loaded.host.files.iter().map(worker::bare_file).collect()
        } else {
            loaded.diffs.iter().map(|d| d.diff.clone()).collect()
        };
        self.files = Arc::new(files);
        let head = loaded.host.detail.head_sha.clone();
        // The target carries what the host says about the request.
        if self.target.source_branch.is_empty() {
            self.target.source_branch = loaded.host.detail.summary.source_branch.clone();
            self.target.target_branch = loaded.host.detail.summary.target_branch.clone();
        }
        if self.draft.head_sha != head {
            if !self.draft.comments.is_empty() && !self.draft.head_sha.is_empty() {
                cx.emit(ReviewViewEvent::Say(
                    gitpoulpi_i18n::msg::review_view::MOVED_SINCE
                        .get()
                        .to_string(),
                ));
            }
            self.draft.head_sha = head;
            self.save();
        }
        // Resolved threads start folded to one line, as the terminal UI's.
        for t in loaded.host.threads.iter().filter(|t| t.resolved) {
            self.folded.insert(t.id.clone());
        }
        // The whole-file layout reads the files at the request's head (the fetched one with a clone).
        let at = loaded.head_at();
        self.diff
            .update(cx, |d, cx| d.read_whole_from_owner(Some(at), cx));
        self.loaded = Some(loaded);
        self.phase = Phase::Ready;
        // The request was read again: so are its commits, when the page is open.
        self.reset_commits(cx);
        let files = self.files.clone();
        self.diff
            .update(cx, |d, cx| d.show(files, keep, DiffSource::Commit, cx));
        self.apply_goto(cx);
        self.land_resume(cx);
    }

    /// Writes the draft where the terminal UI reads it too (an empty one removes the entry).
    pub(crate) fn save(&mut self) {
        self.draft.ai = self.ai.to_session();
        self.store.save(&self.target, self.draft.clone());
    }

    // -- what is shown --------------------------------------------------------------------------------

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn target(&self) -> &ReviewTarget {
        &self.target
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn draft(&self) -> &ReviewDraft {
        &self.draft
    }

    pub fn loaded(&self) -> Option<&Loaded> {
        self.loaded.as_ref()
    }

    pub fn composing(&self) -> Option<&Compose> {
        self.compose.as_ref()
    }

    /// A comment box is open: the review's own, or the Overview conversation's (the Markdown editor's
    /// commands reach whichever it is).
    pub fn has_composer(&self, cx: &App) -> bool {
        self.compose.is_some() || self.conversation.read(cx).composing().is_some()
    }

    /// The keyboard is in the Overview conversation's comment box.
    pub fn conversation_composer_focused(&self, window: &Window, cx: &App) -> bool {
        self.conversation.read(cx).composer_focused(window, cx)
    }

    pub fn composer_text(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    pub fn is_busy(&self) -> bool {
        self.calling
    }

    pub fn diff(&self) -> &Entity<DiffPane> {
        &self.diff
    }

    pub fn verdict(&self) -> ReviewEvent {
        self.verdict
    }

    pub fn viewed_count(&self) -> usize {
        self.files
            .iter()
            .filter(|f| self.is_viewed(&f.path.to_string_lossy()))
            .count()
    }

    pub fn is_viewed(&self, path: &str) -> bool {
        self.draft.viewed.iter().any(|p| p == path)
    }

    /// The file the diff shows, as its path.
    pub fn current_path(&self, cx: &App) -> Option<String> {
        self.files
            .get(self.diff.read(cx).selected_index())
            .map(|f| f.path.to_string_lossy().into_owned())
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// The Overview's conversation (see [`Self::conversation`]).
    pub fn conversation(&self) -> &Entity<crate::panels::item::ItemView> {
        &self.conversation
    }

    /// What the view said last (its own status row).
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Why the request's code could not be read, when it could not (the host's half still shows).
    pub fn code_err(&self) -> Option<&str> {
        self.loaded.as_ref().and_then(|l| l.code_err.as_deref())
    }
}
