//! The item view: the conversation of an issue or a pull / merge request, in the centre of the window in
//! place of the Log. The model is the terminal UI's `item_view` (the shared `gitpoulpi_link::item_target`
//! names what is open; the reads and writes are in `worker`): the description, the timeline (comments,
//! reviews, code threads, events) with Load older, the posting identity, a composer for a new comment, a
//! reply, a quote or an edit, Open in browser and, for a request, Check out.
//!
//! Every mouse gesture has a key (the same keys the palette lists for the Conversation commands): Up /
//! Down select an entry, `r` replies, `Shift+Q` quotes, `c` writes a new comment, `m` loads older entries,
//! `o` opens the page, `e` and `d` edit and delete your own comment, `v` shows or hides events, `y`
//! copies the entry's link, F5 refreshes, Esc closes; on an entry with task boxes `Space` ticks the box the
//! keyboard is on and `T` moves to the next (`tasks`). The same commands are in the palette
//! (`palette.item_*`) and run through the one dispatcher.

#[cfg(feature = "ai")]
mod ai;
pub(crate) mod cards;
mod extras;
pub(crate) mod render;
mod tasks;
pub mod worker;
mod write;

use std::sync::{mpsc, Arc};

use gitpoulpi_app::palette::vocab::item::{ItemAvail, ItemCmd};
use gitpoulpi_hosting::conversation::{
    Comment, ConversationCaps, PostingIdentity, TimelineEntry, TimelinePage,
};
use gitpoulpi_hosting::PullRequestSummary;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::ClientFactory;
use gitpoulpi_link::item_target::ItemTarget;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::{
    actions, App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle,
    Focusable, KeyBinding, ScrollHandle, Subscription, Task, Window,
};

pub(crate) use extras::ask_open;
pub use extras::{Link, Mode as ComposerMode};
use worker::{Failure, Mode, Msg, Source};

actions!(
    gp_item,
    [
        Up, Down, Back, Reply, Quote, NewComment, Older, Browser, Edit, Delete, Events, CopyLink,
        Close, Refresh, NextUnread, Links, Diagram, Code, ToggleTask, NextTask
    ]
);

/// Key context of the timeline; the composer sits outside it so typing a letter there stays typing.
pub(crate) const CONTEXT: &str = "GpItem";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("r", Reply, Some(CONTEXT)),
        KeyBinding::new("shift-q", Quote, Some(CONTEXT)),
        KeyBinding::new("c", NewComment, Some(CONTEXT)),
        KeyBinding::new("m", Older, Some(CONTEXT)),
        KeyBinding::new("o", Browser, Some(CONTEXT)),
        KeyBinding::new("e", Edit, Some(CONTEXT)),
        KeyBinding::new("d", Delete, Some(CONTEXT)),
        KeyBinding::new("v", Events, Some(CONTEXT)),
        KeyBinding::new("y", CopyLink, Some(CONTEXT)),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("f5", Refresh, Some(CONTEXT)),
        KeyBinding::new("n", NextUnread, Some(CONTEXT)),
        KeyBinding::new("l", Links, Some(CONTEXT)),
        KeyBinding::new("alt-left", Back, Some(CONTEXT)),
        KeyBinding::new("g", Diagram, Some(CONTEXT)),
        KeyBinding::new("shift-g", Code, Some(CONTEXT)),
        // Only on an entry with task boxes: elsewhere the keys go on to the surface (`tasks`).
        KeyBinding::new("space", ToggleTask, Some(CONTEXT)),
        KeyBinding::new("shift-t", NextTask, Some(CONTEXT)),
    ]);
}

/// What the view tells the window.
pub enum ItemEvent {
    /// Leave the view.
    Close,
    Say(String),
    /// Check out the request (`number`) the view is about.
    Checkout(u64),
    /// A commit link of the conversation, with the repository here: reveal it in the Log (the terminal's
    /// `ItemEffect::ShowCommit`). The id is the (lower-case) prefix the text names.
    ShowCommit(String),
    /// Open the review of the request on the code of a thread (`Shift+G`).
    OpenCode(
        Box<gitpoulpi_link::review_model::ReviewTarget>,
        Box<gitpoulpi_app::palette::vocab::item::CodeRef>,
    ),
}

/// Where the view is in loading the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Ready,
    Failed(Failure),
}

/// What the composer is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compose {
    New,
    Reply {
        /// The comment answered.
        id: String,
        discussion: Option<String>,
        who: String,
    },
    Edit {
        id: String,
    },
}

/// The item the view came from: what Back returns to (the terminal's `Frame`).
struct Frame {
    target: ItemTarget,
    request: Option<PullRequestSummary>,
    phase: Phase,
    page: Option<TimelinePage>,
    caps: Option<ConversationCaps>,
    identity: Option<PostingIdentity>,
    cursor: Option<usize>,
    seen_at: Option<String>,
}

pub struct ItemView {
    /// The items waiting behind the one shown: a link followed in the view pushes, Back pops.
    stack: Vec<Frame>,
    /// The comment box was emptied by a finished send or a cancel: the next paint clears its text.
    clear_composer: bool,
    target: ItemTarget,
    /// The request's list row, for its branches and checks.
    request: Option<PullRequestSummary>,
    factory: Arc<dyn ClientFactory>,
    phase: Phase,
    page: Option<TimelinePage>,
    caps: Option<ConversationCaps>,
    identity: Option<PostingIdentity>,
    /// The last line of the view: what just happened (the terminal's footer message).
    message: Option<String>,
    show_events: bool,
    /// The selected entry, as an index into the entries shown.
    cursor: Option<usize>,
    composer: Entity<TextareaState>,
    /// What the last visit left as seen: the entries after it, by someone else, are unread.
    seen_at: Option<String>,
    /// What the composer shows: the text, its preview, or both.
    mode: ComposerMode,
    compose: Option<Compose>,
    /// What the comment being edited said (the box is dirty when it differs).
    edit_original: String,
    internal: bool,
    sending: bool,
    /// Loading the entries before the first one.
    loading_older: bool,
    /// The saved copy is on show because the host could not be reached: when it was saved (Unix seconds,
    /// 0 when unknown) and why (empty while the host has not answered yet). The terminal UI's `Offline`.
    offline: Option<(i64, String)>,
    /// A line above the timeline: the host asked to slow down, or a refresh failed (the terminal UI's
    /// `notice`).
    notice: Option<String>,
    read_rx: Option<mpsc::Receiver<Msg>>,
    write_rx: Option<mpsc::Receiver<Result<(), String>>>,
    /// The task box the keyboard is on: the selected item it belongs to (`None`: the opening) and its
    /// place among that item's boxes (`tasks`).
    task_at: Option<(Option<usize>, usize)>,
    /// A task tick is on its way out: the page as it was before the box was shown flipped.
    task_backup: Option<Option<TimelinePage>>,
    /// The host announced a change while a read was running: read once more when it ends.
    reread: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
    _pump: Option<Task<()>>,
    _subs: Vec<Subscription>,
    /// The session the window's requests run in; `None` derives it from the repository.
    #[cfg_attr(not(feature = "ai"), allow(dead_code))]
    session: Option<String>,
    /// Shown inside the review's Overview (the terminal's `ItemView::open_embedded`): no title, bar or
    /// footer of its own (the review has them), its messages go to the review, a link to an item or a
    /// commit is asked as an address, and Esc closes the review.
    embedded: bool,
    /// The "Write with AI" panel of the comment box (made when it first opens).
    #[cfg(feature = "ai")]
    ai: Option<Entity<crate::ai::write::WriteAi>>,
    #[cfg(feature = "ai")]
    _ai_sub: Option<Subscription>,
}

impl EventEmitter<ItemEvent> for ItemView {}

/// A build without AI has no helper: the palette's two rows find no text box with one.
#[cfg(not(feature = "ai"))]
impl ItemView {
    pub fn set_session(&mut self, _: String) {}

    pub fn composer_avail(
        &self,
        _: &App,
    ) -> Option<gitpoulpi_app::palette::vocab::composer::ComposerAvail> {
        None
    }

    pub fn run_composer(
        &mut self,
        _: gitpoulpi_app::palette::vocab::composer::ComposerCmd,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    fn dismiss_ai(&mut self, _: &mut Context<Self>) {}

    fn ai_panel_element(&self) -> Option<gpui_kit::AnyElement> {
        None
    }

    fn ai_button(
        &self,
        _: &crate::theme::Skin,
        _: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        None
    }

    pub fn ai_focused(&self, _: &Window, _: &App) -> bool {
        false
    }

    pub(crate) fn ai_escape(&mut self, _: &mut Window, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for ItemView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ItemView {
    pub fn new(
        target: ItemTarget,
        request: Option<PullRequestSummary>,
        factory: Arc<dyn ClientFactory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder(msg::item_view::COMPOSER_PLACEHOLDER.get())
        });
        crate::hints::follow_area(
            &composer,
            || msg::item_view::COMPOSER_PLACEHOLDER.get().to_string(),
            cx,
        );
        let subs = vec![cx.subscribe_in(
            &composer,
            window,
            |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter {
                    secondary: true, ..
                } => this.send(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )];
        let seen_at = Self::load_seen(&target);
        let mut this = Self {
            stack: Vec::new(),
            clear_composer: false,
            target,
            request,
            factory,
            phase: Phase::Loading,
            page: None,
            caps: None,
            identity: None,
            message: None,
            show_events: true,
            cursor: None,
            composer,
            seen_at,
            mode: ComposerMode::default(),
            compose: None,
            edit_original: String::new(),
            internal: false,
            sending: false,
            loading_older: false,
            offline: None,
            notice: None,
            read_rx: None,
            write_rx: None,
            task_at: None,
            task_backup: None,
            reread: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _pump: None,
            _subs: subs,
            session: None,
            embedded: false,
            #[cfg(feature = "ai")]
            ai: None,
            #[cfg(feature = "ai")]
            _ai_sub: None,
        };
        this.read(Mode::Open);
        this.start_pump(cx);
        this
    }

    /// The conversation inside the review's Overview (see [`Self::embedded`]).
    pub fn embed(&mut self) {
        self.embedded = true;
    }

    pub fn is_embedded(&self) -> bool {
        self.embedded
    }

    fn source(&self) -> Source {
        Source {
            integration: self.target.integration.clone(),
            all: self.target.all.clone(),
            project: self.target.project.clone(),
            key: self.target.key.clone(),
        }
    }

    fn read(&mut self, mode: Mode) {
        let cache_dir = self.target.repo_root.as_deref().and_then(|root| {
            gitpoulpi_link::repo_state_path::repo_state_path(root)
                .parent()
                .map(std::path::PathBuf::from)
        });
        self.read_rx = Some(worker::start(
            self.factory.clone(),
            self.source(),
            cache_dir,
            mode,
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
        let mut changed = false;
        let msgs: Vec<Msg> = self
            .read_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for m in msgs {
            changed = true;
            match m {
                // The saved copy shows until the host answers (and stays when it cannot).
                Msg::Cached(page, saved_at) => {
                    if self.page.is_none() {
                        self.page = Some(*page);
                        self.phase = Phase::Ready;
                        self.offline = Some((saved_at, String::new()));
                    }
                }
                Msg::Caps(caps) => {
                    self.caps = Some(caps);
                    self.ensure_composer();
                }
                Msg::Fresh(page) => {
                    // The opening stays the selected item until the user moves (the terminal's
                    // `sel: 0`): no entry is picked for them.
                    self.page = Some(*page);
                    self.phase = Phase::Ready;
                    self.offline = None;
                    self.notice = None;
                }
                Msg::Older(older) => {
                    self.loading_older = false;
                    if let Some(page) = self.page.as_mut() {
                        let added = older.entries.len();
                        let kept = std::mem::take(&mut page.entries);
                        page.entries = older.entries;
                        page.entries.extend(kept);
                        page.older = older.older;
                        // The entries came in before the first one: the cursor keeps its entry.
                        self.cursor = self.cursor.map(|c| c + added);
                    }
                }
                Msg::Identity(Ok(identity)) => self.identity = Some(identity),
                Msg::Identity(Err(_)) => {}
                Msg::Failed(f) => {
                    self.loading_older = false;
                    // As the terminal UI's `Conversation::failed`: with a page on show, an unreachable host
                    // turns the saved copy's banner on, any other failure is the notice line.
                    match f {
                        _ if self.page.is_none() => self.phase = Phase::Failed(f),
                        worker::Failure::Offline(why) => {
                            let saved_at = self.offline.as_ref().map_or(0, |o| o.0);
                            self.offline = Some((saved_at, why));
                        }
                        other => self.notice = Some(other.text().to_string()),
                    }
                }
                Msg::Done => {
                    self.read_rx = None;
                    if std::mem::take(&mut self.reread) {
                        self.read(Mode::Refresh);
                    }
                    break;
                }
            }
        }
        let done = self.write_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = done {
            changed = true;
            self.write_rx = None;
            self.sending = false;
            if self.task_backup.is_some() {
                self.task_done(result, cx);
                cx.notify();
                return;
            }
            match result {
                Ok(()) => {
                    self.compose = None;
                    self.ensure_composer();
                    self.clear_composer = true;
                    self.dismiss_ai(cx);
                    self.internal = false;
                    self.read(Mode::Refresh);
                }
                Err(why) => cx.emit(ItemEvent::Say(why)),
            }
        }
        if changed {
            cx.notify();
        }
    }

    // -- what is shown ----------------------------------------------------------------------------------

    /// The offline banner's words while the saved copy is on show because the host cannot be reached (the
    /// terminal UI's `paint.rs` banner): "Offline: showing the copy saved 5 min ago (...)".
    pub fn offline_banner(&self) -> Option<String> {
        let (saved_at, why) = self.offline.as_ref().filter(|(_, why)| !why.is_empty())?;
        let why = why.replace(['\n', '\r'], " ");
        Some(if *saved_at > 0 {
            let age = conversation_age(gitpoulpi_link::conversation_cache::now() - saved_at);
            msg::item_view::offline_banner(&age, &why)
        } else {
            msg::item_view::offline_banner_unknown(&why)
        })
    }

    /// The notice line above the timeline (a refresh failed, the host asked to slow down).
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn target(&self) -> &ItemTarget {
        &self.target
    }

    pub fn request(&self) -> Option<&PullRequestSummary> {
        self.request.as_ref()
    }

    pub fn page(&self) -> Option<&TimelinePage> {
        self.page.as_ref()
    }

    pub fn caps(&self) -> Option<&ConversationCaps> {
        self.caps.as_ref()
    }

    pub fn identity(&self) -> Option<&PostingIdentity> {
        self.identity.as_ref()
    }

    pub fn has_older(&self) -> bool {
        self.page.as_ref().is_some_and(|p| p.older.is_some())
    }

    /// How many entries "Load older" would bring, when the host said how many there are: its total less the
    /// entries held (the terminal UI's `older_count`). `None`: unknown, or nothing left.
    pub fn older_count(&self) -> Option<u32> {
        let page = self.page.as_ref()?;
        page.total_hint
            .map(|t| t.saturating_sub(page.entries.len() as u32))
            .filter(|n| *n > 0)
    }

    /// The comment box docks open as a new comment as soon as the host takes comments (the terminal's
    /// `ensure_composer`); it goes back to that after a send, a cancel and a link followed.
    pub(super) fn ensure_composer(&mut self) {
        if self.compose.is_none() && self.caps.as_ref().is_some_and(|c| c.comment) {
            self.compose = Some(Compose::New);
        }
    }

    pub fn composing(&self) -> Option<&Compose> {
        self.compose.as_ref()
    }

    pub fn composer_text(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    pub fn is_sending(&self) -> bool {
        self.sending
    }

    /// The last line's message (what just happened), if any.
    pub fn last_message(&self) -> Option<String> {
        self.message.clone()
    }

    pub fn shows_events(&self) -> bool {
        self.show_events
    }

    /// The timeline entries shown (events hidden on request), oldest first.
    pub fn shown(&self) -> Vec<&TimelineEntry> {
        self.page
            .as_ref()
            .map(|p| {
                p.entries
                    .iter()
                    .filter(|e| self.show_events || !matches!(e, TimelineEntry::Event(_)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The comment of the selected entry (a thread: its last comment).
    pub fn selected_comment(&self) -> Option<&Comment> {
        let entry = self.shown().get(self.cursor?).copied()?;
        match entry {
            TimelineEntry::Comment(c) => Some(c),
            TimelineEntry::Thread(t) => t.comments.last(),
            _ => None,
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.cursor
    }

    fn mine(&self, c: &Comment) -> bool {
        self.identity
            .as_ref()
            .and_then(|i| i.authored(&c.author))
            .unwrap_or(false)
    }

    // -- the commands -----------------------------------------------------------------------------------

    /// What the palette needs to know to gray a Conversation command out.
    pub fn avail(&self, cx: &App) -> ItemAvail {
        let caps = self.caps.as_ref();
        let loaded = self.page.is_some();
        let composer = caps.is_some_and(|c| c.comment);
        let sel = self.selected_comment();
        let reply_why = if !composer {
            Some(msg::item_view::WHY_NO_COMMENT.get())
        } else if sel.is_none() && !self.opening_selected() {
            Some(msg::item_view::WHY_NO_REPLY.get())
        } else {
            None
        };
        let editable = |allowed: bool, why: &'static str| match sel {
            _ if !allowed => Some(why),
            Some(c) if self.mine(c) && c.can_edit != Some(false) => None,
            _ => Some(msg::item_view::WHY_NOT_YOURS.get()),
        };
        let empty = self.composer.read(cx).value().trim().is_empty();
        ItemAvail {
            loaded,
            has_back: !self.stack.is_empty(),
            has_older: self.has_older(),
            has_unread: self.has_unread(),
            has_links: !self.selected_links().is_empty(),
            has_diagram: self.selected_links().iter().any(|l| l.diagram.is_some()),
            code: self.code_why(),
            has_url: sel.is_some_and(|c| c.web_url.is_some()) || !self.target.web_url.is_empty(),
            reply: reply_why,
            quote: reply_why,
            edit: editable(
                caps.is_some_and(|c| c.edit_own),
                msg::item_view::WHY_NO_EDIT.get(),
            ),
            delete: editable(
                caps.is_some_and(|c| c.delete_own),
                msg::item_view::WHY_NO_DELETE.get(),
            ),
            send: if !composer {
                Some(msg::item_view::WHY_NO_COMMENT.get())
            } else if self.offline_banner().is_some() {
                // The host cannot be reached: nothing can be sent (the terminal UI's `WHY_OFFLINE`).
                Some(msg::item_view::WHY_OFFLINE.get())
            } else if empty {
                Some(msg::item_view::WHY_EMPTY.get())
            } else {
                None
            },
            internal: caps
                .is_some_and(|c| c.internal_notes)
                .then_some(())
                .map_or(Some(msg::item_view::WHY_NO_COMMENT.get()), |_| None),
            has_events: caps.is_some_and(|c| c.events),
            split_fits: true,
            composer,
            task: self.focused_task_reason(),
            has_tasks: self.focused_task().is_some(),
        }
    }

    /// Runs a Conversation command. `false` for one this view does not implement.
    pub fn run_cmd(&mut self, cmd: ItemCmd, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match cmd {
            ItemCmd::Close => self.request_close(window, cx),
            ItemCmd::Back => self.back(cx),
            ItemCmd::Refresh => self.refresh(cx),
            ItemCmd::LoadOlder => self.load_older(cx),
            ItemCmd::PrevEntry => self.move_cursor(-1, cx),
            ItemCmd::NextEntry => self.move_cursor(1, cx),
            ItemCmd::Reply => self.start_reply(false, window, cx),
            ItemCmd::Quote => self.start_reply(true, window, cx),
            ItemCmd::NewComment => self.start_new(window, cx),
            ItemCmd::CopyLink => self.copy_link(cx),
            ItemCmd::CopyText => self.copy_text(cx),
            ItemCmd::OpenBrowser => self.open_browser(cx),
            ItemCmd::Edit => self.start_edit(window, cx),
            ItemCmd::Delete => self.delete_selected(window, cx),
            ItemCmd::ToggleEvents => self.toggle_events(cx),
            ItemCmd::Send => self.send(window, cx),
            ItemCmd::ToggleInternal => self.toggle_internal(cx),
            ItemCmd::NextUnread => self.next_unread(cx),
            ItemCmd::Links => self.open_links(window, cx),
            ItemCmd::OpenDiagram => self.open_diagram(window, cx),
            ItemCmd::OpenCode => self.open_code(cx),
            ItemCmd::TogglePreview => self.toggle_preview(cx),
            ItemCmd::ToggleSplit => self.toggle_split(cx),
            ItemCmd::ToggleTask => {
                if !self.toggle_focused_task(cx) {
                    self.say(msg::item_view::WHY_NO_TASK.get().to_string(), cx);
                }
            }
            ItemCmd::NextTask => {
                if !self.next_task(cx) {
                    self.say(msg::item_view::WHY_NO_TASK.get().to_string(), cx);
                }
            }
        }
        true
    }

    pub(super) fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.message = Some(text.clone());
        cx.emit(ItemEvent::Say(text));
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.read_rx.is_some() {
            return;
        }
        self.read(Mode::Refresh);
        self.say(msg::item_view::REFRESHING.get().to_string(), cx);
        cx.notify();
    }

    /// Reads the conversation again without a word: the review that embeds it has said what happened
    /// (a posted review, a reply), which "Refreshing..." would cover.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.read_rx.is_none() {
            self.read(Mode::Refresh);
            cx.notify();
        } else {
            self.reread = true;
        }
    }

    /// Another window or session wrote to an item (the "hosting changed" notification): this one is read
    /// again when it is the item shown. `true` when it was.
    pub fn on_hosting_changed(
        &mut self,
        change: &gitpoulpi_ipc::HostingChangeArgs,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.target.is(change) {
            return false;
        }
        self.reload(cx);
        true
    }

    pub fn load_older(&mut self, cx: &mut Context<Self>) {
        let Some(cursor) = self.page.as_ref().and_then(|p| p.older.clone()) else {
            return self.say(msg::item_view::WHY_NO_OLDER.get().to_string(), cx);
        };
        if self.read_rx.is_some() {
            return;
        }
        self.loading_older = true;
        self.read(Mode::Older(cursor));
        cx.notify();
    }

    pub fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.message = None;
        let n = self.shown().len();
        if n == 0 {
            return;
        }
        // The opening is the item before the first entry (`cursor` `None`), as in the terminal UI's list.
        let at = match self.cursor {
            None if delta < 0 => return,
            None => 0,
            Some(c) if c as isize + delta < 0 => {
                self.cursor = None;
                return cx.notify();
            }
            Some(c) => (c as isize + delta).min(n as isize - 1) as usize,
        };
        self.select(at, cx);
    }

    /// The opening (the description) is the selected item: nothing below it is.
    pub fn opening_selected(&self) -> bool {
        self.cursor.is_none() && self.page.is_some()
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.cursor = Some(ix);
        cx.notify();
    }

    /// Selects the opening (the description), the item above the first entry.
    pub fn select_opening(&mut self, cx: &mut Context<Self>) {
        self.cursor = None;
        cx.notify();
    }

    pub fn toggle_events(&mut self, cx: &mut Context<Self>) {
        self.show_events = !self.show_events;
        self.cursor = None;
        cx.notify();
    }

    fn toggle_internal(&mut self, cx: &mut Context<Self>) {
        if self.caps.as_ref().is_some_and(|c| c.internal_notes) {
            self.internal = !self.internal;
        } else {
            self.say(msg::item_view::WHY_NO_COMMENT.get().to_string(), cx);
        }
        cx.notify();
    }

    fn url_of_selection(&self) -> Option<String> {
        self.selected_comment()
            .and_then(|c| c.web_url.clone())
            .or_else(|| Some(self.target.web_url.clone()).filter(|u| !u.is_empty()))
    }

    pub fn open_browser(&mut self, cx: &mut Context<Self>) {
        match Some(self.target.web_url.clone()).filter(|u| !u.is_empty()) {
            Some(url) => {
                cx.open_url(&url);
                self.say(msg::hosting_ui::opened_in_browser(&url), cx);
            }
            None => self.say(msg::item_view::WHY_NO_URL.get().to_string(), cx),
        }
    }

    pub fn copy_link(&mut self, cx: &mut Context<Self>) {
        match self.url_of_selection() {
            Some(url) => {
                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                self.say(msg::input::copied(msg::item_view::NOUN_LINK.get(), url), cx);
            }
            None => self.say(msg::item_view::WHY_NO_URL.get().to_string(), cx),
        }
    }

    fn copy_text(&mut self, cx: &mut Context<Self>) {
        match self.selected_comment().map(|c| c.body.text.clone()) {
            Some(text) => {
                let preview: String = text.chars().take(24).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.say(
                    msg::input::copied(msg::item_view::NOUN_LINK.get(), preview),
                    cx,
                );
            }
            None => self.say(msg::item_view::WHY_NO_REPLY.get().to_string(), cx),
        }
    }
}

/// `3 min`, `2 h`, `4 days`: how old a saved copy is (the terminal UI's `conversation_ui::age`).
fn conversation_age(secs: i64) -> String {
    use gitpoulpi_i18n::msg::item_view as m;
    let secs = secs.max(0);
    if secs < 90 {
        m::AGE_NOW.get().to_string()
    } else if secs < 90 * 60 {
        m::age_minutes((secs / 60) as u64)
    } else if secs < 36 * 3600 {
        m::age_hours((secs / 3600) as u64)
    } else {
        m::age_days((secs / 86_400) as u64)
    }
}
