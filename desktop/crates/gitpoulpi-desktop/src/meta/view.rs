//! The metadata picker dialog: one popup that chooses assignees, reviewers or labels (a checkbox list with a
//! filter) or the milestone (a radio list), then sends the edit. The terminal UI's `meta_picker` is the model.
//!
//! Keys (the terminal UI's focus model): the filter has the focus first and a space types in it; Down (or
//! Ctrl+J) enters the list, where Up / Down move and Space toggles, and Up from the first row returns to the
//! filter; Tab and Shift+Tab step filter, list and buttons; Enter applies (for the milestone: takes the row
//! under the cursor), Esc and the close control cancel. The milestone keeps Up / Down on its list from the
//! filter. Mouse: a click on a row toggles it, the Apply and Cancel buttons click. Everything loads on a worker thread; the dialog opens at
//! once and shows "Loading..." until the host answers.

use crate::movable::Movable as _;
use crate::zoom::zpx;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

use gitpoulpi_hosting::ItemMeta;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::ClientFactory;
use gpui_kit::component::{
    input::{InputEvent, InputState},
    WindowExt as _,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, Global, ScrollStrategy, Styled as _,
    Subscription, UniformListScrollHandle, WeakEntity, Window,
};

use super::{
    current_values, saved_text, start_edit, start_load, Applied, Item, Loaded, MetaField,
    MetaTarget, MilestoneRef,
};

/// Key context of the picker: the filter field would take Up and Down for itself, so the keystroke
/// interceptor ([`navigate`]) moves the cursor instead.
pub const CONTEXT: &str = "GpMeta";

struct Active(WeakEntity<MetaView>);
impl Global for Active {}

/// The picker that has the keyboard, if one is open (tests drive it).
pub fn current(cx: &App) -> Option<Entity<MetaView>> {
    cx.try_global::<Active>().and_then(|a| a.0.upgrade())
}

/// Moves the cursor or toggles for a key typed while a picker is open. `true` when the key was taken.
pub fn navigate(key: &str, ctrl: bool, shift: bool, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    view.update(cx, |v, cx| v.on_key(key, ctrl, shift, window, cx))
}

/// Where the keyboard is in the picker (the terminal UI's `Focus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The filter field: typing (a space included) filters, Down enters the list.
    Filter,
    /// The rows: arrows move, Space toggles, Up from the first row returns to the filter.
    List,
    Apply,
    Cancel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Loading,
    Ready,
    Failed(String),
}

pub struct MetaView {
    field: MetaField,
    target: MetaTarget,
    factory: Arc<dyn ClientFactory>,
    status: Status,
    items: Vec<Item>,
    /// The checked values, in the order they were checked.
    checked: Vec<String>,
    /// Something was toggled: the loaded current values no longer replace the choice.
    touched: bool,
    filter: Entity<InputState>,
    /// Indexes into `items` that match the filter, best first.
    shown: Vec<usize>,
    cursor: usize,
    /// Where the keyboard is.
    focus: Focus,
    /// Holds the keyboard while it is on the list or a button (the filter's own handle otherwise).
    keys: gpui_kit::FocusHandle,
    /// A local Markdown folder takes values nobody used yet: the typed text is offered as a row.
    free_entry: bool,
    free: Option<usize>,
    /// The picker of a create form: Apply hands the choice back instead of sending it to the host.
    collect: bool,
    load_rx: Option<mpsc::Receiver<Loaded>>,
    send_rx: Option<(mpsc::Receiver<Result<(), String>>, Applied)>,
    message: Option<String>,
    scroll: UniformListScrollHandle,
    _subs: Vec<Subscription>,
    _pump: Option<gpui_kit::Task<()>>,
}

impl MetaView {
    fn new(
        target: MetaTarget,
        field: MetaField,
        factory: Arc<dyn ClientFactory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx).placeholder(msg::meta_picker::FILTER_PLACEHOLDER.get())
        });
        crate::hints::follow(
            &filter,
            || msg::meta_picker::FILTER_PLACEHOLDER.get().to_string(),
            cx,
        );
        let subs = vec![cx.subscribe_in(
            &filter,
            window,
            |this: &mut MetaView, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => this.refilter(cx),
                InputEvent::Focus => this.focus = Focus::Filter,
                InputEvent::PressEnter { .. } => this.enter(window, cx),
                _ => {}
            },
        )];
        let free_entry = target.integration.kind.capabilities().local_folder && !field.is_single();
        let load_rx = Some(start_load(factory.clone(), &target, field));
        let mut this = Self {
            field,
            target,
            factory,
            status: Status::Loading,
            items: Vec::new(),
            checked: Vec::new(),
            touched: false,
            filter,
            shown: Vec::new(),
            cursor: 0,
            focus: Focus::Filter,
            keys: cx.focus_handle(),
            free_entry,
            free: None,
            collect: false,
            load_rx,
            send_rx: None,
            message: None,
            scroll: UniformListScrollHandle::new(),
            _subs: subs,
            _pump: None,
        };
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        this._pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this.update(cx, |this, cx| this.drain(cx)).is_err() {
                break;
            }
        }));
        this
    }

    // -- what is shown -------------------------------------------------------------------------------------

    pub fn field(&self) -> MetaField {
        self.field
    }

    /// What the picker says it edits (`!1 Add the topic`).
    pub fn caption(&self) -> &str {
        &self.target.caption
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn checked(&self) -> &[String] {
        &self.checked
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// What is typed in the filter.
    pub fn filter_text(&self, cx: &App) -> String {
        self.filter.read(cx).value().to_string()
    }

    /// Where the keyboard is.
    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// The labels of the rows shown, in order.
    pub fn labels(&self) -> Vec<String> {
        self.shown
            .iter()
            .map(|i| self.items[*i].label.clone())
            .collect()
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The line under the list: the problem, else how many are chosen (the terminal UI's note).
    pub fn note(&self) -> String {
        match &self.message {
            Some(m) => m.clone(),
            None if !self.field.is_single() && self.status == Status::Ready => {
                msg::meta_picker::selected(self.checked.len() as u64)
            }
            None => String::new(),
        }
    }

    pub fn is_sending(&self) -> bool {
        self.send_rx.is_some()
    }

    /// Types into the filter field (tests, and prefilling).
    pub fn set_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.filter
            .update(cx, |f, cx| f.set_value(text.to_string(), window, cx));
        self.refilter(cx);
    }

    // -- the host's answers ----------------------------------------------------------------------------------

    /// Takes what the workers answered.
    pub fn drain(&mut self, cx: &mut Context<Self>) {
        if let Some(loaded) = self.load_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.load_rx = None;
            match loaded.items {
                Ok(mut items) => {
                    if self.field.is_single() {
                        items.insert(
                            0,
                            Item {
                                value: String::new(),
                                label: msg::meta_picker::NO_MILESTONE.get().to_string(),
                                detail: String::new(),
                                color: None,
                                badge: None,
                            },
                        );
                    }
                    self.items = items;
                    self.free = None;
                    self.status = Status::Ready;
                    if !self.touched {
                        self.checked = loaded
                            .current
                            .as_ref()
                            .map(|m: &ItemMeta| current_values(self.field, m))
                            .unwrap_or_default();
                    }
                    self.refilter(cx);
                }
                Err(why) => {
                    self.message = Some(why.clone());
                    self.status = Status::Failed(why);
                }
            }
            cx.notify();
        }
        let done = self.send_rx.as_ref().and_then(|(rx, _)| rx.try_recv().ok());
        if let Some(result) = done {
            let applied = self.send_rx.take().map(|(_, a)| a);
            match (result, applied) {
                (Ok(()), Some(applied)) => {
                    let text = saved_text(&applied, &self.target.caption);
                    cx.emit(Closed(text));
                }
                (Err(why), _) => {
                    crate::problem::report(cx, crate::problem::Source::Hosting, &why, None);
                    self.message = Some(msg::meta_picker::failed(&self.target.caption, &why));
                }
                _ => {}
            }
            cx.notify();
        }
    }

    // -- the list ----------------------------------------------------------------------------------------------

    fn refilter(&mut self, cx: &mut Context<Self>) {
        // The previous offer of the typed text: dropped, unless it was ticked.
        if let Some(i) = self.free.take() {
            if let Some(item) = self.items.get_mut(i) {
                if self.checked.contains(&item.value) {
                    item.label = item.value.clone();
                    item.detail.clear();
                } else {
                    self.items.remove(i);
                }
            }
        }
        let query = self.filter.read(cx).value().to_string();
        let typed = query.trim().to_string();
        if self.free_entry
            && !typed.is_empty()
            && !self
                .items
                .iter()
                .any(|i| i.value.eq_ignore_ascii_case(&typed))
        {
            self.items.push(Item {
                value: typed.clone(),
                label: msg::local_issues::add_value(&typed),
                detail: String::new(),
                color: None,
                badge: None,
            });
            self.free = Some(self.items.len() - 1);
        }
        let q = typed.to_lowercase();
        let mut scored: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                if q.is_empty() {
                    return Some((0, i));
                }
                // A plain case-insensitive substring of the name or the detail (the login), like the app's
                // other pickers: a subsequence match listed unrelated people.
                let hay = format!("{} {}", item.label, item.detail).to_lowercase();
                hay.find(&q).map(|at| (-(at as i32), i))
            })
            .collect();
        if !q.is_empty() {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        }
        self.shown = scored.into_iter().map(|(_, i)| i).collect();
        if let Some(free) = self.free {
            self.shown.retain(|i| *i != free);
            self.shown.insert(0, free);
        }
        self.cursor = self.cursor.min(self.shown.len().saturating_sub(1));
        cx.notify();
    }

    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.shown.is_empty() {
            return;
        }
        let last = self.shown.len() - 1;
        self.cursor = self.cursor.saturating_add_signed(delta).min(last);
        self.scroll
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// The stops Tab walks: the milestone has no separate list stop (its arrows work from the filter).
    fn order(&self) -> Vec<Focus> {
        if self.field.is_single() {
            vec![Focus::Filter, Focus::Apply, Focus::Cancel]
        } else {
            vec![Focus::Filter, Focus::List, Focus::Apply, Focus::Cancel]
        }
    }

    /// Puts the keyboard on `to`: the filter has its own handle, everything else the picker's.
    fn go(&mut self, to: Focus, window: &mut Window, cx: &mut Context<Self>) {
        self.focus = to;
        let handle = match to {
            Focus::Filter => self.filter.read(cx).focus_handle(cx),
            _ => self.keys.clone(),
        };
        handle.focus(window, cx);
        cx.notify();
    }

    /// A key typed while the picker has the keyboard (the interceptor of `commands/keys.rs` asks first, as
    /// the filter field would take Up, Down and Tab for itself). `true` when it was taken.
    pub fn on_key(
        &mut self,
        key: &str,
        ctrl: bool,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let single = self.field.is_single();
        if key == "tab" {
            let order = self.order();
            let at = order.iter().position(|f| *f == self.focus).unwrap_or(0);
            let next = if shift {
                (at + order.len() - 1) % order.len()
            } else {
                (at + 1) % order.len()
            };
            self.go(order[next], window, cx);
            return true;
        }
        match (self.focus, key) {
            (Focus::Cancel, "enter" | "space") => {
                cx.emit(Closed(String::new()));
                window.close_dialog(cx);
            }
            (Focus::Cancel, "left" | "up") => self.go(Focus::Apply, window, cx),
            (Focus::Apply, "enter" | "space") => self.apply(window, cx),
            (Focus::Apply, "right" | "down") => self.go(Focus::Cancel, window, cx),
            (Focus::Apply, "up" | "left") => {
                self.go(if single { Focus::Filter } else { Focus::List }, window, cx)
            }
            (Focus::Cancel | Focus::Apply, _) => return true,
            // The milestone: the arrows move its list from the filter, and Space types.
            (Focus::Filter, "up") if single => self.step(-1, cx),
            (Focus::Filter, "down") if single => self.step(1, cx),
            (Focus::Filter, "pageup") if single => self.step(-8, cx),
            (Focus::Filter, "pagedown") if single => self.step(8, cx),
            (Focus::Filter, "down") => {
                if !self.shown.is_empty() {
                    self.go(Focus::List, window, cx);
                }
            }
            (Focus::Filter, "j") if ctrl => {
                if !self.shown.is_empty() {
                    self.go(Focus::List, window, cx);
                }
            }
            (Focus::Filter, _) => return false,
            (Focus::List, "up") if self.cursor == 0 => self.go(Focus::Filter, window, cx),
            (Focus::List, "up") => self.step(-1, cx),
            (Focus::List, "down") => self.step(1, cx),
            (Focus::List, "pageup") => self.step(-8, cx),
            (Focus::List, "pagedown") => self.step(8, cx),
            (Focus::List, "space") => self.toggle(self.cursor, cx),
            (Focus::List, "enter") => self.apply(window, cx),
            // Typing in the list does nothing: the filter is a stop of its own.
            (Focus::List, _) => return true,
        }
        true
    }

    /// Toggles (a radio row: chooses) the `at`th row shown.
    pub fn toggle(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(&i) = self.shown.get(at) else {
            return;
        };
        self.cursor = at;
        if !self.field.is_single() && self.focus == Focus::Filter {
            self.focus = Focus::List;
        }
        self.touched = true;
        self.message = None;
        let value = self.items[i].value.clone();
        if self.field.is_single() {
            self.checked = if self.checked == [value.clone()] || value.is_empty() {
                Vec::new()
            } else {
                vec![value]
            };
        } else if let Some(p) = self.checked.iter().position(|c| *c == value) {
            self.checked.remove(p);
        } else {
            self.checked.push(value);
        }
        cx.notify();
    }

    /// What Apply sends.
    pub fn applied(&self) -> Applied {
        if self.field.is_single() {
            let chosen = self.checked.first().and_then(|v| {
                let id = v.parse::<u64>().ok()?;
                let title = self.items.iter().find(|i| &i.value == v)?.label.clone();
                Some(MilestoneRef { id, title })
            });
            return Applied::Milestone(chosen);
        }
        // The host's own order for what was loaded, then anything checked that the list does not know.
        let mut out: Vec<String> = self
            .items
            .iter()
            .filter(|i| self.checked.contains(&i.value))
            .map(|i| i.value.clone())
            .collect();
        for c in &self.checked {
            if !out.contains(c) {
                out.push(c.clone());
            }
        }
        Applied::List(self.field, out)
    }

    /// Enter: a milestone takes the row under the cursor; the lists apply.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.field.is_single() && !self.shown.is_empty() {
            self.touched = true;
            let i = self.shown[self.cursor.min(self.shown.len() - 1)];
            let value = self.items[i].value.clone();
            self.checked = if value.is_empty() {
                Vec::new()
            } else {
                vec![value]
            };
        }
        self.apply(window, cx);
    }

    /// The Apply button: sends the choice.
    pub fn apply(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.send_rx.is_some() {
            return;
        }
        if self.status != Status::Ready {
            self.message = Some(match &self.status {
                Status::Failed(why) => why.clone(),
                _ => msg::meta_picker::STILL_LOADING.get().to_string(),
            });
            cx.notify();
            return;
        }
        let applied = self.applied();
        self.message = None;
        if self.collect {
            cx.emit(Collected(applied));
            return;
        }
        let rx = start_edit(self.factory.clone(), self.target.clone(), applied.clone());
        self.send_rx = Some((rx, applied));
        cx.notify();
    }
}

/// What runs once the host took the edit: the status line text, then the lists asked again.
type OnSaved = Box<dyn FnOnce(String, &mut Window, &mut App)>;

/// The picker of a create form was applied: what it chose (nothing has been sent to the host).
pub struct Collected(pub Applied);
impl gpui_kit::EventEmitter<Collected> for MetaView {}

/// The edit landed: the host's answer text; the dialog closes.
pub struct Closed(pub String);
impl gpui_kit::EventEmitter<Closed> for MetaView {}

mod render;

/// Opens the picker for `field` of `target`. `on_saved` runs with the status text once the host took the
/// edit (the dialog is gone by then).
pub fn open(
    window: &mut Window,
    cx: &mut App,
    factory: Arc<dyn ClientFactory>,
    target: MetaTarget,
    field: MetaField,
    on_saved: impl FnOnce(String, &mut Window, &mut App) + 'static,
) -> Entity<MetaView> {
    let on_saved: Rc<std::cell::RefCell<Option<OnSaved>>> =
        Rc::new(std::cell::RefCell::new(Some(Box::new(on_saved))));
    let view = cx.new(|cx| MetaView::new(target, field, factory, window, cx));
    cx.set_global(Active(view.downgrade()));
    window
        .subscribe(&view, cx, {
            let on_saved = on_saved.clone();
            move |_, ev: &Closed, window, cx| {
                window.close_dialog(cx);
                let text = ev.0.clone();
                if let Some(done) = on_saved.borrow_mut().take().filter(|_| !text.is_empty()) {
                    window.defer(cx, move |window, cx| done(text, window, cx));
                }
            }
        })
        .detach();
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(520.0))
            .p_0()
            .movable("meta_picker", view.clone(), window, cx)
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).filter.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// Opens the picker for `field` of a form that has no item yet (the New issue and Create pull request
/// forms): the rows ticked at first are `initial`, and Apply hands the choice to `on_picked` instead of
/// sending it. `target.number` is 0.
pub fn open_collect(
    window: &mut Window,
    cx: &mut App,
    factory: Arc<dyn ClientFactory>,
    target: MetaTarget,
    field: MetaField,
    initial: Vec<String>,
    on_picked: impl FnOnce(Applied, &mut Window, &mut App) + 'static,
) -> Entity<MetaView> {
    type Picked = Box<dyn FnOnce(Applied, &mut Window, &mut App)>;
    let on_picked: Rc<std::cell::RefCell<Option<Picked>>> =
        Rc::new(std::cell::RefCell::new(Some(Box::new(on_picked))));
    let view = open(window, cx, factory, target, field, |_, _, _| {});
    view.update(cx, |v, _| {
        v.collect = true;
        v.touched = !initial.is_empty();
        v.checked = initial;
    });
    window
        .subscribe(&view, cx, move |_, ev: &Collected, window, cx| {
            window.close_dialog(cx);
            let applied = ev.0.clone();
            if let Some(done) = on_picked.borrow_mut().take() {
                window.defer(cx, move |window, cx| done(applied, window, cx));
            }
        })
        .detach();
    view
}
