#![cfg_attr(not(feature = "ai"), allow(dead_code))]
//! The ✦ AI half of the review: asking the model for a draft review, keeping it until the reviewer
//! decides, and turning it into pending comments and the Finish review text.
//!
//! The rules of the terminal UI's `review_view/ai.rs` hold here: the AI runs only on the explicit "Draft
//! review" action (button, `s`, palette), never by itself; the answer is never sent anywhere (an accepted
//! suggestion becomes an ordinary pending comment, and nothing reaches the host before the review is
//! submitted); "What is sent" and the size limit are asked first; Esc cancels the run. Off by default and
//! invisible while AI is off in Settings.
//!
//! The data (`Draft`) and the worker are the shared `gitpoulpi_link::review_ai` and `review_ai_worker`;
//! this file keeps the window's half: the code source over the host's API, the questions, the card.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_i18n::msg::review_ai as msg;
use gitpoulpi_link::review_ai::{Answer, Done};
use gpui_kit::Context;

use super::{Compose, ReviewView};

/// A run in flight.
pub(super) struct Run {
    pub(super) rx: mpsc::Receiver<Answer>,
    pub(super) cancel: Arc<AtomicBool>,
}

impl Drop for Run {
    /// A view that goes away takes its run with it (a local agent's process ends too).
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl ReviewView {
    /// The ✦ controls exist: AI is on (Settings > AI) in a build that has it.
    pub fn ai_on(&self) -> bool {
        #[cfg(feature = "ai")]
        {
            crate::ai::enabled()
        }
        #[cfg(not(feature = "ai"))]
        {
            false
        }
    }

    /// The Overview shows the draft card: the model wrote a text or suggestions nobody dealt with yet.
    pub fn has_ai_draft(&self) -> bool {
        self.ai_on() && self.ai.has_draft()
    }

    /// The request's head moved since the draft was written.
    pub fn ai_draft_stale(&self) -> bool {
        self.ai.is_stale(
            self.loaded
                .as_ref()
                .map(|l| l.host.detail.head_sha.as_str()),
        )
    }

    pub fn ai_running(&self) -> bool {
        self.ai_run.is_some()
    }

    /// The ✦ draft the view holds.
    pub fn ai_draft(&self) -> &gitpoulpi_link::review_ai::Draft {
        &self.ai
    }

    /// The session whose workspace instructions the run reads (set by the window that opened the view).
    pub fn set_session(&mut self, session: &str, cx: &mut gpui_kit::Context<Self>) {
        self.ai_session = session.to_string();
        let session = session.to_string();
        self.conversation.update(cx, |v, _| v.set_session(session));
    }

    /// A test's stand-in for the model: gets the files the worker read, answers a draft.
    #[cfg(feature = "ai")]
    #[doc(hidden)]
    pub fn set_fake_model(&mut self, fake: Option<gitpoulpi_link::review_ai_worker::FakeModel>) {
        self.ai_fake = fake;
    }

    /// Esc while a draft is being made: stop it instead of closing. `true` when one was running.
    pub fn cancel_suggest(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(run) = self.ai_run.take() else {
            return false;
        };
        run.cancel.store(true, Ordering::Relaxed);
        self.ai_task = None;
        self.say(msg::CANCELED.get(), cx);
        cx.notify();
        true
    }

    /// What a finished run brought.
    pub(super) fn on_suggestions(&mut self, done: Done, cx: &mut Context<Self>) {
        let head = self
            .loaded
            .as_ref()
            .map(|l| l.host.detail.head_sha.clone())
            .unwrap_or_default();
        let n = self.ai.apply(done, head);
        self.note = None;
        self.save();
        self.say(
            if n == 0 {
                msg::NOTHING.get().to_string()
            } else {
                msg::ready(n as u64)
            },
            cx,
        );
        cx.notify();
    }

    /// Takes the answer of the run, when it is there. `true` once the run is over.
    pub(super) fn poll_suggest(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(run) = &self.ai_run else {
            return true;
        };
        let answer = match run.rx.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(gitpoulpi_i18n::msg::review_view::LOAD_STOPPED
                    .get()
                    .to_string())
            }
        };
        self.ai_run = None;
        match answer {
            Ok(done) => self.on_suggestions(done, cx),
            // Canceled: it was said when it was.
            Err(why) if why.is_empty() => {}
            Err(why) => self.say(msg::failed(&why), cx),
        }
        cx.notify();
        true
    }

    // -- the ✦ draft ---------------------------------------------------------------------------------

    /// "✦ Discard the draft": the text, the verdict and the suggestions. Only kept here, so only dropped
    /// here (nothing on the host changes).
    pub fn discard_draft(&mut self, cx: &mut Context<Self>) {
        if !self.has_ai_draft() {
            return self.say(msg::WHY_NO_DRAFT.get(), cx);
        }
        self.ai.clear();
        self.note = None;
        self.save();
        self.say(msg::DRAFT_DISCARDED.get(), cx);
        cx.notify();
    }

    /// "✦ Use the draft": the open suggestions become pending comments and the Finish review form opens with
    /// the draft's text and verdict. The host decides what it can take. Nothing is sent; cancelling keeps
    /// the draft.
    pub fn use_draft(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        if !self.has_ai_draft() {
            return self.say(msg::WHY_NO_DRAFT.get(), cx);
        }
        let caps = self.loaded.as_ref().map(|l| l.host.detail.capabilities);
        if !caps.is_some_and(|c| c.review) {
            // Says why (not loaded / no review on this host).
            return self.start_finish(window, cx);
        }
        if !self.ai.items.is_empty() {
            self.accept_all_suggestions(cx);
        }
        self.start_finish(window, cx);
        let body = self.ai.body.clone();
        self.set_composer_text(&body, window, cx);
        let want = self.ai.verdict;
        if caps.is_some_and(|c| c.allows(want)) {
            self.verdict = want;
        } else {
            self.verdict = ReviewEvent::Comment;
            let why = match want {
                ReviewEvent::RequestChanges => msg::NOTE_NO_REQUEST_CHANGES.get(),
                _ => msg::NOTE_NO_APPROVE.get(),
            };
            self.say(why, cx);
        }
        cx.notify();
    }

    /// "Edit the ✦ draft text": the comment box on the review text.
    pub fn edit_draft_text(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        if !self.has_ai_draft() {
            return self.say(msg::WHY_NO_DRAFT.get(), cx);
        }
        let body = self.ai.body.clone();
        self.open_composer(Compose::DraftText, &body, window, cx);
    }

    /// "Use AI summary": puts the model's summary in the Finish review text (after what is there),
    /// opening the form when it is not open.
    pub fn use_ai_summary(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let summary = self.ai.summary.trim().to_string();
        if summary.is_empty() {
            return self.say(msg::WHY_NO_SUMMARY.get(), cx);
        }
        if self.compose != Some(Compose::Finish) {
            self.start_finish(window, cx);
            if self.compose != Some(Compose::Finish) {
                return;
            }
        }
        let text = self.composer_text(cx);
        if !text.contains(&summary) {
            let joined = if text.trim().is_empty() {
                summary
            } else {
                format!("{}\n\n{summary}", text.trim_end())
            };
            self.set_composer_text(&joined, window, cx);
        }
        self.say(msg::SUMMARY_INSERTED.get(), cx);
    }

    /// Opens the Files page on suggestion `i` (a click on the draft card's list).
    pub fn show_suggestion(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(path) = self.ai.items.get(i).map(|s| s.path.clone()) else {
            return;
        };
        if let Some(ix) = self
            .files
            .iter()
            .position(|f| f.path.to_string_lossy() == path)
        {
            self.select_file(ix, cx);
        }
        self.set_tab(gitpoulpi_app::palette::vocab::review::Tab::Files, cx);
        self.select_note(super::model::NoteKind::Suggestion(i), cx);
    }
}

#[cfg(feature = "ai")]
mod worker_side {
    use std::sync::{mpsc, Mutex};

    use gitpoulpi_core::domain::{
        Blob, BlobContent, BlobSource, FileDiff, Oid, MAX_TEXT_BLOB_BYTES,
    };
    use gitpoulpi_link::hosting_task::{error_text, ClientFactory};
    use gitpoulpi_link::redraw::NotifySend as _;
    use gitpoulpi_link::review_ai::brief_threads;
    use gitpoulpi_link::review_ai_worker::{start, AskInput, Poll, ReviewCode};
    use gitpoulpi_link::review_model::{DraftStore, ReviewTarget};

    use super::*;
    use crate::ai::exec::Gates;
    use crate::ai::gates::Questions;
    use crate::panels::review::worker::runtime;

    /// The request's code as the worker reads it: the diff the view already holds, and the files of the
    /// target branch through the host's API (the no-clone path of the terminal UI).
    struct Code {
        files: Vec<FileDiff>,
        factory: Arc<dyn ClientFactory>,
        target: ReviewTarget,
        /// The commit the request merges into: what a context file is read at.
        base_sha: String,
    }

    fn ready<T: Send + 'static>(answer: Result<T, String>) -> Poll<T> {
        let slot = Mutex::new(Some(answer));
        Poll::new(move || slot.lock().ok().and_then(|mut s| s.take()))
    }

    impl ReviewCode for Code {
        fn all_files(&self, _base: Oid, _head: Oid) -> Poll<Vec<FileDiff>> {
            ready(Ok(self.files.clone()))
        }

        fn blob(&self, at: Oid, path: &str) -> Poll<Blob> {
            let (tx, rx) = mpsc::channel();
            let (factory, target, sha, path) = (
                self.factory.clone(),
                self.target.clone(),
                self.base_sha.clone(),
                path.to_string(),
            );
            std::thread::spawn(move || {
                let read = || -> Result<Blob, String> {
                    let client = factory
                        .client(&target.integration, &target.all)
                        .map_err(|e| error_text(&e))?;
                    let raw = runtime()?
                        .block_on(client.file_content(&target.project, &path, Some(&sha)))
                        .map_err(|e| error_text(&e))?
                        .ok_or_else(|| {
                            gitpoulpi_i18n::msg::review_view::API_FILE_MISSING
                                .get()
                                .to_string()
                        })?;
                    let size = raw.len() as u64;
                    Ok(Blob {
                        path: path.clone().into(),
                        source: BlobSource::Commit(at),
                        size,
                        content: if size > MAX_TEXT_BLOB_BYTES {
                            BlobContent::TooLarge
                        } else {
                            BlobContent::from_bytes(&raw)
                        },
                        image: None,
                    })
                };
                let _ = tx.send_notify(read());
            });
            Poll::new(move || match rx.try_recv() {
                Ok(answer) => Some(answer),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(gitpoulpi_i18n::msg::review_view::LOAD_STOPPED
                        .get()
                        .to_string()))
                }
            })
        }
    }

    /// An id for a commit the host names (the worker only hands it back to [`Code`]).
    fn oid_of(sha: &str) -> Oid {
        Oid::from_hex(&sha.to_ascii_lowercase()).unwrap_or(Oid([0; 20]))
    }

    impl ReviewView {
        /// "✦ Draft review...": the options dialog, prefilled from the defaults. The run starts when the
        /// reviewer confirms it.
        pub fn suggest_review(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
            if !self.ai_on() {
                return self.say(msg::WHY_OFF.get(), cx);
            }
            if self.ai_run.is_some() {
                return self.say(msg::WHY_BUSY.get(), cx);
            }
            if self.loaded.is_none() {
                return self.say(msg::WHY_NOT_LOADED.get(), cx);
            }
            if self.files.is_empty() {
                return self.say(msg::WHY_NO_DIFF.get(), cx);
            }
            let defaults = crate::panels::review::options::load_defaults(
                self.target.repo_root.as_deref(),
                self.remote_file().as_deref(),
                &self.target.remote_key(),
            );
            let me = cx.entity().downgrade();
            let held = defaults.clone();
            let form = crate::form_dialog::open(
                window,
                cx,
                crate::panels::review::options::form_spec(&defaults),
                |_| Ok(()),
                move |values, window, cx| {
                    let choice = crate::panels::review::options::choice_of(&held, &values);
                    let _ = me.update(cx, |this, cx| this.on_options(choice, window, cx));
                },
            );
            let extra = crate::panels::review::options::extra_field(&defaults);
            let root = defaults.repo_root.clone();
            let run_field = defaults.run_blocked.is_none();
            form.update(cx, |f, cx| {
                // The terminal UI's "Run the agent in the repository" left of its dropdown; the extra
                // file keeps its label above.
                if run_field {
                    f.set_beside_only(vec![0], 0, cx);
                }
                f.add_tool(
                    crate::form_dialog::Tool::Browse,
                    gitpoulpi_i18n::msg::dialog::BROWSE.get().to_string(),
                    move |_, window, cx| {
                        let root = root.clone();
                        crate::form_dialog::choose_path(
                            false,
                            window,
                            cx,
                            move |path, window, cx| {
                                // A file of the clone is kept relative to it.
                                let text = root
                                    .as_deref()
                                    .and_then(|r| path.strip_prefix(r).ok())
                                    .unwrap_or(&path)
                                    .to_string_lossy()
                                    .into_owned();
                                if let Some(form) = crate::form_dialog::current(cx) {
                                    form.update(cx, |f, cx| f.set_text(extra, &text, window, cx));
                                }
                            },
                        );
                    },
                    cx,
                );
                // Beside the Extra file it fills, as the terminal UI's form.
                f.tool_beside(crate::form_dialog::Tool::Browse, extra, cx);
                // The terminal UI's key line (`Tab next · Enter run · Ctrl+B browse`) and its lit Run.
                f.set_hints(
                    || {
                        let mut keys = crate::form_dialog::keys_hint(
                            gitpoulpi_i18n::msg::review_options::HINT_RUN.get(),
                            true,
                        );
                        // No "clear field" here: the terminal's line stops at Browse.
                        keys.truncate(3);
                        keys
                    },
                    cx,
                );
                f.set_submit_lit(cx);
            });
        }

        /// `remote-reviews.toml`, for a request reviewed without a clone.
        fn remote_file(&self) -> Option<std::path::PathBuf> {
            match &self.store {
                DraftStore::Remote(file) => file.clone(),
                DraftStore::Repo(_) => None,
            }
        }

        /// The options dialog's Run: keeps the choices as the repository's defaults when asked, then starts.
        fn on_options(
            &mut self,
            choice: crate::panels::review::options::Choice,
            window: &mut gpui_kit::Window,
            cx: &mut Context<Self>,
        ) {
            let saved = choice.save.as_ref().map(|values| {
                crate::panels::review::options::save_defaults(
                    self.target.repo_root.as_deref(),
                    self.remote_file().as_deref(),
                    &self.target.remote_key(),
                    &choice.state_dir,
                    values,
                )
            });
            self.run_suggest(choice.per_run, window, cx);
            match saved {
                Some(Ok(())) => self.say(
                    gitpoulpi_i18n::msg::review_options::DEFAULTS_SAVED.get(),
                    cx,
                ),
                Some(Err(why)) => {
                    self.say(gitpoulpi_i18n::msg::review_options::save_failed(why), cx)
                }
                None => {}
            }
        }

        /// One explicit run, with the choices of the options dialog over the defaults of `[ai.review]`.
        pub fn run_suggest(
            &mut self,
            per_run: gitpoulpi_config::RepoAiReview,
            window: &mut gpui_kit::Window,
            cx: &mut Context<Self>,
        ) {
            if self.ai_run.is_some() {
                return self.say(msg::WHY_BUSY.get(), cx);
            }
            let Some(loaded) = self.loaded.as_ref() else {
                return self.say(msg::WHY_NOT_LOADED.get(), cx);
            };
            let detail = &loaded.host.detail;
            let questions = Questions::new(crate::hosting::wake::notifier());
            let cancel = Arc::new(AtomicBool::new(false));
            let code = Code {
                files: self.files.to_vec(),
                factory: self.factory.clone(),
                target: self.target.clone(),
                base_sha: detail.base_sha.clone(),
            };
            let rx = start(AskInput {
                session: self.ai_session.clone(),
                repo_root: self.target.repo_root.clone(),
                source: Arc::new(code),
                gates: Arc::new(Gates {
                    questions: questions.clone(),
                }),
                fake: self.ai_fake.clone(),
                title: self.target.title.clone(),
                description: detail.body.clone(),
                threads: brief_threads(&loaded.host.threads),
                base: oid_of(&detail.base_sha),
                head: oid_of(&detail.head_sha),
                cancel: cancel.clone(),
                remote_key: self.target.remote_key(),
                remote_file: match &self.store {
                    DraftStore::Remote(file) => file.clone(),
                    DraftStore::Repo(_) => None,
                },
                integrations: self.target.all.clone(),
                per_run,
            });
            self.ai_run = Some(Run { rx, cancel });
            self.say(
                format!("{} {}", crate::agent_view::SPARK, msg::working(0)),
                cx,
            );
            // The task shows the questions the worker asks ("What is sent", the size limit) and takes
            // the answer; it ends with the run.
            self.ai_task = Some(cx.spawn_in(window, async move |this, cx| {
                let notifier = crate::hosting::wake::notifier();
                loop {
                    // Read before looking, so a bump that lands in between is not missed.
                    let mut seen = notifier.epoch();
                    let asked = questions.take();
                    if !asked.is_empty() {
                        let shown = this.update_in(cx, |_, window, cx| {
                            for question in asked {
                                crate::ai::questions::ask(question, window, cx);
                            }
                        });
                        if shown.is_err() {
                            break;
                        }
                    }
                    match this.update(cx, |this, cx| this.poll_suggest(cx)) {
                        Ok(false) => {}
                        _ => break,
                    }
                    notifier.changed(&mut seen).await;
                }
            }));
            cx.notify();
        }
    }
}

#[cfg(not(feature = "ai"))]
impl ReviewView {
    /// A build without AI has no ✦ run; the palette never offers one.
    pub fn suggest_review(&mut self, _: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.say(msg::WHY_OFF.get(), cx);
    }
}
