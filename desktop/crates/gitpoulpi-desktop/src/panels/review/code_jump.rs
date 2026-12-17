//! From a code thread of the conversation to its code: the Files page opens the file, the keyboard lands on
//! the thread (the diff shows its line) and a folded thread is opened. The review reads the request first,
//! so a jump asked before the files are in waits for them.

use gitpoulpi_app::palette::vocab::item::CodeRef;
use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::Context;

use super::model::NoteKind;
use super::ReviewView;

impl ReviewView {
    /// Opens the Files page on the code `code` is about (now, or once the request is read).
    pub fn open_code(&mut self, code: CodeRef, cx: &mut Context<Self>) {
        self.set_tab(Tab::Files, cx);
        self.ov_return = Some(code.thread_id.clone());
        self.goto = Some(code);
        self.apply_goto(cx);
    }

    /// Makes a waiting jump, once the files and threads are there.
    pub(super) fn apply_goto(&mut self, cx: &mut Context<Self>) {
        if self.loaded.is_none() {
            return;
        }
        let Some(code) = self.goto.take() else {
            return;
        };
        let Some(file) = self.files.iter().position(|f| {
            let path = f.path.to_string_lossy();
            path == code.path.as_str()
                || f.renamed_from
                    .as_ref()
                    .is_some_and(|p| p.to_string_lossy() == code.path.as_str())
        }) else {
            return self.say(msg::thread_not_in_diff(&code.path), cx);
        };
        self.select_file(file, cx);
        self.shown = file;
        let thread = self.loaded.as_ref().and_then(|l| {
            l.host
                .threads
                .iter()
                .position(|t| t.id == code.thread_id)
                .or_else(|| {
                    l.host.threads.iter().position(|t| {
                        t.path == code.path
                            && t.line == code.line
                            && t.original_line == code.original_line
                    })
                })
        });
        if let Some(i) = thread {
            if let Some(l) = self.loaded.as_ref() {
                self.folded.remove(&l.host.threads[i].id);
            }
            self.select_note(NoteKind::Thread(i), cx);
        }
        cx.notify();
    }
}
