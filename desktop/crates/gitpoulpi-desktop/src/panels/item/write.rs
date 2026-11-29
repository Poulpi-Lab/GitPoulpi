//! Writing in the conversation: the composer (a new comment, a reply, a quote, an edit), sending, and
//! deleting your own comment after asking. A write goes out at once and is not journaled: the host owns
//! the result.

use gitpoulpi_hosting::conversation::Comment;
use gitpoulpi_i18n::msg;
use gpui_kit::{Context, Focusable as _, Window};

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

    pub fn start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.avail(cx).composer {
            return self.say(msg::item_view::WHY_NO_COMMENT.get().to_string(), cx);
        }
        self.compose = Some(Compose::New);
        self.set_composer("", window, cx);
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// `r` (reply) or `Shift+Q` (reply with the entry's text quoted).
    pub fn start_reply(&mut self, quote: bool, window: &mut Window, cx: &mut Context<Self>) {
        let avail = self.avail(cx);
        if let Some(why) = if quote { avail.quote } else { avail.reply } {
            return self.say(why.to_string(), cx);
        }
        let Some(c) = self.selected_comment().cloned() else {
            return;
        };
        let who = c.author.display.clone();
        self.compose = Some(if quote {
            Compose::New
        } else {
            Compose::Reply {
                id: c.id.clone(),
                discussion: c.discussion_id.clone(),
                who,
            }
        });
        let text = if quote { quoted(&c) } else { String::new() };
        self.set_composer(&text, window, cx);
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
        self.compose = Some(Compose::Edit { id: c.id.clone() });
        self.set_composer(&c.body.text, window, cx);
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn cancel_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compose = None;
        self.dismiss_ai(cx);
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
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: msg::item_view::PALETTE_DELETE.get().to_string(),
            lines: vec![c.body.text.lines().next().unwrap_or("").to_string()],
            choices: vec![
                Choice::destructive(msg::item_view::PALETTE_DELETE.get().to_string()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: msg::diff_actions::CONFIRM_HINT.get().to_string(),
            // A destructive answer is never the default: a stray Enter answers nothing.
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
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
