//! "Compose commits with AI": the review of a plan that splits the working changes into logical commits,
//! and the one action that creates them.
//!
//! The model proposes `[{message, files}]`, already validated against the real change set. The dialog
//! lets the user reorder the commits, edit a message, move a file to the previous or next commit or into a
//! commit of its own, and drop a commit (its files then stay uncommitted). Creating runs
//! `Action::ComposeCommits`: unstage everything, then per commit stage its files and commit. That is ONE
//! undo entry, the working tree is never touched, and nothing here can lose work.
//!
//! Keyboard: Tab moves between the messages and buttons, `Ctrl+S`, `Ctrl+Enter` and `Alt+Enter` create
//! (`compose.apply`), Escape and the close control cancel; every button has a mouse twin.

use gitpoulpi_i18n::msg::compose_ui as msg;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use crate::theme::Skin;

/// One commit of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub message: String,
    pub files: Vec<String>,
    /// Left out: its files stay uncommitted.
    pub dropped: bool,
}

/// The plan under review (the pure part: the messages live in the view's fields while it is open).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub items: Vec<Item>,
}

impl Plan {
    pub fn new(plan: Vec<(String, Vec<String>)>) -> Self {
        Self {
            items: plan
                .into_iter()
                .map(|(message, files)| Item {
                    message,
                    files,
                    dropped: false,
                })
                .collect(),
        }
    }

    /// The commits that will be made.
    pub fn kept(&self) -> Vec<(String, Vec<String>)> {
        self.items
            .iter()
            .filter(|i| !i.dropped && !i.files.is_empty())
            .map(|i| (i.message.clone(), i.files.clone()))
            .collect()
    }

    /// Why the plan cannot be created, if it cannot.
    pub fn problem(&self) -> Option<String> {
        let kept = self.kept();
        if kept.is_empty() {
            return Some(msg::NOTHING_TO_COMMIT.get().to_string());
        }
        kept.iter()
            .find(|(m, _)| m.trim().is_empty())
            .map(|(m, _)| msg::empty_message(format!("{m:?}")))
    }

    /// Moves commit `i` by `delta` places; the new index when it moved.
    pub fn move_commit(&mut self, i: usize, delta: isize) -> Option<usize> {
        let to = i
            .checked_add_signed(delta)
            .filter(|t| *t < self.items.len())?;
        self.items.swap(i, to);
        Some(to)
    }

    pub fn toggle_drop(&mut self, i: usize) {
        if let Some(item) = self.items.get_mut(i) {
            item.dropped = !item.dropped;
        }
    }

    /// Moves file `f` of commit `i` into the previous (`delta < 0`) or next commit. Returns the index of
    /// the commit that now holds it, and whether the source commit became empty and was removed.
    pub fn move_file(&mut self, i: usize, f: usize, delta: isize) -> Option<(usize, bool)> {
        let to = i
            .checked_add_signed(delta)
            .filter(|t| *t < self.items.len())?;
        if f >= self.items[i].files.len() {
            return None;
        }
        let file = self.items[i].files.remove(f);
        self.items[to].files.push(file);
        if self.items[i].files.is_empty() {
            self.items.remove(i);
            let at = if to > i { to - 1 } else { to };
            return Some((at, true));
        }
        Some((to, false))
    }

    /// Splits file `f` of commit `i` out into a commit of its own, right after `i`. `None` when it is the
    /// commit's only file.
    pub fn split_out(&mut self, i: usize, f: usize) -> Option<usize> {
        if self.items.get(i)?.files.len() < 2 || f >= self.items[i].files.len() {
            return None;
        }
        let file = self.items[i].files.remove(f);
        self.items.insert(
            i + 1,
            Item {
                message: msg::NEW_COMMIT_MESSAGE.get().to_string(),
                files: vec![file],
                dropped: false,
            },
        );
        Some(i + 1)
    }
}

type Created = Box<dyn FnOnce(Vec<(String, Vec<String>)>, &mut Window, &mut App)>;

struct Open(WeakEntity<ComposeView>);
impl Global for Open {}

/// The open review, if any.
pub fn current(cx: &App) -> Option<Entity<ComposeView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

pub struct ComposeView {
    plan: Plan,
    /// One message field per commit of `plan`, in the same order.
    fields: Vec<Entity<TextareaState>>,
    error: Option<String>,
    on_create: Option<Created>,
    focus: FocusHandle,
}

impl ComposeView {
    fn new(plan: Plan, on_create: Created, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            plan,
            fields: Vec::new(),
            error: None,
            on_create: Some(on_create),
            focus: cx.focus_handle(),
        };
        let messages: Vec<String> = view.plan.items.iter().map(|i| i.message.clone()).collect();
        view.fields = messages
            .into_iter()
            .map(|m| Self::field(m, window, cx))
            .collect();
        view
    }

    fn field(
        message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        cx.new(|cx| {
            let mut s = TextareaState::new(window, cx).auto_grow(1, 5);
            s.set_value(message, window, cx);
            s
        })
    }

    /// The plan as the fields hold it now.
    pub fn plan(&self, cx: &App) -> Plan {
        let mut plan = self.plan.clone();
        for (item, field) in plan.items.iter_mut().zip(&self.fields) {
            item.message = field.read(cx).value().to_string();
        }
        plan
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Replaces the plan's messages with what the fields hold, so a structural change keeps the edits.
    fn sync(&mut self, cx: &App) {
        self.plan = self.plan(cx);
    }

    pub fn move_commit(&mut self, i: usize, delta: isize, cx: &mut Context<Self>) {
        self.sync(cx);
        if let Some(to) = self.plan.move_commit(i, delta) {
            self.fields.swap(i, to);
        }
        cx.notify();
    }

    pub fn toggle_drop(&mut self, i: usize, cx: &mut Context<Self>) {
        self.plan.toggle_drop(i);
        cx.notify();
    }

    pub fn move_file(&mut self, i: usize, f: usize, delta: isize, cx: &mut Context<Self>) {
        self.sync(cx);
        if let Some((_, removed)) = self.plan.move_file(i, f, delta) {
            if removed {
                self.fields.remove(i);
            }
        }
        cx.notify();
    }

    pub fn split_out(&mut self, i: usize, f: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sync(cx);
        if let Some(at) = self.plan.split_out(i, f) {
            let message = self.plan.items[at].message.clone();
            let field = Self::field(message, window, cx);
            self.fields.insert(at, field);
        }
        cx.notify();
    }

    /// `Ctrl+S`, `Ctrl+Enter` or the button: validates, then hands the plan over and closes.
    pub fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let plan = self.plan(cx);
        if let Some(why) = plan.problem() {
            self.error = Some(why);
            cx.notify();
            return;
        }
        let Some(done) = self.on_create.take() else {
            return;
        };
        window.close_dialog(cx);
        let kept = plan.kept();
        window.defer(cx, move |window, cx| done(kept, window, cx));
    }

    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_create = None;
        window.close_dialog(cx);
    }
}

impl Focusable for ComposeView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.fields
            .first()
            .map(|f| f.read(cx).focus_handle(cx))
            .unwrap_or_else(|| self.focus.clone())
    }
}

impl Render for ComposeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let button = |id: SharedString, label: String, primary: bool| {
            div()
                .id(id)
                .px_2()
                .h(px(24.0))
                .flex()
                .items_center()
                .rounded(px(3.0))
                .border_1()
                .border_color(if primary { skin.accent } else { skin.border })
                .text_xs()
                .text_color(skin.text)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(label)
        };
        let count = self.plan.kept().len() as u64;
        let files: usize = self.plan.items.iter().map(|i| i.files.len()).sum();
        let mut cards = v_flex().gap_2();
        for (i, item) in self.plan.items.iter().enumerate() {
            let mut files_col = v_flex().gap_1().pl_3();
            for (f, file) in item.files.iter().enumerate() {
                let (m1, m2, m3) = (me.clone(), me.clone(), me.clone());
                files_col = files_col.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .child(div().flex_1().truncate().child(file.clone()))
                        .child(
                            button(
                                SharedString::from(format!("prev-{i}-{f}")),
                                msg::CTL_PREVIOUS.get().to_string(),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                let _ = m1.update(cx, |v, cx| v.move_file(i, f, -1, cx));
                            }),
                        )
                        .child(
                            button(
                                SharedString::from(format!("next-{i}-{f}")),
                                msg::CTL_NEXT.get().to_string(),
                                false,
                            )
                            .on_click(move |_, _, cx| {
                                let _ = m2.update(cx, |v, cx| v.move_file(i, f, 1, cx));
                            }),
                        )
                        .child(
                            button(
                                SharedString::from(format!("own-{i}-{f}")),
                                msg::CTL_OWN.get().to_string(),
                                false,
                            )
                            .on_click(move |_, window, cx| {
                                let _ = m3.update(cx, |v, cx| v.split_out(i, f, window, cx));
                            }),
                        ),
                );
            }
            let (m_up, m_down, m_drop) = (me.clone(), me.clone(), me.clone());
            let drop_label = if item.dropped {
                msg::CTL_RESTORE.get().to_string()
            } else {
                msg::CTL_DROP.get().to_string()
            };
            cards = cards.child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(skin.border)
                    .rounded(px(3.0))
                    .when(item.dropped, |d| d.opacity(0.5))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().text_xs().text_color(skin.muted).child(
                                if item.dropped {
                                    msg::row_files_dropped(item.files.len() as u64)
                                } else {
                                    format!("{} {}", i + 1, msg::row_files(item.files.len() as u64))
                                },
                            ))
                            .child(
                                button(
                                    SharedString::from(format!("up-{i}")),
                                    "\u{2191}".to_string(),
                                    false,
                                )
                                .on_click(move |_, _, cx| {
                                    let _ = m_up.update(cx, |v, cx| v.move_commit(i, -1, cx));
                                }),
                            )
                            .child(
                                button(
                                    SharedString::from(format!("down-{i}")),
                                    "\u{2193}".to_string(),
                                    false,
                                )
                                .on_click(move |_, _, cx| {
                                    let _ = m_down.update(cx, |v, cx| v.move_commit(i, 1, cx));
                                }),
                            )
                            .child(
                                button(SharedString::from(format!("drop-{i}")), drop_label, false)
                                    .on_click(move |_, _, cx| {
                                        let _ = m_drop.update(cx, |v, cx| v.toggle_drop(i, cx));
                                    }),
                            ),
                    )
                    .child(Textarea::new(&self.fields[i]))
                    .child(files_col),
            );
        }
        let (m_ok, m_cancel) = (me.clone(), me.clone());
        v_flex()
            .key_context("GpCompose")
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let ks = &ev.keystroke;
                    let enter = ks.key == "enter" && (ks.modifiers.control || ks.modifiers.alt);
                    if enter || (ks.modifiers.control && ks.key == "s") {
                        this.create(window, cx);
                    }
                }),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(px(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(msg::TITLE.get().to_string()),
            )
            .child(
                div()
                    .text_sm()
                    .child(msg::proposes(self.plan.items.len() as u64, files as u64)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::REVIEW_HINT.get().to_string()),
            )
            .child(
                div()
                    .id("compose-body")
                    .max_h(px(420.0))
                    .overflow_y_scroll()
                    .child(cards),
            )
            .when_some(self.error.clone(), |d, why| {
                d.child(
                    div()
                        .id("compose-error")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(why),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        button(
                            "compose-cancel".into(),
                            gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
                            false,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = m_cancel.update(cx, |v, cx| v.cancel(window, cx));
                        }),
                    )
                    .child(
                        button("compose-create".into(), msg::create(count), true).on_click(
                            move |_, window, cx| {
                                let _ = m_ok.update(cx, |v, cx| v.create(window, cx));
                            },
                        ),
                    ),
            )
    }
}

/// Opens the review of `plan`. `on_create` runs with the commits to make once the dialog is gone.
pub fn open(
    plan: Vec<(String, Vec<String>)>,
    window: &mut Window,
    cx: &mut App,
    on_create: impl FnOnce(Vec<(String, Vec<String>)>, &mut Window, &mut App) + 'static,
) -> Entity<ComposeView> {
    let view = cx.new(|cx| ComposeView::new(Plan::new(plan), Box::new(on_create), window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(px(640.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan::new(vec![
            ("one".into(), vec!["a".into(), "b".into()]),
            ("two".into(), vec!["c".into()]),
        ])
    }

    #[test]
    fn a_file_moves_to_the_next_commit_and_an_emptied_commit_goes() {
        let mut p = plan();
        assert_eq!(p.move_file(0, 0, 1), Some((1, false)));
        assert_eq!(p.items[1].files, vec!["c", "a"]);
        assert_eq!(p.move_file(1, 1, -1), Some((0, false)));
        let mut p = plan();
        assert_eq!(p.move_file(1, 0, -1), Some((0, true)));
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.items[0].files, vec!["a", "b", "c"]);
        assert_eq!(p.move_file(0, 0, -1), None, "no previous commit");
    }

    #[test]
    fn dropping_keeps_files_out_and_an_all_dropped_plan_is_refused() {
        let mut p = plan();
        p.toggle_drop(0);
        assert_eq!(p.kept().len(), 1);
        p.toggle_drop(1);
        assert!(p.problem().is_some());
    }

    #[test]
    fn splitting_out_needs_a_second_file_and_an_empty_message_is_refused() {
        let mut p = plan();
        assert_eq!(p.split_out(1, 0), None);
        assert_eq!(p.split_out(0, 1), Some(1));
        assert_eq!(p.items[1].files, vec!["b"]);
        p.items[0].message = "  ".into();
        assert!(p.problem().is_some());
    }

    #[test]
    fn commits_reorder() {
        let mut p = plan();
        assert_eq!(p.move_commit(0, 1), Some(1));
        assert_eq!(p.items[0].message, "two");
        assert_eq!(p.move_commit(0, -1), None);
    }
}
