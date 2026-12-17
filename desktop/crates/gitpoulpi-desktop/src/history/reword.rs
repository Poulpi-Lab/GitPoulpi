//! "Edit commit message..." and "Amend...": the popup that edits a commit's message and, in the amend
//! scopes, its author name, email and date; and the questions asked before it opens.
//!
//! Message scope applies as `Action::Reword`, every other scope as `Action::AmendCommit` with just the fields
//! that changed; each is one undo entry and never touches the index or the working tree. A commit that is
//! already on the branch's upstream shows an amber warning on the first Apply and the button turns into
//! "Rewrite anyway" (the force push the branch will need is the user's to make). A commit that is not on the
//! checked-out branch asks what to do instead of refusing: check out a branch that holds it, rewrite the
//! history, or make a branch.

use crate::commands::dialog_badges::NavSpot as _;
use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::reword_ui::AmendScope;
use gitpoulpi_core::domain::{normalize_reword_message, CommitAmend, Oid, RewordRefusal};
use gitpoulpi_i18n::msg::{self, reword_ui as t};
use gitpoulpi_link::Action;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

use super::facts::{self, short, Block};
use super::message::{FieldNews, MessageFields};
use crate::agent_view::proposal::Mark;
use crate::commands::status;
use crate::daemon::Shared;
use crate::dialogs::{self, Choice, Spec};
use crate::movable::FrameFill as _;
use crate::theme::Skin;
use gitpoulpi_app::reword::AmendSeed;

/// The key context of the popup: the interceptor resolves `reword.*` chords in it.
pub const CONTEXT: &str = "GpReword";

struct Open(WeakEntity<RewordView>);
impl Global for Open {}

/// What a `reword.*` key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewordCmd {
    Apply,
    Deeper,
}

/// The author's date as the Amend popup shows and parses it (the shared text, in English).
pub fn author_date_text(timestamp: i64) -> String {
    gitpoulpi_app::reword::author_date_text(timestamp, true)
}

struct Author {
    name: Entity<InputState>,
    email: Entity<InputState>,
    date: Entity<InputState>,
    original: [String; 3],
}

/// What a popup embedded in the interactive rebase's Reword row hands its message to (the terminal UI's
/// `RewordForm::embedded`): the plan row takes the text, nothing is sent to the daemon.
type EmbeddedApply = Box<dyn FnOnce(String, &mut Window, &mut App)>;

struct Embedded {
    apply: Option<EmbeddedApply>,
    /// Cleared when the popup goes away, applied or not.
    open: std::rc::Rc<std::cell::Cell<bool>>,
}

pub struct RewordView {
    embedded: Option<Embedded>,
    /// The message the popup opened with, trimmed: `changed` compares against it.
    baseline: String,
    /// Esc was pressed on an edited message: the status line asks to discard, a second Esc closes.
    discarding: bool,
    seed: AmendSeed,
    scope: AmendScope,
    original: String,
    fields: MessageFields,
    author: Option<Author>,
    /// Apply was pressed once on a pushed commit: the next press rewrites.
    confirming: bool,
    error: Option<String>,
    /// An agent's proposal filled the popup in: it hears what the user applies.
    proposal: Option<Mark>,
    backend: Shared,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl RewordView {
    fn new(
        backend: Shared,
        seed: AmendSeed,
        scope: AmendScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let scope = if scope == AmendScope::Message {
            AmendScope::Message
        } else {
            AmendScope::All
        };
        let (fields, mut subs) = MessageFields::new(
            &seed.reword.message,
            window,
            cx,
            |this: &mut RewordView, news, window, cx| match news {
                FieldNews::Changed => this.edited(cx),
                FieldNews::SummaryEnter => this.fields.focus_description(window, cx),
                FieldNews::Apply => this.apply(window, cx),
            },
        );
        let author = (scope == AmendScope::All).then(|| {
            let make = |text: String,
                        subs: &mut Vec<Subscription>,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
                let input = cx.new(|cx| {
                    let mut s = InputState::new(window, cx);
                    s.set_value(text, window, cx);
                    s
                });
                subs.push(cx.subscribe_in(
                    &input,
                    window,
                    |this: &mut RewordView, _, ev: &InputEvent, window, cx| match ev {
                        InputEvent::Change => this.edited(cx),
                        InputEvent::PressEnter { .. } => this.apply(window, cx),
                        _ => {}
                    },
                ));
                input
            };
            let date = author_date_text(seed.timestamp);
            let original = [
                seed.author_name.clone(),
                seed.author_email.clone(),
                date.clone(),
            ];
            Author {
                name: make(seed.author_name.clone(), &mut subs, window, cx),
                email: make(seed.author_email.clone(), &mut subs, window, cx),
                date: make(date, &mut subs, window, cx),
                original,
            }
        });
        Self {
            embedded: None,
            baseline: seed.reword.message.trim().to_string(),
            discarding: false,
            original: seed.reword.message.clone(),
            seed,
            scope,
            fields,
            author,
            confirming: false,
            error: None,
            proposal: None,
            backend,
            focus: cx.focus_handle(),
            _subs: subs,
        }
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.confirming = false;
        self.discarding = false;
        cx.notify();
    }

    /// The message or an author field differs from what the popup opened with.
    fn changed(&self, cx: &App) -> bool {
        if self.fields.text(cx).trim() != self.baseline {
            return true;
        }
        match (&self.author, self.author_values(cx)) {
            (Some(a), Some(now)) => now.iter().zip(&a.original).any(|(now, then)| now != then),
            _ => false,
        }
    }

    /// Esc, Cancel, the cross or a click outside: `true` when the popup may close. A pushed commit's
    /// confirmation is backed out of first; an edited message is asked about once, in the status line (a
    /// second Esc discards, any other key keeps editing), as in the terminal UI.
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let close = self.close_wanted(window, cx);
        if close {
            if let Some(e) = &self.embedded {
                e.open.set(false);
            }
        }
        close
    }

    fn close_wanted(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.discarding {
            return true;
        }
        if self.confirming {
            self.confirming = false;
            self.fields.focus_summary(window, cx);
            cx.notify();
            return false;
        }
        if self.changed(cx) {
            self.discarding = true;
            cx.notify();
            return false;
        }
        true
    }

    /// The popup is asking to discard (tests).
    pub fn discarding(&self) -> bool {
        self.discarding
    }

    /// The message-only popup has no author fields and offers no deeper rewrite.
    pub fn scope(&self) -> AmendScope {
        self.scope
    }

    /// Which message field has the keyboard (`Description` or `Summary`; tests).
    pub fn focused_message_field(
        &self,
        window: &Window,
        cx: &App,
    ) -> gitpoulpi_app::palette::vocab::reword_ui::AmendField {
        use gitpoulpi_app::palette::vocab::reword_ui::AmendField as F;
        if self
            .fields
            .description
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            F::Description
        } else {
            F::Summary
        }
    }

    pub fn commit(&self) -> Oid {
        self.seed.reword.commit
    }

    /// The error under the fields, if any (tests).
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The pushed warning is armed (tests).
    pub fn confirming(&self) -> bool {
        self.confirming
    }

    /// The message the fields hold now.
    pub fn message(&self, cx: &App) -> String {
        self.fields.text(cx)
    }

    /// Types `message` into the fields (as if typed: it takes a pending confirmation back).
    pub fn set_message(&mut self, message: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.set(message, window, cx);
        self.edited(cx);
    }

    /// Marks the popup as an agent's proposal, its fields set to `message`. Nothing is applied: the user's own
    /// Apply is the only confirm.
    pub fn propose(
        &mut self,
        mark: Mark,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fields.set(message, window, cx);
        mark.set_proposed(&self.fields.text(cx));
        self.proposal = Some(mark);
        self.edited(cx);
    }

    /// Types an author name (tests).
    pub fn set_author_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(a) = &self.author {
            a.name
                .update(cx, |s, cx| s.set_value(name.to_string(), window, cx));
        }
    }

    fn author_values(&self, cx: &App) -> Option<[String; 3]> {
        self.author.as_ref().map(|a| {
            [
                a.name.read(cx).value().to_string(),
                a.email.read(cx).value().to_string(),
                a.date.read(cx).value().to_string(),
            ]
        })
    }

    /// What the popup would change: the message when it differs from the commit's, each author field that
    /// differs from what it opened with.
    fn amend_request(&self, cx: &App) -> CommitAmend {
        let mut amend = CommitAmend::default();
        let text = self.fields.text(cx);
        if normalize_reword_message(&text) != normalize_reword_message(&self.original) {
            amend.message = Some(text);
        }
        if let (Some(a), Some([name, email, date])) = (&self.author, self.author_values(cx)) {
            let changed = |now: String, then: &String| (now != *then).then_some(now);
            amend.author_name = changed(name, &a.original[0]);
            amend.author_email = changed(email, &a.original[1]);
            amend.author_date = changed(date, &a.original[2]);
        }
        amend
    }

    /// Apply: refuses an empty or unchanged message in place, asks once more for a pushed commit, and
    /// otherwise sends the action and closes.
    pub fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fields.text(cx);
        if normalize_reword_message(&text).is_none() {
            return self.refuse(t::ERR_EMPTY.get(), cx);
        }
        if let Some(mut embedded) = self.embedded.take() {
            // The plan row takes the text; there is nothing to compare it with and nothing to send.
            if let Some(apply) = embedded.apply.take() {
                window.close_dialog(cx);
                window.defer(cx, move |window, cx| apply(text, window, cx));
            }
            return;
        }
        let amend = self.amend_request(cx);
        if amend == CommitAmend::default() {
            let why = if self.scope == AmendScope::Message {
                t::ERR_UNCHANGED
            } else {
                t::ERR_NOTHING_CHANGED
            };
            return self.refuse(why.get(), cx);
        }
        if let Err(refusal) = amend.resolve() {
            let why = match refusal {
                RewordRefusal::InvalidIdentity => t::ERR_IDENTITY,
                RewordRefusal::InvalidDate => t::ERR_DATE,
                _ => t::ERR_EMPTY,
            };
            return self.refuse(why.get(), cx);
        }
        if self.seed.reword.pushed_to.is_some() && !self.confirming {
            self.confirming = true;
            cx.notify();
            return;
        }
        let message_only = amend.author_name.is_none()
            && amend.author_email.is_none()
            && amend.author_date.is_none();
        let sha = short(self.seed.reword.commit);
        let (action, said) = if message_only && self.scope == AmendScope::Message {
            let said = match &self.seed.reword.pushed_to {
                Some(up) => t::submitted_pushed(&sha, up),
                None => t::submitted(&sha),
            };
            (
                Action::Reword {
                    commit: self.seed.reword.commit,
                    message: text,
                },
                said,
            )
        } else {
            (
                Action::AmendCommit {
                    commit: self.seed.reword.commit,
                    amend: Box::new(amend),
                },
                t::submitted_amend(&sha),
            )
        };
        if let Some(mark) = &self.proposal {
            mark.confirm(&self.fields.text(cx));
        }
        self.backend.submit(action);
        window.close_dialog(cx);
        status::set(cx, said);
    }

    fn refuse(&mut self, why: &str, cx: &mut Context<Self>) {
        self.error = Some(why.to_string());
        cx.notify();
    }

    /// "Modify History Deeper...": closes the popup and opens the rewrite workbench from this commit.
    pub fn deeper(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.deeper_available() {
            return;
        }
        let commit = self.seed.reword.commit;
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            super::open_rewrite_from(commit, window, cx);
        });
    }

    pub fn deeper_available(&self) -> bool {
        cfg!(feature = "history-rewrite")
            && self.scope == AmendScope::All
            && self.embedded.is_none()
    }

    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.request_close(window, cx) {
            return;
        }
        let said = if self.scope == AmendScope::Message {
            msg::input::EDIT_MESSAGE_CANCELED.get()
        } else {
            msg::input::AMEND_CANCELED.get()
        };
        window.close_dialog(cx);
        if self.embedded.is_none() {
            status::set(cx, said);
        }
    }
}

impl Drop for RewordView {
    fn drop(&mut self) {
        if let Some(e) = &self.embedded {
            e.open.set(false);
        }
    }
}

impl Focusable for RewordView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let _ = &self.focus;
        self.fields.focus_handle(cx)
    }
}

impl Render for RewordView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let amend = self.scope == AmendScope::All;
        let title = if amend {
            t::TITLE_AMEND.get()
        } else {
            t::TITLE.get()
        };
        let button = |id: &'static str, label: String, primary: bool| {
            div()
                .id(id)
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .when(primary, |d| crate::theme::primary_button(d, &skin))
                .child(label)
                .nav_spot()
        };
        // The labels share one column, as wide as the longest (the terminal UI's author block).
        let label_w = {
            let size = window.rem_size() * 0.75;
            [
                t::LABEL_AUTHOR_NAME.get(),
                t::LABEL_AUTHOR_EMAIL.get(),
                t::LABEL_AUTHOR_DATE.get(),
            ]
            .iter()
            .map(|l| {
                let run = gpui_kit::TextRun {
                    len: l.len(),
                    font: window.text_style().font(),
                    color: gpui_kit::Hsla::default(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                window
                    .text_system()
                    .shape_line(l.to_string().into(), size, &[run], None)
                    .width
            })
            .fold(gpui_kit::px(0.0), |a, w| if w > a { w } else { a })
                + zpx(8.0)
        };
        let author_row = |label: &'static str, input: &Entity<InputState>| {
            h_flex()
                .gap_1()
                .items_center()
                .child(
                    div()
                        .flex_none()
                        .w(label_w)
                        .text_xs()
                        .text_color(skin.muted)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(Input::new(input)).nav_spot())
        };
        // The status line, one row as in the terminal UI: the discard question, an error, the force-push
        // confirmation, or the keys.
        let (status_id, status_text, status_color) = if self.discarding {
            (
                "reword-discard",
                t::DISCARD_HINT.get().to_string(),
                skin.warning,
            )
        } else if let Some(why) = self.error.clone() {
            ("reword-error", why, skin.danger)
        } else if self.confirming {
            (
                "reword-confirm",
                t::confirm_hint(
                    gitpoulpi_app::keymap::current()
                        .shown(gitpoulpi_app::keymap::Action::RewordApply),
                ),
                skin.warning,
            )
        } else {
            (
                "reword-keys",
                t::keys_hint(
                    gitpoulpi_app::keymap::current()
                        .shown(gitpoulpi_app::keymap::Action::RewordApply),
                ),
                skin.muted,
            )
        };
        let (m_apply, m_cancel, m_deeper) = (me.clone(), me.clone(), me.clone());
        v_flex()
            .key_context(CONTEXT)
            // Any key but Esc takes the discard question back (the terminal UI's rule).
            .capture_key_down(cx.listener(|this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                if this.discarding && ev.keystroke.key != "escape" {
                    this.discarding = false;
                    cx.notify();
                }
            }))
            .w_full()
            .fills_frame()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(format!(
                        "{}{}",
                        title.trim(),
                        self.proposal.as_ref().map_or(String::new(), |m| format!(
                            " {} {}",
                            crate::agent_view::SPARK,
                            msg::ui_intent::proposed_by(m.client())
                        ))
                    )),
            )
            .when_some(self.seed.reword.pushed_to.clone(), |d, upstream| {
                d.child(
                    div()
                        .id("reword-pushed")
                        .debug_selector(|| "reword-pushed".to_string())
                        .text_sm()
                        .text_color(skin.warning)
                        .child(SharedString::from(t::pushed_warning(upstream))),
                )
            })
            .child(self.fields.render(
                msg::composer::SUMMARY.get().to_string(),
                msg::composer::DESCRIPTION.get().to_string(),
                cx,
            ))
            .when_some(self.author.as_ref(), |d, a| {
                d.child(
                    v_flex()
                        .gap_2()
                        .child(author_row(t::LABEL_AUTHOR_NAME.get(), &a.name))
                        .child(author_row(t::LABEL_AUTHOR_EMAIL.get(), &a.email))
                        .child(author_row(t::LABEL_AUTHOR_DATE.get(), &a.date)),
                )
            })
            .child(
                div()
                    .id(status_id)
                    .debug_selector(move || status_id.to_string())
                    .text_sm()
                    .text_color(status_color)
                    .child(status_text),
            )
            .child(
                h_flex()
                    .gap_2()
                    .when(self.deeper_available(), |d| {
                        d.child(
                            button(
                                "reword-deeper",
                                format!(
                                    "{} {}",
                                    t::MODIFY_DEEPER.get(),
                                    gitpoulpi_app::keymap::current()
                                        .shown(gitpoulpi_app::keymap::Action::RewordDeeper)
                                ),
                                false,
                            )
                            .on_click(move |_, window, cx| {
                                let _ = m_deeper.update(cx, |t, cx| t.deeper(window, cx));
                            }),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        button(
                            "reword-cancel",
                            msg::dialog::CANCEL.get().to_string(),
                            false,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = m_cancel.update(cx, |t, cx| t.cancel(window, cx));
                        }),
                    )
                    .child(
                        button(
                            "reword-apply",
                            if self.confirming {
                                t::APPLY_CONFIRM.get()
                            } else if amend {
                                t::APPLY_AMEND.get()
                            } else {
                                t::APPLY.get()
                            }
                            .to_string(),
                            true,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = m_apply.update(cx, |t, cx| t.apply(window, cx));
                        }),
                    ),
            )
    }
}

/// Opens the popup on `seed`.
pub fn open_form(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    seed: AmendSeed,
    scope: AmendScope,
) -> Entity<RewordView> {
    let focus_on = match scope {
        AmendScope::Description => 1,
        AmendScope::Author => 2,
        AmendScope::Date => 3,
        _ => 0,
    };
    let view = cx.new(|cx| RewordView::new(backend, seed, scope, window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        let guard = view.clone();
        let dialog = dialog
            .close_button(true)
            .overlay_closable(true)
            .on_cancel(move |_, window, cx| guard.update(cx, |v, cx| v.request_close(window, cx)))
            .w(zpx(520.0))
            .p_0();
        crate::movable::attach(
            dialog,
            crate::movable::Frame::resizable("reword", 50, 12),
            view,
            window,
            cx,
        )
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = {
            let v = focus.read(cx);
            match (focus_on, &v.author) {
                (1, _) => v.fields.description.read(cx).focus_handle(cx),
                (2, Some(a)) => a.name.read(cx).focus_handle(cx),
                (3, Some(a)) => a.date.read(cx).focus_handle(cx),
                _ => v.fields.summary.read(cx).focus_handle(cx),
            }
        };
        handle.focus(window, cx);
    });
    view
}

/// Opens the popup the interactive rebase's Reword row uses (the terminal UI's `RewordForm::embedded`):
/// the same message editor as "Edit commit message", over `commit`'s `message`, but Apply hands the text to
/// `on_apply` instead of sending a reword. Returns whether the popup is still open.
pub fn open_embedded(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    commit: Oid,
    message: &str,
    on_apply: impl FnOnce(String, &mut Window, &mut App) + 'static,
) -> std::rc::Rc<std::cell::Cell<bool>> {
    let seed = AmendSeed {
        reword: gitpoulpi_app::reword::RewordSeed {
            commit,
            message: message.to_string(),
            pushed_to: None,
        },
        author_name: String::new(),
        author_email: String::new(),
        timestamp: 0,
    };
    let open = std::rc::Rc::new(std::cell::Cell::new(true));
    let view = open_form(window, cx, backend, seed, AmendScope::Message);
    let flag = open.clone();
    view.update(cx, move |v, _| {
        v.embedded = Some(Embedded {
            apply: Some(Box::new(on_apply)),
            open: flag,
        });
    });
    open
}

/// The open popup, if any.
pub fn current(cx: &App) -> Option<Entity<RewordView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens "Edit commit message" (`scope` `Message`) or an Amend popup on `commit` from the Log's facts, or
/// says why not: the commit has left the loaded graph, or it is on another branch (the question).
pub fn start(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    graph: gitpoulpi_core::Result<gitpoulpi_core::domain::CommitGraph>,
    refs: gitpoulpi_core::Result<Vec<gitpoulpi_core::domain::Ref>>,
    commit: Oid,
    scope: AmendScope,
) {
    match facts::reword_seed(&graph, &refs, commit) {
        Ok(seed) => {
            open_form(window, cx, backend, seed, scope);
        }
        Err(Block::Say(text)) => status::set_error(cx, text),
        Err(Block::OffBranch { branches }) => ask_off_branch(window, cx, backend, commit, branches),
    }
}

/// The most branch rows the question lists.
const MAX_BRANCHES: usize = 6;

/// "Edit commit message / Amend" on a commit another branch holds: check one of them out, rewrite the
/// history, make a branch, or cancel. The edit is not reopened by itself after a checkout: the answer's
/// status line says so.
fn ask_off_branch(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    commit: Oid,
    branches: Vec<String>,
) {
    let handle = window.window_handle();
    use msg::edit_off_branch as m;
    let sha = short(commit);
    let shown: Vec<String> = branches.iter().take(MAX_BRANCHES).cloned().collect();
    let mut lines = vec![if shown.is_empty() {
        m::body_none(&sha)
    } else {
        m::body_branches(&sha)
    }];
    if branches.len() > shown.len() {
        lines.push(msg::conflict_guard::more(
            (branches.len() - shown.len()) as u64,
        ));
    }
    enum Answer {
        Checkout(String),
        Rewrite,
        Create,
        Cancel,
    }
    // The terminal UI's guide (`guide_dialog::off_branch`): a column of buttons, each with its key, a
    // digit for each branch, the first letter of the word for the others.
    let key_of = |m: gitpoulpi_i18n::M| {
        m.get()
            .chars()
            .next()
            .and_then(|c| c.to_lowercase().next())
            .unwrap_or(' ')
    };
    let keyed =
        |label: &str, key: char| Choice::new(format!("{label} ({})", key.to_uppercase())).key(key);
    let mut answers: Vec<(Choice, Answer)> = shown
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let key = char::from_digit(i as u32 + 1, 10).unwrap_or('9');
            (keyed(&m::checkout(b), key), Answer::Checkout(b.clone()))
        })
        .collect();
    if shown.is_empty() {
        answers.push((
            keyed(m::CREATE.get(), key_of(m::KEY_CREATE)),
            Answer::Create,
        ));
    }
    if cfg!(feature = "history-rewrite") {
        answers.push((
            keyed(m::REWRITE.get(), key_of(m::KEY_REWRITE)),
            Answer::Rewrite,
        ));
    }
    answers.push((
        keyed(msg::dialog::CANCEL.get(), key_of(m::KEY_CANCEL)),
        Answer::Cancel,
    ));
    let choices = answers.iter().map(|(c, _)| c.clone()).collect();
    let mut picks: Vec<Answer> = answers.into_iter().map(|(_, a)| a).collect();
    dialogs::open_stacked(
        window,
        cx,
        Spec {
            title: m::TITLE.get().to_string(),
            lines,
            choices,
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        },
        0,
        move |ix, cx| {
            let answer = picks.swap_remove(ix.min(picks.len().saturating_sub(1)));
            match answer {
                Answer::Checkout(branch) => {
                    status::set(cx, msg::input::checking_out(&branch));
                    backend.submit(Action::CheckoutBranch(branch));
                }
                Answer::Rewrite => super::run_on_commit(
                    handle,
                    commit,
                    gitpoulpi_app::palette::PaletteCommand::Rewrite(
                        gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry::FromSelectedCommit,
                    ),
                    cx,
                ),
                Answer::Create => super::run_on_commit(
                    handle,
                    commit,
                    gitpoulpi_app::palette::PaletteCommand::CreateBranchAtSelectedCommit,
                    cx,
                ),
                Answer::Cancel => status::set(cx, msg::input::CANCELED.get()),
            }
        },
        || {},
    );
}

/// Runs a `reword.*` command on the open popup.
pub fn run_cmd(cmd: RewordCmd, window: &mut Window, cx: &mut App) {
    let Some(view) = current(cx) else {
        return status::set(cx, msg::reword_ui::ERR_UNCHANGED.get());
    };
    view.update(cx, |v, cx| match cmd {
        RewordCmd::Apply => v.apply(window, cx),
        RewordCmd::Deeper => v.deeper(window, cx),
    });
}
