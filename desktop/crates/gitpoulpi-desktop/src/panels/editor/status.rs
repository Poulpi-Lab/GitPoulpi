//! The status bar's menus: encoding (reopen with, or convert to), line breaks and indentation. Each is the
//! searchable list dialog over the rows the terminal UI's status menus offer; choosing a row acts at once.
//! The same menus open from the palette (`StatusMenu` is the shared vocabulary).

use std::rc::Rc;

use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_app::text::doc::{Doc, Indent};
use gitpoulpi_core::textconv::{self as charset, Charset, Eol};
use gitpoulpi_i18n::msg::editor as msg;
use gpui_kit::{App, Context, SharedString, Window};

use super::{stamp, EditorPanel};
use crate::commands::picker::{self, PickRow, Provider, Texts};
use crate::dialogs::{self, Choice, Spec};

fn eol_value(eol: Eol) -> &'static str {
    match eol {
        Eol::Lf => "lf",
        Eol::Crlf => "crlf",
        Eol::Cr => "cr",
        Eol::Mixed => "mixed",
    }
}

/// `LF`, `CRLF`, `CR` or the translated "Mixed".
pub fn eol_label(eol: Eol) -> String {
    match eol {
        Eol::Mixed => msg::EOL_MIXED.get().to_string(),
        other => other.code().unwrap_or_default().to_string(),
    }
}

/// The indentation chip's text: `Spaces: 4` or `Tabs: 4`.
pub fn indent_label(doc: &Doc) -> String {
    match doc.indent() {
        Indent::Tabs => msg::indent_tabs_size(doc.tab_cols() as u64),
        _ => msg::indent_spaces(doc.tab_cols() as u64),
    }
}

fn row(
    label: impl Into<SharedString>,
    mark: bool,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: if mark {
            "\u{2713}".into()
        } else {
            SharedString::default()
        },
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(run),
    }
}

fn texts(title: &str) -> Texts {
    let t = title.to_string();
    Texts {
        title: Rc::new(move |_, _| t.clone()),
        placeholder: gitpoulpi_i18n::msg::editor::FIND.get().into(),
        empty: gitpoulpi_i18n::msg::editor::FIND_NONE.get().into(),
    }
}

fn filtered(rows: Vec<PickRow>, query: &str) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    rows.into_iter()
        .filter(|r| q.is_empty() || r.label.to_lowercase().contains(&q))
        .collect()
}

impl EditorPanel {
    /// Opens a status menu (a click on its chip, or the palette).
    pub fn open_menu(&mut self, kind: StatusMenu, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        let rows: Vec<PickRow> = match kind {
            StatusMenu::Encoding => vec![
                row(msg::ENC_REOPEN.get(), false, {
                    let me = me.clone();
                    move |window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.open_menu(StatusMenu::Reopen, window, cx)
                        });
                    }
                }),
                row(msg::ENC_CONVERT.get(), false, {
                    let me = me.clone();
                    move |window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.open_menu(StatusMenu::Convert, window, cx)
                        });
                    }
                }),
            ],
            StatusMenu::Reopen | StatusMenu::Convert => charset::ALL
                .iter()
                .map(|&cs| {
                    let me = me.clone();
                    row(cs.name(), cs == self.doc.charset(), move |window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            if kind == StatusMenu::Reopen {
                                this.reopen_as(cs, window, cx)
                            } else {
                                this.convert_to(cs, cx)
                            }
                        });
                    })
                })
                .collect(),
            StatusMenu::LineEndings => [
                (Eol::Lf, msg::EOL_TO_LF.get()),
                (Eol::Crlf, msg::EOL_TO_CRLF.get()),
                (Eol::Cr, msg::EOL_TO_CR.get()),
            ]
            .into_iter()
            .map(|(eol, label)| {
                let me = me.clone();
                row(label, self.doc.eol() == eol, move |_, cx| {
                    let _ = me.update(cx, |this, cx| this.convert_eol(eol, cx));
                })
            })
            .collect(),
            StatusMenu::Indentation => {
                let mut rows = Vec::new();
                let tabs = matches!(self.doc.indent(), Indent::Tabs);
                for (label, to_tabs) in
                    [(msg::IND_SPACES.get(), false), (msg::IND_TABS.get(), true)]
                {
                    let me = me.clone();
                    rows.push(row(label, tabs == to_tabs, move |_, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.doc.set_indent_tabs(to_tabs);
                            this.say(msg::ind_set(this.doc.indent_label()), cx);
                            cx.notify();
                        });
                    }));
                }
                for n in 1..=8u64 {
                    let me = me.clone();
                    rows.push(row(
                        msg::ind_size(n),
                        self.doc.tab_cols() as u64 == n,
                        move |_, cx| {
                            let _ = me.update(cx, |this, cx| {
                                this.doc.set_tab_size(n as usize);
                                this.say(msg::ind_set(this.doc.indent_label()), cx);
                                cx.notify();
                            });
                        },
                    ));
                }
                for (label, to_tabs) in [
                    (msg::IND_TO_SPACES.get(), false),
                    (msg::IND_TO_TABS.get(), true),
                ] {
                    let me = me.clone();
                    rows.push(row(label, false, move |_, cx| {
                        let _ = me.update(cx, |this, cx| {
                            let n = this.doc.convert_indent(to_tabs);
                            this.edited(cx);
                            this.say(
                                if n == 0 {
                                    msg::IND_NOTHING.get().to_string()
                                } else {
                                    msg::ind_converted(n as u64)
                                },
                                cx,
                            );
                        });
                    }));
                }
                rows
            }
        };
        let title = match kind {
            StatusMenu::Encoding | StatusMenu::Reopen | StatusMenu::Convert => {
                msg::ENC_REOPEN.get()
            }
            StatusMenu::LineEndings => msg::EOL_TO_LF.get(),
            StatusMenu::Indentation => msg::IND_SPACES.get(),
        };
        // A combobox: the list hangs from its chip (the terminal UI's status menus). A chip the bar dropped for
        // room was not painted: the list opens as the searchable dialog (the palette's way in).
        let chip = self.chip_at[chip_index(kind)].get();
        if chip.size.width.as_f32() > 0.0 {
            self.open_status_list(kind, rows, chip, window, cx);
            return;
        }
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, texts(title), provider);
    }

    /// The status list `kind` as a combobox under its chip: the rows' marks become the `✓` of the choice in
    /// force; picking a row runs it once the list is gone.
    fn open_status_list(
        &mut self,
        kind: StatusMenu,
        rows: Vec<PickRow>,
        chip: gpui_kit::Bounds<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::combo_popup::{ComboEvent, ComboPopup, ComboRow};
        use gpui_kit::{AppContext as _, Focusable as _};
        self.close_status_list(window, cx);
        let combo_rows = rows
            .iter()
            .enumerate()
            .map(|(i, r)| ComboRow::new(r.label.to_string(), i.to_string(), !r.shortcut.is_empty()))
            .collect();
        let back_to = window.focused(cx);
        let view = cx.new(|cx| ComboPopup::new(combo_rows, chip, list_prefix(kind), cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            move |this, _, ev: &ComboEvent, window, cx| {
                let ev = ev.clone();
                this.close_status_list(window, cx);
                if let ComboEvent::Picked(i) = ev {
                    if let Some(run) = i
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| rows.get(i))
                        .map(|r| r.run.clone())
                    {
                        // The row updates this editor: it runs once this event is done with it.
                        window.defer(cx, move |window, cx| run(window, cx));
                    }
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.status_list = Some(crate::combo_popup::Open {
            view,
            target: kind,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn close_status_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.status_list.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// The open status list, drawn over the window (`view.rs`).
    pub(super) fn status_list_overlay(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        self.status_list
            .as_ref()
            .map(|o| crate::combo_popup::overlay(&o.view, window, cx))
    }

    /// Which status list is open, if one is (tests).
    pub fn open_status_list_kind(&self) -> Option<StatusMenu> {
        self.status_list.as_ref().map(|o| o.target)
    }

    /// Where the status chip of `kind` was painted (a cell its canvas fills each frame).
    pub(super) fn chip_cell(
        &self,
        kind: StatusMenu,
    ) -> std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>> {
        self.chip_at[chip_index(kind)].clone()
    }

    /// Forgets where the chips were: the frame that paints them sets them again.
    pub(super) fn forget_chips(&self) {
        for c in &self.chip_at {
            c.set(gpui_kit::Bounds::default());
        }
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        super::TextHost::edited(self, cx);
    }

    fn convert_to(&mut self, cs: Charset, cx: &mut Context<Self>) {
        let shown = self.shown();
        let said = match self.doc.convert_charset(cs) {
            Ok(true) => msg::enc_converted(&shown, cs.name()),
            Ok(false) => msg::enc_already(&shown, cs.name()),
            Err(why) => {
                msg::enc_unencodable(cs.name(), why.count, format!("{:?}", why.ch), why.line)
            }
        };
        self.say(said, cx);
        cx.notify();
    }

    fn convert_eol(&mut self, to: Eol, cx: &mut Context<Self>) {
        self.surface.follow = true;
        let said = if self.doc.convert_eol(to) {
            msg::eol_converted(eol_label(to))
        } else {
            msg::eol_already(eol_label(to))
        };
        let _ = eol_value(to);
        self.say(said, cx);
        cx.notify();
    }

    /// Reads the file's bytes again in `cs`; unsaved changes would be lost, so it asks first.
    pub fn reopen_as(&mut self, cs: Charset, window: &mut Window, cx: &mut Context<Self>) {
        if !self.doc.is_dirty() {
            return self.reopen_now(cs, cx);
        }
        let me = cx.weak_entity();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::PROMPT_TITLE.get().to_string(),
                lines: vec![msg::prompt_reopen(self.shown(), cs.name())],
                choices: vec![
                    Choice::new(msg::SAVE.get()),
                    Choice::destructive(msg::DISCARD.get()),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                let _ = me.update(cx, |this, cx| match ix {
                    0 => {
                        this.save_unchecked(cx);
                        if !this.doc.is_dirty() {
                            this.reopen_now(cs, cx);
                        }
                    }
                    1 => this.reopen_now(cs, cx),
                    _ => {}
                });
            },
            || {},
        );
    }

    fn save_unchecked(&mut self, cx: &mut Context<Self>) {
        self.overwrite_now(cx);
    }

    pub(super) fn reopen_now(&mut self, cs: Charset, cx: &mut Context<Self>) {
        let shown = self.shown();
        let bytes = match std::fs::read(&self.abs) {
            Ok(b) => b,
            Err(e) => return self.say(msg::cannot_read(&shown, e), cx),
        };
        match Doc::decode_as(&bytes, Some(cs)) {
            Ok(mut doc) => {
                doc.continue_from(&self.doc);
                let mut at = self.doc.cursor().min(doc.text().len());
                while !doc.text().is_char_boundary(at) {
                    at -= 1;
                }
                doc.set_cursor(at, false);
                let name = doc.charset().name();
                self.doc = doc;
                self.stamp = stamp(&self.abs);
                self.find = None;
                if let Some(hl) = self.hl.as_mut() {
                    hl.invalidate_from(0);
                }
                self.surface.follow = true;
                self.say(msg::enc_reopened(&shown, name), cx);
                cx.notify();
            }
            Err(why) => self.say(why.message(&shown), cx),
        }
    }
}

/// The chip a status list hangs from: the encoding's lists (reopen, convert) hang from the encoding chip.
fn chip_index(kind: StatusMenu) -> usize {
    match kind {
        StatusMenu::Encoding | StatusMenu::Reopen | StatusMenu::Convert => 0,
        StatusMenu::LineEndings => 1,
        StatusMenu::Indentation => 2,
    }
}

/// The list's selector prefix (`{prefix}-list`, `{prefix}-row-{n}`).
fn list_prefix(kind: StatusMenu) -> &'static str {
    match kind {
        StatusMenu::Encoding => "editor-enc",
        StatusMenu::Reopen => "editor-enc-reopen",
        StatusMenu::Convert => "editor-enc-convert",
        StatusMenu::LineEndings => "editor-eol",
        StatusMenu::Indentation => "editor-indent",
    }
}
