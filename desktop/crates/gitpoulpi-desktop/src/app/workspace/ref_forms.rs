//! The small forms of the ref commands: New branch, New tag, Annotate, Stash with a message,
//! Rename and Set upstream. Each opens a `form_dialog` whose validation is the rule of
//! `daemon::refs_ops`; the submit goes through the window like every other ref command.

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Entity, Window};

use super::Workspace;
use crate::agent_view::proposal::Mark;
use crate::app::actions::with_workspace;
use crate::daemon::refs_ops::{self as rules, NewRef, Snapshot};
use crate::form_dialog::{self, Field, FormSpec, FormView};
use crate::panels::log::inline_name::NameKind;

impl Workspace {
    /// HEAD's commit: the checked-out branch's, else asked from the daemon (a detached HEAD).
    pub(super) fn with_head(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Oid, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if let Some((_, at)) = self.refs_snapshot(cx).head() {
            return then(self, at, window, cx);
        }
        let head = self.backend.head();
        cx.spawn_in(window, async move |this, cx| match head.await {
            Ok(at) => {
                let _ = this.update_in(cx, |this, window, cx| then(this, at, window, cx));
            }
            Err(_) => {
                let _ = this.update(cx, |this, cx| {
                    this.say(msg::input::NO_COMMIT_FOR_BRANCH.get(), cx)
                });
            }
        })
        .detach();
    }

    /// New branch (at HEAD, or at the commit `at` from its menu): named inline in the Log's Ref column on
    /// that commit's row, as the terminal UI does; the name box when the row cannot carry it.
    pub(super) fn start_new_branch(
        &mut self,
        at: Option<Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match at {
            Some(at) => {
                if !self.begin_inline_name(NameKind::Branch, at, true, None, window, cx) {
                    self.new_branch_form(at, true, window, cx)
                }
            }
            None => self.with_head(window, cx, |this, at, window, cx| {
                if !this.begin_inline_name(NameKind::Branch, at, false, None, window, cx) {
                    this.new_branch_form(at, false, window, cx)
                }
            }),
        }
    }

    /// The inline box on the Log row of `at`, while the Log is in the centre. `false`: the row cannot carry
    /// it (the caller opens the name box).
    pub(super) fn begin_inline_name(
        &mut self,
        kind: NameKind,
        at: Oid,
        at_commit: bool,
        old: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.log_in_centre() {
            return false;
        }
        self.log.update(cx, |l, cx| {
            l.begin_inline_name(kind, at, at_commit, old, window, cx)
        })
    }

    /// Rename from the Log (a pill's menu, or a commit menu's ref submenu): the box in the Ref column of the
    /// branch tip's row with the name typed, as the terminal UI's `RenameSpot::Pill`; the name box when the
    /// row cannot carry it.
    pub fn start_rename_in_log(
        &mut self,
        old: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snap = self.snapshot(cx);
        let tip = snap.refs.iter().find_map(|r| match &r.kind {
            gitpoulpi_core::domain::RefKind::LocalBranch { name } if *name == old => Some(r.target),
            _ => None,
        });
        let inline = tip.is_some_and(|at| {
            self.begin_inline_name(NameKind::Rename, at, true, Some(old.clone()), window, cx)
        });
        if !inline {
            self.start_rename(old, snap, window, cx);
        }
    }

    /// Rename from the Refs pane's menu (the terminal UI's `RenameSpot::Refs`): the box over the branch's
    /// LOCAL row; the name box when the pane does not draw that row.
    pub(super) fn start_rename_in_refs(
        &mut self,
        old: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.begin_rename_in_refs(&old, window, cx) {
            let snap = self.snapshot(cx);
            self.start_rename(old, snap, window, cx);
        }
    }

    /// The palette's Rename (the terminal UI's `RenameSpot::Auto`): the LOCAL row if the Refs pane draws
    /// it, else the pill on the Log row if it is on screen (the Log is not scrolled to it), else the name
    /// box.
    pub(super) fn start_rename_anywhere(
        &mut self,
        old: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.begin_rename_in_refs(&old, window, cx) {
            return;
        }
        let snap = self.snapshot(cx);
        let tip = snap.refs.iter().find_map(|r| match &r.kind {
            gitpoulpi_core::domain::RefKind::LocalBranch { name } if *name == old => Some(r.target),
            _ => None,
        });
        let on_screen = tip.is_some_and(|at| self.log.read(cx).commit_on_screen(at));
        let inline = on_screen
            && tip.is_some_and(|at| {
                self.begin_inline_name(NameKind::Rename, at, true, Some(old.clone()), window, cx)
            });
        if !inline {
            self.start_rename(old, snap, window, cx);
        }
    }

    /// The box over `old`'s LOCAL row, while the Refs pane is shown. `false`: the pane does not draw it.
    fn begin_rename_in_refs(
        &mut self,
        old: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.left_pane_shown()
            && self
                .refs
                .update(cx, |r, cx| r.begin_rename(old, window, cx))
    }

    /// Enter in the Refs pane's rename box: a refused name stays with its reason under the row, the same
    /// name closes it, an accepted one closes it and renames.
    pub(in crate::app) fn rename_in_refs(
        &mut self,
        old: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if name.trim() == old {
            self.refs.update(cx, |r, cx| r.end_rename(window, cx));
            return;
        }
        let refs = self.refs_snapshot(cx).refs;
        match rules::validate_rename(&old, &name, &refs) {
            Err(why) => self.refs.update(cx, |r, cx| r.refuse_rename(why, cx)),
            Ok(new_name) => {
                self.refs.update(cx, |r, cx| r.end_rename(window, cx));
                self.rename_branch(old, new_name, cx);
            }
        }
    }

    /// Enter in the inline box: a refused name stays in the box with the reason on its row (the terminal
    /// UI's), an accepted one closes it and the ref is created as from the name box.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn name_ref_inline(
        &mut self,
        kind: NameKind,
        at: Oid,
        at_commit: bool,
        old: Option<String>,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refs = self.refs_snapshot(cx).refs;
        if let (NameKind::Rename, Some(old)) = (kind, old) {
            // Keeping the name is not an error: the box closes and nothing changes.
            if name.trim() == old {
                self.log.update(cx, |l, cx| l.end_inline_name(window, cx));
                return;
            }
            match rules::validate_rename(&old, name, &refs) {
                Err(why) => self.log.update(cx, |l, cx| l.refuse_inline_name(why, cx)),
                Ok(new_name) => {
                    self.log.update(cx, |l, cx| l.end_inline_name(window, cx));
                    self.rename_branch(old, new_name, cx);
                }
            }
            return;
        }
        let what = match kind {
            NameKind::Branch | NameKind::Rename => NewRef::Branch,
            NameKind::Tag | NameKind::AnnotatedTag => NewRef::Tag,
        };
        // A lightweight tag whose name is taken: the guided question (move the tag here, or cancel)
        // instead of a refusal, as the terminal UI's name box.
        if kind == NameKind::Tag && tag_taken(name, &refs) {
            self.log.update(cx, |l, cx| l.end_inline_name(window, cx));
            return self.offer_tag_move(name, at, cx);
        }
        if let Err(why) = rules::validate_new_ref(what, name, &refs) {
            self.log.update(cx, |l, cx| l.refuse_inline_name(why, cx));
            return;
        }
        let name = name.trim().to_string();
        self.log.update(cx, |l, cx| l.end_inline_name(window, cx));
        match kind {
            // The terminal UI's `Action::BranchCreate`: created and checked out.
            NameKind::Branch | NameKind::Rename => self.create_branch(name, at, at_commit, cx),
            // The message next, in its own dialog (the terminal UI's `PromptDialog::tag_message`).
            NameKind::AnnotatedTag => {
                self.tag_message_form(at, at_commit, name, "", None, window, cx)
            }
            NameKind::Tag => {
                self.backend.create_tag(name.clone(), at, None);
                let said = if at_commit {
                    msg::input::creating_tag_at(&name, gitpoulpi_core::domain::short(at))
                } else {
                    msg::input::creating_tag(&name)
                };
                self.say(said, cx);
            }
        }
    }

    pub(super) fn new_branch_form(
        &mut self,
        at: Oid,
        at_commit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_branch_form_named(at, at_commit, "", window, cx)
    }

    /// The new-branch form with `name` already typed (the hosting menus offer a name for an issue).
    pub(super) fn new_branch_form_named(
        &mut self,
        at: Oid,
        at_commit: bool,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_branch_form_marked(at, at_commit, name, None, window, cx);
    }

    /// The new-branch form; an agent's proposal (`mark`) marks the title and hears what the user submits.
    pub(super) fn new_branch_form_marked(
        &mut self,
        at: Oid,
        at_commit: bool,
        name: &str,
        mark: Option<Mark>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FormView> {
        use msg::menu_inline as m;
        let refs = self.refs_snapshot(cx).refs;
        let sha = gitpoulpi_core::domain::short(at);
        let title = if at_commit {
            m::box_new_branch_at(&sha)
        } else {
            m::BOX_NEW_BRANCH.get().to_string()
        };
        let title = proposed_title(title, mark.as_ref());
        let spec = FormSpec {
            title,
            intro: Vec::new(),
            // The terminal UI's name box: the name only; the branch is created and checked out.
            fields: vec![Field::text(
                msg::desktop::NAME_LABEL.get(),
                m::PLACEHOLDER_BRANCH,
                name,
            )],
            submit: m::CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        form_dialog::open(
            window,
            cx,
            spec,
            move |v| rules::validate_new_ref(NewRef::Branch, v.text(0), &refs).map(|_| ()),
            move |v, _, cx| {
                if let Some(mark) = &mark {
                    mark.confirm(v.text(0));
                }
                let name = v.text(0).trim().to_string();
                with_workspace(cx, move |ws, _, cx| {
                    ws.create_branch(name, at, at_commit, cx)
                });
            },
        )
    }

    /// Creates the branch and checks it out: the terminal UI's `Action::BranchCreate`.
    pub(super) fn create_branch(
        &mut self,
        name: String,
        at: Oid,
        at_commit: bool,
        cx: &mut Context<Self>,
    ) {
        let said = if at_commit {
            msg::input::creating_branch_at(&name, gitpoulpi_core::domain::short(at))
        } else {
            msg::input::creating_branch(&name)
        };
        self.backend.create_branch_and_checkout(name, at);
        self.say(said, cx);
    }

    fn rename_branch(&mut self, old: String, new_name: String, cx: &mut Context<Self>) {
        self.backend.submit(Action::BranchRename {
            old_name: old.clone(),
            new_name: new_name.clone(),
        });
        self.say(msg::input::renaming(&old, &new_name), cx);
    }

    pub(super) fn start_new_tag(
        &mut self,
        at: Option<Oid>,
        annotated: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match at {
            // The annotated tag: its name first (inline, else the name box), then its message.
            Some(at) => {
                let kind = if annotated {
                    NameKind::AnnotatedTag
                } else {
                    NameKind::Tag
                };
                if !self.begin_inline_name(kind, at, true, None, window, cx) {
                    self.new_tag_form(at, true, annotated, window, cx)
                }
            }
            None => self.with_head(window, cx, |this, at, window, cx| {
                if !this.begin_inline_name(NameKind::Tag, at, false, None, window, cx) {
                    this.new_tag_form(at, false, false, window, cx)
                }
            }),
        }
    }

    pub(super) fn new_tag_form(
        &mut self,
        at: Oid,
        at_commit: bool,
        annotated: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_tag_form_marked(at, at_commit, annotated, ("", ""), None, window, cx);
    }

    /// The new-tag name box with `(name, message)` typed; an agent's proposal (`mark`) marks the title and
    /// hears what the user submits. The terminal UI's name box: the name only. An annotated tag asks for its
    /// message next, in its own dialog (filled with `typed.1`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new_tag_form_marked(
        &mut self,
        at: Oid,
        at_commit: bool,
        annotated: bool,
        typed: (&str, &str),
        mark: Option<Mark>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<FormView> {
        use msg::menu_inline as m;
        let refs = self.refs_snapshot(cx).refs;
        let sha = gitpoulpi_core::domain::short(at);
        let title = match (at_commit, annotated) {
            (false, _) => m::BOX_NEW_TAG.get().to_string(),
            (true, false) => m::box_new_tag_at(&sha),
            (true, true) => m::box_new_annotated_tag_at(&sha),
        };
        let title = proposed_title(title, mark.as_ref());
        let spec = FormSpec {
            title,
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::desktop::NAME_LABEL.get(),
                m::PLACEHOLDER_TAG,
                typed.0,
            )],
            submit: m::CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let message = typed.1.to_string();
        let taken = refs.clone();
        form_dialog::open(
            window,
            cx,
            spec,
            // A taken name for a lightweight tag is the guided question once the box closes.
            move |v| {
                if !annotated && tag_taken(v.text(0), &refs) {
                    return Ok(());
                }
                rules::validate_new_ref(NewRef::Tag, v.text(0), &refs).map(|_| ())
            },
            move |v, _, cx| {
                let name = v.text(0).trim().to_string();
                if !annotated && tag_taken(&name, &taken) {
                    with_workspace(cx, move |ws, _, cx| ws.offer_tag_move(&name, at, cx));
                    return;
                }
                let (mark, message) = (mark.clone(), message.clone());
                if annotated {
                    // The message dialog, once this box has closed (`with_workspace` defers).
                    with_workspace(cx, move |ws, window, cx| {
                        ws.tag_message_form(at, at_commit, name, &message, mark, window, cx)
                    });
                    return;
                }
                if let Some(mark) = &mark {
                    mark.confirm(&format!("{name}\n"));
                }
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend.create_tag(name.clone(), at, None);
                    let said = if at_commit {
                        msg::input::creating_tag_at(&name, &sha)
                    } else {
                        msg::input::creating_tag(&name)
                    };
                    ws.say(said, cx);
                });
            },
        )
    }

    /// The annotated tag's message, once its name is given: the terminal UI's `PromptDialog::tag_message`
    /// (titled with the tag's name and commit, the Create tag button).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tag_message_form(
        &mut self,
        at: Oid,
        at_commit: bool,
        name: String,
        prefill: &str,
        mark: Option<Mark>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sha = gitpoulpi_core::domain::short(at);
        let title = proposed_title(
            msg::prompt_dialog::tag_new_title(&name, &sha),
            mark.as_ref(),
        );
        let spec = FormSpec {
            title,
            intro: Vec::new(),
            // The terminal UI's `PromptDialog`: the message area alone, no label.
            fields: vec![Field::area(
                "",
                msg::prompt_dialog::TAG_PLACEHOLDER,
                prefill,
            )],
            submit: msg::prompt_dialog::TAG_CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let tracked = mark.is_some();
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |v| {
                if v.text(0).is_empty() {
                    Err(msg::input::ANNOTATED_TAG_NEEDS_MESSAGE.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, _, cx| {
                let message = v.text(0).to_string();
                if let Some(mark) = &mark {
                    mark.confirm(&format!("{name}\n{message}"));
                }
                let name = name.clone();
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend
                        .create_tag(name.clone(), at, Some(message.clone()));
                    let said = if at_commit {
                        msg::input::creating_annotated_tag_at(&name, &sha)
                    } else {
                        msg::input::creating_tag(&name)
                    };
                    ws.say(said, cx);
                });
            },
        );
        if tracked {
            self.agent_prop.form = Some(form.downgrade());
        }
    }

    pub(super) fn start_annotate(
        &mut self,
        tag: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = FormSpec {
            title: msg::prompt_dialog::tag_annotate_title(&tag),
            intro: Vec::new(),
            // The terminal UI's `PromptDialog`: the message area alone, no label.
            fields: vec![Field::area("", msg::prompt_dialog::TAG_PLACEHOLDER, "")],
            submit: msg::prompt_dialog::TAG_ANNOTATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        form_dialog::open(
            window,
            cx,
            spec,
            |v| {
                if v.text(0).is_empty() {
                    Err(msg::input::ANNOTATED_TAG_NEEDS_MESSAGE.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, _, cx| {
                let message = v.text(0).to_string();
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend.submit(Action::TagAnnotate {
                        name: tag.clone(),
                        message,
                    });
                    ws.say(msg::input::annotating_tag(&tag), cx);
                });
            },
        );
    }

    pub(super) fn start_stash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spec = FormSpec {
            title: msg::prompt_dialog::STASH_TITLE.get().to_string(),
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::desktop::STASH_MESSAGE_LABEL.get(),
                msg::prompt_dialog::STASH_PLACEHOLDER,
                "",
            )],
            submit: msg::prompt_dialog::STASH_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |v, _, cx| {
                let message = Some(v.text(0).to_string()).filter(|m| !m.is_empty());
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend.stash_push(message);
                    ws.say(msg::input::STASHING.get(), cx);
                });
            },
        );
        #[cfg(feature = "ai")]
        self.offer_ai_stash_message(&form, cx);
        #[cfg(not(feature = "ai"))]
        let _ = form;
    }

    pub(super) fn start_rename(
        &mut self,
        old: String,
        snap: Snapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::menu_inline as m;
        let refs = snap.refs;
        let spec = FormSpec {
            title: m::box_rename(&old),
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::desktop::NAME_LABEL.get(),
                m::PLACEHOLDER_BRANCH,
                &old,
            )],
            submit: m::RENAME_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let old_check = old.clone();
        form_dialog::open(
            window,
            cx,
            spec,
            move |v| {
                // Keeping the name is not an error: it closes and changes nothing.
                if v.text(0) == old_check {
                    return Ok(());
                }
                rules::validate_rename(&old_check, v.text(0), &refs).map(|_| ())
            },
            move |v, _, cx| {
                let new_name = v.text(0).to_string();
                if new_name == old {
                    return;
                }
                let old = old.clone();
                with_workspace(cx, move |ws, _, cx| ws.rename_branch(old, new_name, cx));
            },
        );
    }
}

/// A tag named `name` (trimmed) exists already.
fn tag_taken(name: &str, refs: &[gitpoulpi_core::domain::Ref]) -> bool {
    let name = name.trim();
    refs.iter()
        .any(|r| matches!(&r.kind, gitpoulpi_core::domain::RefKind::Tag { name: n } if n == name))
}

impl Workspace {
    /// The guided "tag exists" question: move the tag `name` to `at`, or cancel.
    fn offer_tag_move(&mut self, name: &str, at: Oid, cx: &mut Context<Self>) {
        self.offer_guided(
            gitpoulpi_core::domain::guided::Guidance::TagExists {
                name: name.trim().to_string(),
                target: at,
            },
            cx,
        );
    }
}

/// `title`, followed by "Proposed by <agent>" when an agent's proposal filled the form in.
pub(super) fn proposed_title(title: String, mark: Option<&Mark>) -> String {
    match mark {
        Some(mark) => format!(
            "{title} {} {}",
            crate::agent_view::SPARK,
            msg::ui_intent::proposed_by(mark.client())
        ),
        None => title,
    }
}
