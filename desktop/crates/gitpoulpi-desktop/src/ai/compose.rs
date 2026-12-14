//! "Compose commits with AI": the review of a plan that splits the working changes into logical commits,
//! and the one action that creates them.
//!
//! As the terminal UI's review (`compose_ui`), it takes over the Log's column (the window puts it in the
//! centre, `Workspace::show_compose`) and the right pane lists the files of the selected proposal. The plan,
//! the selection and every move are `gitpoulpi_app::compose_plan::ComposePlan`'s, shared with the terminal UI:
//! reorder the commits, edit a message (the Reword popup, embedded), move a file to the previous/next
//! commit, to any commit ("move...", the key `m`, or a drag onto another proposal) or into a commit of its
//! own, drop a commit (its files then stay uncommitted). Creating runs `Action::ComposeCommits`: unstage
//! everything, then per commit stage its files and commit. That is ONE undo entry, the working tree is never
//! touched, and nothing here can lose work.
//!
//! Keys (the terminal UI's): Up/Down (or k/j) select, Alt+Up/Down (or K/J) move, Right/Left (or l/h) expand
//! or collapse, `*` all, Enter/e edit, d/Delete drop, n split a file out, m move, r reset, a or
//! `compose.apply` (Ctrl+S, Ctrl+Enter, Alt+Enter) create, Esc cancel. Every button has a key.

use std::cell::Cell;
use std::rc::Rc;

use crate::util::drag_copy::{self, CopyDrag as _, Hand, LiveSelector as _};
use crate::zoom::zpx;
use gitpoulpi_app::compose_plan::{ComposePlan, ComposeRow, MoveTarget};
use gitpoulpi_app::keymap::chord::{Key, KeyChord};
use gitpoulpi_app::keymap::{self, Action as Bind, Ctx};
use gitpoulpi_i18n::msg::compose_ui as msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Global, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use crate::commands::status;
use crate::daemon::Shared;
use crate::theme::Skin;

/// The key context of the review.
pub const CONTEXT: &str = "GpCompose";

type Created = Box<dyn FnOnce(Vec<(String, Vec<String>)>, &mut Window, &mut App)>;

struct Open(WeakEntity<ComposeView>);
impl Global for Open {}

/// The open review, if any.
pub fn current(cx: &App) -> Option<Entity<ComposeView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// What the review asks of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeEvent {
    /// Leave the review (created or cancelled).
    Close,
}

/// A file being dragged to another proposal: `(commit, file)`.
#[derive(Clone)]
struct DragFile {
    from: (usize, usize),
}

pub struct ComposeView {
    plan: ComposePlan,
    on_create: Option<Created>,
    /// The Reword popup open on a proposal's message; the flag says whether it is still open.
    editing: Option<Rc<Cell<bool>>>,
    /// The file being dragged (the footer names it, as the terminal UI's).
    dragging: Option<(usize, usize)>,
    scroll: ScrollHandle,
    /// The row the list last scrolled to (the selection moving, not the wheel).
    followed: Cell<Option<ComposeRow>>,
    backend: Shared,
    focus: FocusHandle,
}

impl ComposeView {
    fn new(plan: ComposePlan, backend: Shared, on_create: Created, cx: &mut Context<Self>) -> Self {
        Self {
            plan,
            on_create: Some(on_create),
            editing: None,
            dragging: None,
            scroll: ScrollHandle::new(),
            followed: Cell::new(None),
            backend,
            focus: cx.focus_handle(),
        }
    }

    // ---- reading (render, tests, the palette) --------------------------------------------------------

    /// The plan as it stands.
    pub fn plan(&self) -> &ComposePlan {
        &self.plan
    }

    pub fn error(&self) -> Option<&str> {
        self.plan.error.as_deref()
    }

    /// The selected file, as `(commit, file)`.
    pub fn selected(&self) -> Option<(usize, usize)> {
        match self.plan.selected {
            ComposeRow::File(i, j) => Some((i, j)),
            ComposeRow::Commit(_) => None,
        }
    }

    /// The selected row.
    pub fn selected_row(&self) -> ComposeRow {
        self.plan.selected
    }

    /// A file is selected (what `Composer: Move File to Commit...` needs).
    pub fn file_selected(&self) -> bool {
        self.plan.file_selected()
    }

    /// Whether proposal `i` lists its files.
    pub fn expanded(&self, i: usize) -> bool {
        self.plan.commits.get(i).is_some_and(|c| c.expanded)
    }

    /// Whether the Reword popup is open on a message.
    pub fn is_editing(&self) -> bool {
        self.editing.as_ref().is_some_and(|open| open.get())
    }

    // ---- changing the plan ---------------------------------------------------------------------------

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    pub fn select(&mut self, row: ComposeRow, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.selected = row;
        self.changed(cx);
    }

    /// Selects file `f` of commit `i` (expanding it) and takes the keyboard to the review.
    pub fn select_file(&mut self, i: usize, f: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan.commits.get(i).is_some_and(|c| f < c.files.len()) {
            self.plan.toggle_expanded(i, Some(true));
            self.select(ComposeRow::File(i, f), cx);
            self.focus.focus(window, cx);
        }
    }

    pub fn move_commit(&mut self, i: usize, delta: isize, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.move_commit(i, delta);
        self.changed(cx);
    }

    pub fn toggle_drop(&mut self, i: usize, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.toggle_drop(i);
        self.changed(cx);
    }

    /// Expands or collapses proposal `i` (`None` flips it).
    pub fn toggle_expanded(&mut self, i: usize, on: Option<bool>, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.toggle_expanded(i, on);
        self.changed(cx);
    }

    pub fn move_file(&mut self, i: usize, f: usize, delta: isize, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.move_file(i, f, delta);
        self.changed(cx);
    }

    pub fn move_file_to(&mut self, i: usize, f: usize, to: usize, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.move_file_to(i, f, to);
        self.changed(cx);
    }

    pub fn split_out(&mut self, i: usize, f: usize, cx: &mut Context<Self>) {
        self.plan.error = None;
        self.plan.file_to_new_commit(i, f);
        self.changed(cx);
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.plan.reset();
        self.dragging = None;
        self.changed(cx);
    }

    /// `m`: lists the other commits (and a new one) the file can go to: the selected file, or the
    /// selected proposal's first file.
    pub fn start_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dialogs::{self, Choice, Spec};
        self.plan.error = None;
        let Some(from) = self.plan.move_source() else {
            return;
        };
        let Some(options) = self.plan.move_options(from) else {
            return self.changed(cx);
        };
        let file = self.plan.commits[from.0].files[from.1].clone();
        let targets: Vec<MoveTarget> = options.iter().map(|(_, t)| *t).collect();
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::MOVE_TITLE.get().to_string(),
                lines: vec![file],
                choices: options.into_iter().map(|(l, _)| Choice::new(l)).collect(),
                hint: msg::MOVE_KEYS.get().to_string(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                let Some(target) = targets.get(ix).copied() else {
                    return;
                };
                let _ = me.update(cx, |v, cx| {
                    v.plan.finish_move(from, target);
                    v.changed(cx);
                });
            },
            || {},
        );
    }

    /// Enter / e / a double-click: the Reword popup on proposal `i`'s message and description.
    pub fn start_edit(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.plan.commits.get(i) else {
            return;
        };
        let message = c.message.clone();
        let me = cx.entity().downgrade();
        self.editing = Some(crate::history::reword::open_embedded(
            window,
            cx,
            self.backend.clone(),
            gitpoulpi_core::domain::Oid([0; 20]),
            &message,
            move |text, window, cx| {
                let _ = me.update(cx, |v, cx| {
                    v.editing = None;
                    if let Some(c) = v.plan.commits.get_mut(i) {
                        c.message = text;
                    }
                    v.focus.focus(window, cx);
                    cx.notify();
                });
            },
        ));
        cx.notify();
    }

    /// `a`, `compose.apply` or the button: validates, then hands the plan over and leaves.
    pub fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kept) = self.plan.ready() else {
            return cx.notify();
        };
        let Some(done) = self.on_create.take() else {
            return;
        };
        status::set(cx, gitpoulpi_i18n::msg::input::CREATING_COMMITS.get());
        cx.emit(ComposeEvent::Close);
        window.defer(cx, move |window, cx| done(kept, window, cx));
    }

    pub fn cancel(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.on_create = None;
        status::set(cx, gitpoulpi_i18n::msg::input::COMPOSER_CANCELED.get());
        cx.emit(ComposeEvent::Close);
    }

    // ---- keys ----------------------------------------------------------------------------------------

    /// The review's keys (the terminal UI's `ComposeForm::on_key`). `true` when the key was used; a key the
    /// review does not know is still swallowed unless it is a command chord, as the terminal UI's review
    /// owns every key.
    pub fn on_key(&mut self, chord: KeyChord, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_editing() {
            return false;
        }
        self.plan.error = None;
        let plain = !chord.mods.ctrl && !chord.mods.alt;
        let alt = chord.mods.alt && !chord.mods.ctrl;
        let shift = chord.mods.shift;
        let i = self.plan.selected.commit();
        if keymap::current().action_exact(Ctx::Compose, chord) == Some(Bind::ComposeApply) {
            self.create(window, cx);
            return true;
        }
        match chord.key {
            Key::Esc if plain => self.cancel(window, cx),
            Key::Up if alt => self.plan.shift(-1),
            Key::Down if alt => self.plan.shift(1),
            Key::Char('k') if plain && shift => self.plan.shift(-1),
            Key::Char('j') if plain && shift => self.plan.shift(1),
            Key::Up if plain => self.plan.move_selection(-1),
            Key::Down if plain => self.plan.move_selection(1),
            Key::Char('k') if plain => self.plan.move_selection(-1),
            Key::Char('j') if plain => self.plan.move_selection(1),
            Key::Char('e') | Key::Enter if plain && !shift => self.start_edit(i, window, cx),
            Key::Char('d') | Key::Delete if plain && !shift => self.plan.toggle_drop(i),
            Key::Char('n') if plain && !shift => {
                if let ComposeRow::File(i, j) = self.plan.selected {
                    self.plan.file_to_new_commit(i, j);
                }
            }
            Key::Char('m') if plain && !shift => self.start_move(window, cx),
            Key::Right | Key::Char('l') if plain && !shift => {
                self.plan.toggle_expanded(i, Some(true))
            }
            Key::Left | Key::Char('h') if plain && !shift => {
                self.plan.toggle_expanded(i, Some(false))
            }
            Key::Char('*') if plain => self.plan.toggle_all(),
            Key::Char('r') if plain && !shift => self.plan.reset(),
            Key::Char('a') if plain && !shift => self.create(window, cx),
            _ => {
                cx.notify();
                return plain;
            }
        }
        cx.notify();
        true
    }

    // ---- painting --------------------------------------------------------------------------------------

    fn tinted(
        id: &'static str,
        label: String,
        fg: gpui_kit::Hsla,
        bg: gpui_kit::Hsla,
        skin: &Skin,
        cx: &mut Context<Self>,
        run: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let (hover, on_button) = (skin.button_hover, skin.on_button);
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .flex_none()
            .px(zpx(10.0))
            .h(zpx(22.0))
            .flex()
            .items_center()
            .rounded(zpx(3.0))
            .cursor_pointer()
            .bg(bg)
            .text_color(fg)
            .text_xs()
            .hover(move |d| d.bg(hover).text_color(on_button))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| run(this, window, cx)))
    }

    /// A small control of the selected row (`▲`, `move...`, ...); a disabled one is grey and does nothing.
    fn control(
        id: String,
        label: String,
        enabled: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let (hover, on_button) = (skin.button_hover, skin.on_button);
        let selector = id.clone();
        Self::control_look(label, enabled, skin)
            .id(SharedString::from(id))
            .debug_selector(move || selector.clone())
            // The terminal UI's plain buttons: text only, lit under the pointer.
            .when(enabled, move |d| {
                d.cursor_pointer()
                    .hover(move |d| d.bg(hover).text_color(on_button))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        run(this, window, cx)
                    }))
            })
            .into_any_element()
    }

    /// A control as it looks, with nothing it answers (the copy of a carried row draws it so).
    fn control_look(label: String, enabled: bool, skin: &Skin) -> gpui_kit::Div {
        div()
            .flex_none()
            .px(zpx(6.0))
            .h(zpx(18.0))
            .flex()
            .items_center()
            .text_xs()
            .whitespace_nowrap()
            .text_color(if enabled { skin.text } else { skin.muted })
            .child(label)
    }

    fn commit_row(&self, i: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.plan.commits[i];
        let selected = self.plan.selected == ComposeRow::Commit(i);
        let (summary, body) = gitpoulpi_app::reword::split_message(&c.message);
        let color = if c.dropped { skin.muted } else { skin.text };
        let (sel, hover, accent, on_bright) =
            (skin.selection, skin.hover, skin.accent, skin.on_bright);
        let files = c.files.len() as u64;
        let mut row = h_flex()
            .id(("compose-commit", i))
            .debug_selector(move || format!("compose-commit-{i}"))
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(4.0))
            .gap(zpx(6.0))
            .items_center()
            .text_sm()
            .when(selected, move |d| d.bg(sel))
            .when(!selected, move |d| d.hover(move |d| d.bg(hover)))
            .drag_over::<DragFile>(move |s, d, _, _| {
                if d.from.0 == i {
                    s
                } else {
                    s.bg(accent).text_color(on_bright)
                }
            })
            .on_drop(cx.listener(move |this, d: &DragFile, _, cx| {
                this.dragging = None;
                this.move_file_to(d.from.0, d.from.1, i, cx);
            }))
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.select(ComposeRow::Commit(i), cx);
                    this.focus.focus(window, cx);
                    if ev.click_count() >= 2 {
                        this.start_edit(i, window, cx);
                    }
                }),
            )
            .child(
                div()
                    .id(("compose-fold", i))
                    .debug_selector(move || format!("compose-fold-{i}"))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .text_color(skin.accent)
                    .child(if c.expanded { "\u{25BE}" } else { "\u{25B8}" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_expanded(i, None, cx);
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(skin.accent)
                    .child(format!("{:>2}", i + 1)),
            )
            .child(
                div()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(color)
                    .when(c.dropped, |d| d.line_through())
                    .child(summary),
            )
            .when(!body.trim().is_empty(), |d| {
                d.child(div().flex_none().text_color(skin.muted).child("\u{2261}"))
            })
            .child(
                div()
                    .flex_none()
                    .text_color(skin.muted)
                    .child(if c.dropped {
                        msg::row_files_dropped(files)
                    } else {
                        msg::row_files(files)
                    }),
            )
            .child(div().flex_1());
        if selected {
            let drop_label = if c.dropped {
                msg::CTL_RESTORE.get().to_string()
            } else {
                format!("\u{2715} {}", msg::CTL_DROP.get())
            };
            let n = self.plan.commits.len();
            row = row
                .child(Self::control(
                    format!("compose-up-{i}"),
                    "\u{25B2}".into(),
                    i > 0,
                    skin,
                    cx,
                    move |this, _, cx| this.move_commit(i, -1, cx),
                ))
                .child(Self::control(
                    format!("compose-down-{i}"),
                    "\u{25BC}".into(),
                    i + 1 < n,
                    skin,
                    cx,
                    move |this, _, cx| this.move_commit(i, 1, cx),
                ))
                .child(Self::control(
                    format!("compose-edit-{i}"),
                    "\u{270E}".into(),
                    true,
                    skin,
                    cx,
                    move |this, window, cx| this.start_edit(i, window, cx),
                ))
                .child(Self::control(
                    format!("compose-drop-{i}"),
                    drop_label,
                    true,
                    skin,
                    cx,
                    move |this, _, cx| this.toggle_drop(i, cx),
                ));
        }
        row.into_any_element()
    }

    /// A file row of a proposal. `live` off: the row as it looks, with nothing it answers (the copy that
    /// follows the pointer while the row is carried).
    fn file_row(
        &self,
        i: usize,
        j: usize,
        live: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = &self.plan.commits[i];
        let selected = self.plan.selected == ComposeRow::File(i, j);
        let file = c.files[j].clone();
        let grabbed = self.dragging == Some((i, j));
        let branch = if j + 1 == c.files.len() {
            "\u{2514}\u{2500}"
        } else {
            "\u{251C}\u{2500}"
        };
        let color = if c.dropped { skin.muted } else { skin.text };
        let (sel, hover, accent, on_bright) =
            (skin.selection, skin.hover, skin.accent, skin.on_bright);
        let mut row = h_flex()
            .id(SharedString::from(format!("compose-file-{i}-{j}")))
            .live_selector(live, move || format!("compose-file-{i}-{j}"))
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(4.0))
            .gap(zpx(6.0))
            .items_center()
            .text_sm()
            .when(selected, move |d| d.bg(sel))
            .when(live, |row| {
                row.when(!selected, move |d| d.hover(move |d| d.bg(hover)))
                    .drag_over::<DragFile>(move |s, d, _, _| {
                        if d.from.0 == i {
                            s
                        } else {
                            s.bg(accent).text_color(on_bright)
                        }
                    })
                    .on_drop(cx.listener(move |this, d: &DragFile, _, cx| {
                        this.dragging = None;
                        this.move_file_to(d.from.0, d.from.1, i, cx);
                    }))
                    .on_click(
                        cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                            this.select(ComposeRow::File(i, j), cx);
                            this.focus.focus(window, cx);
                            if ev.click_count() >= 2 {
                                this.start_edit(i, window, cx);
                            }
                        }),
                    )
                    .copy_drag(
                        Hand::Row,
                        DragFile { from: (i, j) },
                        {
                            let me = cx.entity().downgrade();
                            drag_copy::look(move |_, cx| {
                                let skin = cx.global::<Skin>().clone();
                                me.upgrade()
                                    .and_then(|v| {
                                        v.update(cx, |v, cx| {
                                            let fits = v
                                                .plan
                                                .commits
                                                .get(i)
                                                .is_some_and(|c| j < c.files.len());
                                            fits.then(|| v.file_row(i, j, false, &skin, cx))
                                        })
                                    })
                                    .unwrap_or_else(|| div().into_any_element())
                            })
                        },
                        {
                            let me = cx.entity().downgrade();
                            move |d, _, cx| {
                                let _ = me.update(cx, |v, cx| {
                                    v.dragging = Some(d.from);
                                    cx.notify();
                                });
                            }
                        },
                    )
            })
            .child(
                div()
                    .flex_none()
                    .pl(zpx(26.0))
                    .text_color(skin.muted)
                    .child(branch),
            )
            .child(
                div()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .when(grabbed && live, |d| d.opacity(0.5))
                    .child(file),
            )
            .child(div().flex_1());
        if selected && !live {
            let n = self.plan.commits.len();
            let lone = c.files.len() <= 1;
            for (label, enabled) in [
                (format!("\u{2191} {}", msg::CTL_PREVIOUS.get()), i > 0),
                (msg::CTL_MOVE.get().to_string(), true),
                (format!("\u{2193} {}", msg::CTL_NEXT.get()), i + 1 < n),
                (msg::CTL_OWN.get().to_string(), !lone),
            ] {
                row = row.child(Self::control_look(label, enabled, skin));
            }
        } else if selected {
            let n = self.plan.commits.len();
            let lone = c.files.len() <= 1;
            row = row
                .child(Self::control(
                    format!("compose-prev-{i}-{j}"),
                    format!("\u{2191} {}", msg::CTL_PREVIOUS.get()),
                    i > 0,
                    skin,
                    cx,
                    move |this, _, cx| this.move_file(i, j, -1, cx),
                ))
                .child(Self::control(
                    format!("compose-move-{i}-{j}"),
                    msg::CTL_MOVE.get().to_string(),
                    true,
                    skin,
                    cx,
                    move |this, window, cx| {
                        this.plan.selected = ComposeRow::File(i, j);
                        this.start_move(window, cx);
                    },
                ))
                .child(Self::control(
                    format!("compose-next-{i}-{j}"),
                    format!("\u{2193} {}", msg::CTL_NEXT.get()),
                    i + 1 < n,
                    skin,
                    cx,
                    move |this, _, cx| this.move_file(i, j, 1, cx),
                ))
                .child(Self::control(
                    format!("compose-own-{i}-{j}"),
                    msg::CTL_OWN.get().to_string(),
                    !lone,
                    skin,
                    cx,
                    move |this, _, cx| this.split_out(i, j, cx),
                ));
        }
        row.into_any_element()
    }

    /// The right pane while the review is open: the files the selected proposal will commit (the terminal
    /// UI's `render_files_pane`).
    pub fn files_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let Some((i, c)) = self.plan.selected_commit() else {
            return div().into_any_element();
        };
        let title = msg::pane_title(c.files.len() as u64, i + 1);
        let (sel, hover) = (skin.selection, skin.hover);
        let mut list = v_flex().gap_0();
        for (j, file) in c.files.iter().enumerate() {
            let selected = self.plan.selected == ComposeRow::File(i, j);
            let label: SharedString = file.clone().into();
            let color = if c.dropped { skin.muted } else { skin.text };
            // The row as it looks, drawn again by the copy that follows the pointer while it is carried.
            let look = std::rc::Rc::new(move || {
                div()
                    .h(zpx(20.0))
                    .px(zpx(4.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .truncate()
                    .text_color(color)
                    .when(selected, move |d| d.bg(sel))
                    .child(label.clone())
            });
            let copy = look.clone();
            list = list.child(
                look()
                    .id(SharedString::from(format!("compose-pane-file-{j}")))
                    .debug_selector(move || format!("compose-pane-file-{j}"))
                    .when(!selected, move |d| d.hover(move |d| d.bg(hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_file(i, j, window, cx);
                    }))
                    .copy_drag(
                        Hand::Row,
                        DragFile { from: (i, j) },
                        drag_copy::look(move |_, _| copy().into_any_element()),
                        |_, _, _| {},
                    ),
            );
        }
        if c.dropped {
            list = list.child(div().h(zpx(20.0))).child(
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(msg::DROPPED_STAYS.get().to_string()),
            );
        }
        let frame = v_flex()
            .relative()
            .size_full()
            .px(zpx(10.0) + px(1.0))
            .py(zpx(10.0) + px(1.0))
            .child(crate::util::titled_frame::border(
                "compose-pane-frame",
                div()
                    .debug_selector(|| "compose-pane-title".to_string())
                    .h(zpx(18.0))
                    .px(zpx(6.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(title),
                zpx(18.0),
                zpx(16.0),
                skin.muted,
                zpx(6.0),
            ))
            .child(list);
        // Room above the frame for its title, and beside the pane's collapse button.
        div()
            .id("compose-pane")
            .debug_selector(|| "compose-pane".to_string())
            .size_full()
            .pt(zpx(12.0))
            .pl(zpx(14.0))
            .pr(zpx(4.0))
            .pb(zpx(4.0))
            .bg(skin.bg)
            .child(frame)
            .into_any_element()
    }
}

impl Focusable for ComposeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<ComposeEvent> for ComposeView {}

impl Render for ComposeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let rows = self.plan.rows();
        // The list follows the selection (a move of the selection, not a wheel turn).
        if self.followed.get() != Some(self.plan.selected) {
            self.followed.set(Some(self.plan.selected));
            if let Some(at) = rows.iter().position(|r| *r == self.plan.selected) {
                self.scroll.scroll_to_item(at);
            }
        }
        let list = v_flex()
            .id("compose-rows")
            .debug_selector(|| "compose-rows".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(rows.iter().map(|r| match *r {
                ComposeRow::Commit(i) => self.commit_row(i, &skin, cx),
                ComposeRow::File(i, j) => self.file_row(i, j, true, &skin, cx),
            }));
        let n_files = self.plan.file_count();
        let kept = self.plan.plan().len() as u64;
        let proposes = if n_files == 1 {
            msg::proposes_one_file(self.plan.commits.len() as u64)
        } else {
            msg::proposes(self.plan.commits.len() as u64, n_files)
        };
        let (footer, footer_color, footer_id) = match (&self.plan.error, self.dragging) {
            (Some(why), _) => (why.clone(), skin.danger, "compose-error"),
            (None, Some((i, j))) => (
                msg::moving(
                    self.plan
                        .commits
                        .get(i)
                        .and_then(|c| c.files.get(j))
                        .cloned()
                        .unwrap_or_default(),
                ),
                skin.muted,
                "compose-keys",
            ),
            (None, None) => (
                msg::footer_keys(keymap::current().shown(Bind::ComposeApply)),
                skin.muted,
                "compose-keys",
            ),
        };
        div()
            .id("compose-view")
            .debug_selector(|| "compose-view".to_string())
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            // Room above the frame for the upper half of its title.
            .pt(zpx(6.0))
            // A drag let go anywhere but on a proposal ends without a move.
            .on_mouse_up(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(
                v_flex()
                    .relative()
                    .size_full()
                    .px(zpx(12.0) + px(1.0))
                    .py(zpx(10.0) + px(1.0))
                    .gap(zpx(4.0))
                    .rounded(zpx(6.0))
                    .bg(skin.bg)
                    .child(crate::util::titled_frame::border(
                        "compose-frame",
                        div()
                            .debug_selector(|| "compose-title".to_string())
                            .h(zpx(18.0))
                            .px(zpx(6.0))
                            .text_xs()
                            .text_color(skin.accent)
                            .child(format!("\u{2726} {}", msg::TITLE.get())),
                        zpx(18.0),
                        zpx(16.0),
                        skin.accent,
                        zpx(6.0),
                    ))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(zpx(8.0))
                            .text_sm()
                            .child(
                                div()
                                    .debug_selector(|| "compose-header".to_string())
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .text_color(skin.text)
                                    .child(proposes),
                            )
                            .child(
                                div()
                                    .text_color(skin.muted)
                                    .child(format!("\u{b7}  {}", msg::will_be_made(kept))),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(skin.muted)
                            .truncate()
                            .child(msg::REVIEW_HINT.get().to_string()),
                    )
                    .child(div().flex_none().h(zpx(6.0)))
                    .child(list)
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(zpx(8.0))
                            .justify_end()
                            .child(Self::tinted(
                                "compose-reset",
                                msg::RESET.get().to_string(),
                                skin.action_reset,
                                skin.tint_reset,
                                &skin,
                                cx,
                                |this, _, cx| this.reset(cx),
                            ))
                            .child(Self::tinted(
                                "compose-cancel",
                                gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
                                skin.danger,
                                skin.tint_danger,
                                &skin,
                                cx,
                                |this, window, cx| this.cancel(window, cx),
                            ))
                            .child(Self::tinted(
                                "compose-create",
                                msg::create(kept),
                                skin.local,
                                skin.tint_success,
                                &skin,
                                cx,
                                |this, window, cx| this.create(window, cx),
                            )),
                    )
                    .child(
                        div()
                            .id(footer_id)
                            .debug_selector(move || footer_id.to_string())
                            .flex_none()
                            .text_xs()
                            .truncate()
                            .text_color(footer_color)
                            .child(footer),
                    ),
            )
    }
}

/// Builds the review of `plan` (the window puts it in its centre, `Workspace::show_compose`). `on_create` runs
/// with the commits to make once the review has left.
pub fn build(
    plan: Vec<(String, Vec<String>)>,
    backend: Shared,
    cx: &mut App,
    on_create: impl FnOnce(Vec<(String, Vec<String>)>, &mut Window, &mut App) + 'static,
) -> Entity<ComposeView> {
    // `ui.composer_files`: the proposals open listing their files, or folded to their commit rows.
    let expanded = crate::prefs::PrefsStore::get(cx).ui().composer_files
        == gitpoulpi_config::ComposerFiles::Expanded;
    let plan = ComposePlan::with_expanded(plan, expanded);
    let view = cx.new(|cx| ComposeView::new(plan, backend, Box::new(on_create), cx));
    cx.set_global(Open(view.downgrade()));
    view
}

/// Opens the review of `plan` in the main window's centre, in place of the Log (from outside the window's
/// own update).
pub fn open(
    plan: Vec<(String, Vec<String>)>,
    window: &mut Window,
    cx: &mut App,
    on_create: impl FnOnce(Vec<(String, Vec<String>)>, &mut Window, &mut App) + 'static,
) -> Option<Entity<ComposeView>> {
    let ws = crate::app::workspace_of(cx)?;
    let backend = ws.read(cx).backend().clone();
    let view = build(plan, backend, cx, on_create);
    ws.update(cx, |ws, cx| ws.show_compose(view.clone(), window, cx));
    Some(view)
}

/// A keystroke inside the review (from the keystroke interceptor). `true` when it was used.
pub fn on_keystroke(chord: KeyChord, window: &mut Window, cx: &mut App) -> bool {
    match current(cx) {
        Some(view) => view.update(cx, |v, cx| v.on_key(chord, window, cx)),
        None => false,
    }
}
