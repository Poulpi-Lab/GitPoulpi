//! Issue references in the window: the references of the selected commit's message that can be opened, and
//! the chooser that types a reference into the commit message (the composer's `#` button, `Alt+R`).

use std::rc::Rc;

use gitpoulpi_i18n::msg;
use gpui_kit::{App, Context, Window};

use super::Workspace;
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};

fn row(label: String, run: impl Fn(&mut Window, &mut App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: "".into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(run),
    }
}

impl Workspace {
    /// The references of the selected commit's message that resolve, as `(label, url)`.
    pub(crate) fn commit_references(&self, cx: &App) -> Vec<(String, String)> {
        let Some(message) = self.log.read(cx).selected_message() else {
            return Vec::new();
        };
        let ctx = self.refs.read(cx).hosting().read(cx).ui().ref_context();
        crate::hosting::refs::commit_references(&message, &ctx)
    }

    /// "Open Commit Reference": the only reference opens at once, several are chosen from a list.
    pub(crate) fn open_commit_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let refs = self.commit_references(cx);
        match refs.as_slice() {
            [] => self.say(msg::hosting_ui::WHY_NO_COMMIT_REFS.get(), cx),
            [(_, url)] => self.open_reference_url(url.clone(), cx),
            _ => {
                let me = cx.entity().downgrade();
                let rows: Vec<PickRow> = refs
                    .into_iter()
                    .map(|(label, url)| {
                        let me = me.clone();
                        row(label, move |_, cx| {
                            let url = url.clone();
                            let _ = me.update(cx, |ws, cx| ws.open_reference_url(url, cx));
                        })
                    })
                    .collect();
                let title = msg::hosting_ui::OPEN_REFERENCE.get();
                let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
                picker::open(window, cx, simple_texts(title, title), provider);
            }
        }
    }

    fn open_reference_url(&mut self, url: String, cx: &mut Context<Self>) {
        cx.open_url(&url);
        self.say(msg::hosting_ui::opened_in_browser(&url), cx);
    }

    /// "Insert Issue Reference": a chooser (the branch's own reference first), and the pick is typed into
    /// the commit message.
    pub(crate) fn pick_issue_ref(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self
            .refs
            .read(cx)
            .hosting()
            .read(cx)
            .ui()
            .issue_ref_options();
        if options.is_empty() {
            return self.say(msg::hosting_ui::WHY_NO_ISSUES.get(), cx);
        }
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = options
            .into_iter()
            .map(|(label, reference)| {
                let me = me.clone();
                row(label, move |window, cx| {
                    let reference = reference.clone();
                    let _ = me.update(cx, |ws, cx| ws.insert_issue_ref(&reference, window, cx));
                })
            })
            .collect();
        let title = msg::hosting_ui::SELECT.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    /// Types `reference` into the commit message and says so.
    pub fn insert_issue_ref(
        &mut self,
        reference: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.right
            .update(cx, |r, cx| r.insert_issue_ref(reference, window, cx));
        self.say(msg::composer::issue_ref_inserted(reference), cx);
    }
}
