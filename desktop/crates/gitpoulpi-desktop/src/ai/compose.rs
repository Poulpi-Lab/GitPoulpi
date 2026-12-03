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

use crate::movable::Movable as _;
use crate::zoom::zpx;
use gitpoulpi_i18n::msg::compose_ui as msg;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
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
    /// Its files are listed under it (`ui.composer_files` sets how proposals open).
    pub expanded: bool,
}

/// The plan under review (the pure part: the messages live in the view's fields while it is open).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub items: Vec<Item>,
    /// How a proposal opens, new ones included (`ui.composer_files`, the terminal UI's `default_expanded`).
    pub default_expanded: bool,
}

impl Plan {
    pub fn new(plan: Vec<(String, Vec<String>)>) -> Self {
        Self::with_expanded(plan, true)
    }

    /// The plan with every proposal open (`expanded`) or folded to its commit row.
    pub fn with_expanded(plan: Vec<(String, Vec<String>)>, expanded: bool) -> Self {
        Self {
            items: plan
                .into_iter()
                .map(|(message, files)| Item {
                    message,
                    files,
                    dropped: false,
                    expanded,
                })
                .collect(),
            default_expanded: expanded,
        }
    }

    /// Opens or folds proposal `i` (`None` flips it).
    pub fn toggle_expanded(&mut self, i: usize, on: Option<bool>) {
        if let Some(item) = self.items.get_mut(i) {
            item.expanded = on.unwrap_or(!item.expanded);
        }
    }

    /// `*`: opens every proposal, or folds them all when all are open.
    pub fn toggle_all(&mut self) {
        let on = !self.items.iter().all(|i| i.expanded);
        for item in &mut self.items {
            item.expanded = on;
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
        self.move_file_to(i, f, to)
    }

    /// Moves file `f` of commit `i` to the end of commit `to` (another one). Returns the index of the commit
    /// that now holds it, and whether the source commit became empty and was removed.
    pub fn move_file_to(&mut self, i: usize, f: usize, to: usize) -> Option<(usize, bool)> {
        if i == to || to >= self.items.len() || i >= self.items.len() {
            return None;
        }
        if f >= self.items[i].files.len() {
            return None;
        }
        let file = self.items[i].files.remove(f);
        self.items[to].files.push(file);
        // The file stays in sight where it went.
        self.items[to].expanded = true;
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
                expanded: self.default_expanded,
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
    /// The plan has a commit the fields do not yet (made in `render`, which has the window).
    pending_fields: bool,
    error: Option<String>,
    on_create: Option<Created>,
    /// The file the keys act on: commit `.0`, file `.1` of it.
    selected: Option<(usize, usize)>,
    focus: FocusHandle,
}

impl ComposeView {
    fn new(plan: Plan, on_create: Created, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            plan,
            fields: Vec::new(),
            pending_fields: false,
            error: None,
            on_create: Some(on_create),
            selected: None,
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

    /// Opens or folds proposal `i` (`None` flips it); folding the proposal of the selected file drops the
    /// selection.
    pub fn toggle_expanded(&mut self, i: usize, on: Option<bool>, cx: &mut Context<Self>) {
        self.plan.toggle_expanded(i, on);
        if self.selected.is_some_and(|(k, _)| k == i)
            && !self.plan.items.get(i).is_some_and(|c| c.expanded)
        {
            self.selected = None;
        }
        cx.notify();
    }

    /// Whether proposal `i` lists its files.
    pub fn expanded(&self, i: usize) -> bool {
        self.plan.items.get(i).is_some_and(|c| c.expanded)
    }

    pub fn move_file(&mut self, i: usize, f: usize, delta: isize, cx: &mut Context<Self>) {
        self.sync(cx);
        if let Some((_, removed)) = self.plan.move_file(i, f, delta) {
            if removed {
                self.fields.remove(i);
            }
        }
        self.selected = None;
        cx.notify();
    }

    /// The file the keys act on, as `(commit, file)`.
    pub fn selected(&self) -> Option<(usize, usize)> {
        self.selected
    }

    /// A file is selected (what `Composer: Move File to Commit...` needs).
    pub fn file_selected(&self) -> bool {
        self.selected.is_some()
    }

    /// Selects file `f` of commit `i` and takes the keyboard to the review itself, so a letter is a key and
    /// not text.
    pub fn select_file(&mut self, i: usize, f: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan.items.get(i).is_some_and(|c| f < c.files.len()) {
            self.selected = Some((i, f));
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Up and Down: the previous or next file of the plan.
    fn step_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let all: Vec<(usize, usize)> = self
            .plan
            .items
            .iter()
            .enumerate()
            .filter(|(_, c)| c.expanded)
            .flat_map(|(i, c)| (0..c.files.len()).map(move |f| (i, f)))
            .collect();
        if all.is_empty() {
            return;
        }
        let at = self
            .selected
            .and_then(|s| all.iter().position(|x| *x == s))
            .map_or(if delta < 0 { all.len() - 1 } else { 0 }, |p| {
                (p as isize + delta).clamp(0, all.len() as isize - 1) as usize
            });
        self.selected = Some(all[at]);
        cx.notify();
    }

    /// `m`: lists the other commits (and a new one) the selected file can go to.
    pub fn start_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dialogs::{self, Choice, Spec};
        let Some((i, f)) = self.selected else {
            self.error = Some(
                gitpoulpi_i18n::msg::palette::WHY_SELECT_A_FILE_IN_THE_REVIEW_FIRST
                    .get()
                    .to_string(),
            );
            cx.notify();
            return;
        };
        self.sync(cx);
        // One entry per other commit, then "a new commit" when the file has company.
        let mut targets: Vec<Option<usize>> = Vec::new();
        let mut choices: Vec<Choice> = Vec::new();
        for (k, item) in self.plan.items.iter().enumerate().filter(|(k, _)| *k != i) {
            let summary = item.message.lines().next().unwrap_or_default();
            choices.push(Choice::new(format!("{}. {summary}", k + 1)));
            targets.push(Some(k));
        }
        if self.plan.items[i].files.len() > 1 {
            choices.push(Choice::new(msg::NEW_COMMIT_OPTION.get()));
            targets.push(None);
        }
        if choices.is_empty() {
            self.error = Some(msg::NO_OTHER_COMMIT.get().to_string());
            cx.notify();
            return;
        }
        self.error = None;
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::SELECT_COMMIT.get().to_string(),
                lines: vec![self.plan.items[i].files[f].clone()],
                choices,
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                let Some(target) = targets.get(ix).copied() else {
                    return;
                };
                let _ = me.update(cx, |v, cx| v.finish_move(i, f, target, cx));
            },
            || {},
        );
    }

    /// Gives file `f` of commit `i` to commit `target`, or to a new commit of its own (`None`).
    fn finish_move(&mut self, i: usize, f: usize, target: Option<usize>, cx: &mut Context<Self>) {
        self.sync(cx);
        match target {
            Some(to) => {
                if let Some((at, removed)) = self.plan.move_file_to(i, f, to) {
                    if removed {
                        self.fields.remove(i);
                    }
                    let last = self.plan.items[at].files.len().saturating_sub(1);
                    self.selected = Some((at, last));
                }
            }
            None => {
                // The field of the new commit is made with a window: the plan is changed here and the
                // fields follow in `ensure_fields`.
                if self.plan.split_out(i, f).is_some() {
                    self.selected = Some((i + 1, 0));
                    self.pending_fields = true;
                } else {
                    self.error = Some(msg::ONLY_FILE.get().to_string());
                }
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        if self.pending_fields {
            // A commit the plan gained: its message field needs the window.
            self.pending_fields = false;
            let messages: Vec<String> = self.plan.items.iter().map(|i| i.message.clone()).collect();
            self.fields = messages
                .into_iter()
                .map(|m| Self::field(m, window, cx))
                .collect();
        }
        let me = cx.entity().downgrade();
        let button = |id: SharedString, label: String, primary: bool| {
            div()
                .id(id)
                .px_2()
                .h(zpx(24.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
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
                let (m1, m2, m3, m4) = (me.clone(), me.clone(), me.clone(), me.clone());
                let m_pick = me.clone();
                let on = self.selected == Some((i, f));
                let selection = skin.selection;
                files_col = files_col.child(
                    h_flex()
                        .id(SharedString::from(format!("file-{i}-{f}")))
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .when(on, move |d| d.bg(selection))
                        .on_click(move |_, window, cx| {
                            let _ = m_pick.update(cx, |v, cx| v.select_file(i, f, window, cx));
                        })
                        .child(div().flex_1().truncate().child(file.clone()))
                        .child(
                            button(
                                SharedString::from(format!("move-{i}-{f}")),
                                msg::CTL_MOVE.get().to_string(),
                                false,
                            )
                            .on_click(move |_, window, cx| {
                                let _ = m4.update(cx, |v, cx| {
                                    v.select_file(i, f, window, cx);
                                    v.start_move(window, cx);
                                });
                            }),
                        )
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
            let m_fold = me.clone();
            let expanded = item.expanded;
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
                    .rounded(zpx(3.0))
                    .when(item.dropped, |d| d.opacity(0.5))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .id(SharedString::from(format!("fold-{i}")))
                                    .debug_selector(move || format!("compose-fold-{i}"))
                                    .flex_none()
                                    .cursor_pointer()
                                    .text_color(skin.muted)
                                    .child(if expanded { "\u{25BE}" } else { "\u{25B8}" })
                                    .on_click(move |_, _, cx| {
                                        let _ = m_fold
                                            .update(cx, |v, cx| v.toggle_expanded(i, None, cx));
                                    }),
                            )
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
                    .when(expanded, |d| {
                        d.child(files_col.debug_selector(move || format!("compose-files-{i}")))
                    }),
            );
        }
        let (m_ok, m_cancel) = (me.clone(), me.clone());
        v_flex()
            .id("compose")
            .key_context("GpCompose")
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let ks = &ev.keystroke;
                    let enter = ks.key == "enter" && (ks.modifiers.control || ks.modifiers.alt);
                    if enter || (ks.modifiers.control && ks.key == "s") {
                        this.create(window, cx);
                        return;
                    }
                    // The review's own keys, only while it has the keyboard (a message field keeps its
                    // letters): `m` moves the selected file, the arrows pick one.
                    if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                        return;
                    }
                    if this.focus.is_focused(window) {
                        match ks.key.as_str() {
                            "m" => this.start_move(window, cx),
                            "up" => this.step_selection(-1, cx),
                            "down" => this.step_selection(1, cx),
                            // The terminal UI's keys: Right opens the selected file's proposal (the
                            // first one without a selection), Left folds it, `*` opens or folds them all.
                            "right" | "left" => {
                                let i = this.selected.map_or(0, |(i, _)| i);
                                this.toggle_expanded(i, Some(ks.key == "right"), cx);
                            }
                            "*" => {
                                this.plan.toggle_all();
                                this.selected = None;
                                cx.notify();
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }
                }),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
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
                    .max_h(zpx(420.0))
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
    // `ui.composer_files`: the proposals open listing their files, or folded to their commit rows.
    let expanded = crate::prefs::PrefsStore::get(cx).ui().composer_files
        == gitpoulpi_config::ComposerFiles::Expanded;
    let plan = Plan::with_expanded(plan, expanded);
    let view = cx.new(|cx| ComposeView::new(plan, Box::new(on_create), window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(640.0))
            .p_0()
            .movable("ai_popup", view.clone(), window, cx)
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
    fn a_file_moves_to_any_other_commit_and_an_emptied_commit_goes() {
        let mut p = Plan::new(vec![
            ("one".into(), vec!["a".into()]),
            ("two".into(), vec!["b".into()]),
            ("three".into(), vec!["c".into()]),
        ]);
        assert_eq!(p.move_file_to(0, 0, 2), Some((1, true)));
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.items[1].files, vec!["c", "a"]);
        assert_eq!(p.move_file_to(1, 0, 1), None, "not to the same commit");
        assert_eq!(p.move_file_to(1, 0, 5), None);
    }

    #[test]
    fn commits_reorder() {
        let mut p = plan();
        assert_eq!(p.move_commit(0, 1), Some(1));
        assert_eq!(p.items[0].message, "two");
        assert_eq!(p.move_commit(0, -1), None);
    }
}
