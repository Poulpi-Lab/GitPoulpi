//! Writing in the conversation: the composer (a new comment, a reply, a quote, an edit), sending, and
//! deleting your own comment after asking. A write goes out at once and is not journaled: the host owns
//! the result.

use gitpoulpi_hosting::conversation::Comment;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Context, Focusable as _, Window};

use super::worker::{self, Write};
use super::{Compose, ItemView};

impl ItemView {
    // -- writing -----------------------------------------------------------------------------------------

    pub fn focus_composer(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.composer.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    /// Types into the composer (tests, and a template).
    pub fn set_composer_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_composer(text, window, cx);
    }

    fn set_composer(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |c, cx| c.set_value(text.to_string(), window, cx));
    }

    /// The box holds text that is not what it started with (an edit: not what the comment said).
    fn composer_dirty(&self, cx: &App) -> bool {
        let text = self.composer.read(cx).value().to_string();
        match &self.compose {
            Some(Compose::Edit { .. }) => text != self.edit_original,
            _ => !text.trim().is_empty(),
        }
    }

    /// Whether the box may be put in `mode`: never while sending, and never over unsent text of another
    /// kind (the terminal's `start_compose`).
    fn can_begin(&mut self, mode: &Compose, cx: &mut Context<Self>) -> bool {
        if self.sending {
            self.say(msg::item_view::WHY_SENDING.get().to_string(), cx);
            return false;
        }
        if self.compose.as_ref() != Some(mode) && self.composer_dirty(cx) {
            self.say(msg::item_view::WHY_COMPOSER_BUSY.get().to_string(), cx);
            return false;
        }
        true
    }

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.avail(cx).composer {
            return self.say(msg::item_view::WHY_NO_COMMENT.get().to_string(), cx);
        }
        if !self.can_begin(&Compose::New, cx) {
            return;
        }
        if self.compose != Some(Compose::New) {
            self.compose = Some(Compose::New);
            self.set_composer("", window, cx);
        }
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// `r` (reply) or `Shift+Q` (reply with the entry's text quoted).
    pub fn start_reply(&mut self, quote: bool, window: &mut Window, cx: &mut Context<Self>) {
        // On the opening a reply is a new comment quoting it (its Reply button).
        if self.opening_selected() {
            return self.reply_to_opening(window, cx);
        }
        let avail = self.avail(cx);
        if let Some(why) = if quote { avail.quote } else { avail.reply } {
            return self.say(why.to_string(), cx);
        }
        let Some(c) = self.selected_comment().cloned() else {
            return;
        };
        let who = c.author.display.clone();
        let mode = if quote {
            Compose::New
        } else {
            Compose::Reply {
                id: c.id.clone(),
                discussion: c.discussion_id.clone(),
                who,
            }
        };
        if !self.can_begin(&mode, cx) {
            return;
        }
        let kept = if self.compose.as_ref() == Some(&mode) {
            self.composer_text(cx)
        } else {
            String::new()
        };
        self.compose = Some(mode);
        // A quote goes in after what is there.
        let text = if quote {
            format!("{kept}{}", quoted(&c))
        } else {
            kept
        };
        self.set_composer(&text, window, cx);
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// Reply on the opening entry (the terminal UI's `ReplyTo::Quote` on the description): a new comment
    /// with the description quoted in it.
    pub fn reply_to_opening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.caps.as_ref().is_some_and(|c| c.comment) {
            return self.say(msg::item_view::WHY_NO_COMMENT.get().to_string(), cx);
        }
        let Some(body) = self.page.as_ref().map(|p| p.header.body.text.clone()) else {
            return;
        };
        let mode = Compose::New;
        if !self.can_begin(&mode, cx) {
            return;
        }
        let kept = if self.compose.as_ref() == Some(&mode) {
            self.composer_text(cx)
        } else {
            String::new()
        };
        self.compose = Some(mode);
        let mut quote = String::new();
        for line in body.lines() {
            quote.push_str("> ");
            quote.push_str(line);
            quote.push('\n');
        }
        if !quote.is_empty() {
            quote.push('\n');
        }
        self.set_composer(&format!("{kept}{quote}"), window, cx);
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn start_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = self.avail(cx).edit {
            return self.say(why.to_string(), cx);
        }
        let Some(c) = self.selected_comment().cloned() else {
            return;
        };
        let mode = Compose::Edit { id: c.id.clone() };
        if !self.can_begin(&mode, cx) {
            return;
        }
        if self.compose.as_ref() != Some(&mode) {
            self.edit_original = c.body.text.clone();
            self.compose = Some(mode);
            self.set_composer(&c.body.text, window, cx);
        }
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// Cancel: unsent text is asked about first (the terminal's discard question); else the box goes back
    /// to an empty new comment and the timeline has the keyboard. The box stays docked.
    pub fn cancel_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The terminal's `cancel_composer`: a comment on its way out is not cancelled.
        if self.sending {
            return self.say(msg::item_view::WHY_SENDING.get().to_string(), cx);
        }
        if !self.composer_dirty(cx) {
            return self.reset_composer(window, cx);
        }
        let me = cx.entity().downgrade();
        crate::dialogs::ask_discard(window, cx, move |window, cx| {
            let _ = me.update(cx, |this, cx| this.reset_composer(window, cx));
        });
    }

    /// Esc on the list, the frame's cross or Conversation: Close. A comment holding typed text asks first
    /// (the terminal's `request_close` through its `DiscardGuard`); Discard throws it away and closes.
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.composer_dirty(cx) {
            return self.leave(cx);
        }
        let me = cx.entity().downgrade();
        crate::dialogs::ask_discard(window, cx, move |window, cx| {
            let _ = me.update(cx, |this, cx| {
                this.reset_composer(window, cx);
                this.leave(cx);
            });
        });
    }

    fn reset_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compose = None;
        self.ensure_composer();
        self.dismiss_ai(cx);
        self.internal = false;
        self.set_composer("", window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Posts what the composer holds, as the mode says. It goes out at once; nothing is journaled.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let avail = self.avail(cx);
        if let Some(why) = avail.send {
            return self.say(why.to_string(), cx);
        }
        if self.sending {
            return;
        }
        let body = self.composer_text(cx).trim().to_string();
        let what = match self.compose.clone() {
            Some(Compose::Reply {
                discussion: Some(d),
                ..
            }) => Write::Reply {
                discussion_id: d,
                body,
            },
            Some(Compose::Reply { who, .. }) => Write::Post {
                body: format!("@{who} {body}"),
                internal: self.internal,
            },
            Some(Compose::Edit { id }) => Write::Edit { id, body },
            _ => Write::Post {
                body,
                internal: self.internal,
            },
        };
        self.sending = true;
        self.write_rx = Some(worker::write(self.factory.clone(), self.source(), what));
        self.say(msg::item_view::SENDING.get().to_string(), cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `d`: deletes your selected comment, after asking.
    pub fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = self.avail(cx).delete {
            return self.say(why.to_string(), cx);
        }
        let Some(c) = self.selected_comment().cloned() else {
            return;
        };
        use crate::dialogs::{self, Choice, Spec};
        use msg::item_view as m;
        let me = cx.entity().downgrade();
        // The terminal UI's question (`item_view::input::ask_delete`): [Keep] [Delete], the focus on Keep
        // (a stray Enter keeps the comment), Delete drawn as the primary button.
        let spec = Spec {
            title: m::DELETE_TITLE.get().to_string(),
            lines: vec![m::DELETE_BODY.get().to_string()],
            choices: vec![
                Choice::new(m::DELETE_KEEP.get()),
                Choice::new(m::DELETE_CONFIRM.get()).lit(),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        };
        dialogs::open_buttons(
            window,
            cx,
            spec,
            0,
            move |ix, cx| {
                if ix == 1 {
                    let _ = me.update(cx, |this, cx| this.confirm_delete(c.id.clone(), cx));
                }
            },
            || {},
        );
    }

    fn confirm_delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.sending = true;
        self.write_rx = Some(worker::write(
            self.factory.clone(),
            self.source(),
            Write::Delete { id },
        ));
        cx.notify();
    }
}

/// `> line` for every line of the comment, then an empty line to type under.
fn quoted(c: &Comment) -> String {
    let mut out = String::new();
    for line in c.body.text.lines() {
        out.push_str("> ");
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out
}
