//! Tags a remote deleted that are still here (`TagSync::deleted_on`, recorded by a fetch), as the terminal
//! UI's `gone_tags`: the notice over the Log and the dialog that decides.
//!
//! **The notice** is a strip like the others (`app::workspace::banner_strips`): "2 tags were deleted on
//! origin and are still here" with `Review...` and `Later`. It shows when a refresh brings a tag the window
//! had not seen in that list (so after the fetch that found it, never for the list as the tab first loaded
//! it), and `Later` hides it until another one comes. Each button is its palette twin (`Git: Review Tags
//! Deleted on the Remote...`, `Git: Hide the Deleted Tags Notice`).
//!
//! **The dialog** lists them, every one ticked. `Delete locally` deletes the ticked ones (one request, one
//! undo entry) and keeps the others; `Keep all` keeps every one (the daemon forgets them, so no later fetch
//! asks again). `Esc`, the cross or a click outside decide nothing. Keys as the terminal UI's: Up/Down,
//! Space ticks the selected row, `a` all or none, `d` Delete locally, `k` Keep all.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;

use gitpoulpi_core::domain::Ref;
use gitpoulpi_i18n::msg::tag_where as msg;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use crate::check::Checkbox;
use crate::movable::Movable as _;
use crate::theme::Skin;
use crate::zoom::zpx;

/// One tag a remote deleted: its name and the remotes that deleted it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub name: String,
    pub remotes: Vec<String>,
}

/// The tags a remote deleted, from a refresh's refs, by name.
pub fn of_refs(refs: &[Ref]) -> Vec<Gone> {
    let mut list: Vec<Gone> = refs
        .iter()
        .filter(|r| r.is_deleted_on_remote_tag())
        .filter_map(|r| {
            Some(Gone {
                name: r.tag_name()?.to_string(),
                remotes: r.tag_sync.as_ref()?.deleted_on.to_vec(),
            })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

#[derive(Default)]
struct Watch {
    /// The names the last refresh listed; `None` until refs arrived.
    seen: Option<BTreeSet<String>>,
    pending: Vec<Gone>,
    /// The notice is up (a new one came, and no Review or Later since).
    notice: bool,
}

/// Per repository: every tab of the window shares the process.
static STATE: Mutex<Option<HashMap<PathBuf, Watch>>> = Mutex::new(None);

fn with<R>(root: &Path, f: impl FnOnce(&mut Watch) -> R) -> R {
    let mut slot = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(slot
        .get_or_insert_with(HashMap::new)
        .entry(root.to_path_buf())
        .or_default())
}

/// The refs of `root` were (re)loaded. A repository with no ref at all has no tag to ask about, so an empty
/// list never counts as the first load.
pub fn sync(root: &Path, refs: &[Ref]) {
    if refs.is_empty() {
        return;
    }
    let list = of_refs(refs);
    with(root, |w| {
        let names: BTreeSet<String> = list.iter().map(|g| g.name.clone()).collect();
        if let Some(seen) = &w.seen {
            if names.iter().any(|n| !seen.contains(n)) {
                w.notice = true;
            }
        }
        if names.is_empty() {
            w.notice = false;
        }
        w.seen = Some(names);
        w.pending = list;
    });
}

/// The notice to show for `root`: how many, and on which remotes.
pub fn notice(root: &Path) -> Option<(usize, Vec<String>)> {
    with(root, |w| {
        (w.notice && !w.pending.is_empty()).then(|| {
            let mut remotes: Vec<String> =
                w.pending.iter().flat_map(|g| g.remotes.clone()).collect();
            remotes.sort();
            remotes.dedup();
            (w.pending.len(), remotes)
        })
    })
}

/// The tags of `root` waiting for an answer.
pub fn pending(root: &Path) -> Vec<Gone> {
    with(root, |w| w.pending.clone())
}

/// `Later`: hides the notice until another tag comes.
pub fn later(root: &Path) {
    with(root, |w| w.notice = false);
}

/// The notice's words.
pub fn notice_text(count: usize, remotes: &[String]) -> String {
    msg::gone_notice(count as u64, remotes.join(", "))
}

// -- the dialog --

/// What the dialog decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Delete these here (one undo entry) and keep the others.
    Delete {
        delete: Vec<String>,
        keep: Vec<String>,
    },
    /// Keep every one.
    KeepAll(Vec<String>),
    /// `Delete locally` with nothing ticked: says so, decides nothing (the dialog stays).
    NothingTicked,
}

/// What carries a decision out.
pub type OnDecision = Rc<dyn Fn(Decision, &mut App)>;

/// The dialog's list: a row per tag, ticked or not, and the selected row.
pub struct GoneTags {
    pub rows: Vec<(Gone, bool)>,
    pub selected: usize,
    focus: FocusHandle,
    on_decision: OnDecision,
}

struct Open(WeakEntity<GoneTags>);
impl Global for Open {}

/// The dialog on screen, if any.
pub fn current(cx: &App) -> Option<Entity<GoneTags>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens the dialog on `list`, every row ticked. An empty list opens nothing (`false`).
pub fn open(list: Vec<Gone>, on_decision: OnDecision, window: &mut Window, cx: &mut App) -> bool {
    if list.is_empty() {
        return false;
    }
    let view = cx.new(|cx| GoneTags {
        rows: list.into_iter().map(|g| (g, true)).collect(),
        selected: 0,
        focus: cx.focus_handle(),
        on_decision,
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        dialog
            .close_button(true)
            .overlay_closable(true)
            .centered()
            .w(zpx(600.0))
            .p_0()
            .framed(
                crate::movable::Frame::movable("gone_tags").centered(),
                held.clone(),
                window,
                cx,
            )
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
    true
}

/// The dialog's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Delete,
    Keep,
}

impl GoneTags {
    /// What a press of `button` decides with the rows as they are ticked now.
    pub fn decide(&self, button: Button) -> Decision {
        let names = |ticked: bool| -> Vec<String> {
            self.rows
                .iter()
                .filter(|(_, t)| *t == ticked)
                .map(|(g, _)| g.name.clone())
                .collect()
        };
        match button {
            Button::Keep => {
                Decision::KeepAll(self.rows.iter().map(|(g, _)| g.name.clone()).collect())
            }
            Button::Delete if !self.rows.iter().any(|(_, t)| *t) => Decision::NothingTicked,
            Button::Delete => Decision::Delete {
                delete: names(true),
                keep: names(false),
            },
        }
    }

    /// A press of `button` (also its key): the dialog closes unless nothing was ticked.
    pub fn press(&mut self, button: Button, window: &mut Window, cx: &mut Context<Self>) {
        let decision = self.decide(button);
        if decision != Decision::NothingTicked {
            window.close_dialog(cx);
        }
        (self.on_decision)(decision, cx);
    }

    /// Ticks or unticks row `ix`, which becomes the selected one.
    pub fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(ix) {
            row.1 = !row.1;
            self.selected = ix;
        }
        cx.notify();
    }

    /// `a`: every row ticked, or none when all were.
    pub fn toggle_all(&mut self, cx: &mut Context<Self>) {
        let all = self.rows.iter().all(|(_, t)| *t);
        for row in &mut self.rows {
            row.1 = !all;
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let last = self.rows.len().saturating_sub(1);
        match ks.key.as_str() {
            "escape" => window.close_dialog(cx),
            "up" => self.selected = self.selected.saturating_sub(1),
            "down" => self.selected = (self.selected + 1).min(last),
            "space" => {
                let at = self.selected;
                self.toggle(at, cx);
            }
            "a" => self.toggle_all(cx),
            "d" => self.press(Button::Delete, window, cx),
            "k" => self.press(Button::Keep, window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Focusable for GoneTags {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for GoneTags {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let mut list = v_flex()
            .id("gone-tags-list")
            .debug_selector(|| "gone-tags-list".into())
            .max_h(zpx(320.0))
            .overflow_y_scroll()
            .gap(zpx(2.0));
        for (ix, (gone, ticked)) in self.rows.iter().enumerate() {
            let selected = ix == self.selected;
            let (me_row, me_check) = (me.clone(), me.clone());
            list = list.child(
                h_flex()
                    .id(("gone-tags-row", ix))
                    .debug_selector(move || format!("gone-tags-row-{ix}"))
                    .h(zpx(24.0))
                    .px_1()
                    .gap_2()
                    .items_center()
                    .rounded(zpx(3.0))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(skin.hover))
                    // A checklist row toggles on click, as the terminal UI's.
                    .on_click(move |_, _, cx| {
                        let _ = me_row.update(cx, |this, cx| this.toggle(ix, cx));
                    })
                    .child(
                        div()
                            .flex_none()
                            .debug_selector(move || format!("gone-tags-check-{ix}"))
                            .child(
                                Checkbox::new(("gone-tags", ix))
                                    .label(gone.name.clone())
                                    .checked(*ticked)
                                    .on_click(move |_, _, cx| {
                                        let _ = me_check.update(cx, |this, cx| this.toggle(ix, cx));
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(skin.muted)
                            .child(msg::gone_row_on(gone.remotes.join(", "))),
                    ),
            );
        }
        let button = |id: &'static str, which: Button, label: &str, primary: bool| {
            let me = me.clone();
            crate::form_dialog::styled_button(id, label.to_string(), primary, false, false, &skin)
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.press(which, window, cx));
                })
        };
        v_flex()
            .id("gone-tags")
            .debug_selector(|| "gone-tags".into())
            .key_context("GpGoneTags")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .w_full()
            .p_3()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "gone-tags-title".into())
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(msg::GONE_TITLE.get()),
            )
            .child(
                div()
                    .debug_selector(|| "gone-tags-intro".into())
                    .text_sm()
                    .child(msg::GONE_INTRO.get()),
            )
            .child(list)
            .child(
                h_flex()
                    .gap_2()
                    .child(button(
                        "gone-tags-delete",
                        Button::Delete,
                        msg::GONE_DELETE.get(),
                        true,
                    ))
                    .child(button(
                        "gone-tags-keep",
                        Button::Keep,
                        msg::GONE_KEEP.get(),
                        false,
                    )),
            )
            .child(
                div()
                    .debug_selector(|| "gone-tags-hint".into())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::GONE_HINT.get()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, RefKind, TagSync};

    fn tag(name: &str, deleted_on: &[&str]) -> Ref {
        Ref {
            kind: RefKind::Tag {
                name: name.to_string(),
            },
            target: Oid::from_hex("1111111111111111111111111111111111111111").unwrap(),
            visibility: Default::default(),
            is_head: false,
            upstream: None,
            tag_sync: Some(TagSync {
                deleted_on: deleted_on.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            }),
            multi_remote: None,
        }
    }

    /// The first load raises nothing; a refresh bringing a new one does; `Later` hides it until another.
    #[test]
    fn the_notice_comes_only_for_a_tag_the_window_had_not_seen() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        sync(root, &[tag("old", &["origin"]), tag("kept", &[])]);
        assert_eq!(notice(root), None, "the list as the tab first loaded it");
        assert_eq!(pending(root).len(), 1);
        sync(root, &[tag("old", &["origin"]), tag("new", &["origin"])]);
        assert_eq!(notice(root), Some((2, vec!["origin".to_string()])));
        later(root);
        assert_eq!(notice(root), None);
        sync(root, &[tag("old", &["origin"]), tag("new", &["origin"])]);
        assert_eq!(notice(root), None, "nothing new");
        sync(root, &[tag("kept", &[])]);
        assert!(pending(root).is_empty());
    }
}
