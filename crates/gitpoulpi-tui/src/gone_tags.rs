//! Tags a remote deleted that are still here (`TagSync::deleted_on`, recorded
//! by a fetch): the notice over the Log and the dialog that decides.
//!
//! **The notice** is a strip like the others (`operation_banner::paint_strip`):
//! "2 tags were deleted on origin and are still here" with `Review...` and
//! `Later`. It shows when a refresh brings a tag the window had not seen in
//! that list (so after the fetch that found it, never for the list as the
//! window first loaded it), and `Later` hides it until another one comes.
//! Each button is its palette twin (`Git: Review Tags Deleted on the
//! Remote...`, `Git: Hide the Deleted Tags Notice`).
//!
//! **The dialog** lists them, every one ticked by default: each passed the
//! same checks as Auto-prune tags (it was on the remote at this very commit,
//! no remote has it now, it was not moved here since), so it is the remote's
//! tag going away, not one made here; whether a lightweight tag was created
//! here first cannot be told from git, and the delete is one undo entry.
//! `Delete locally` deletes the ticked ones (one request, one undo entry) and
//! keeps the others; `Keep all` keeps every one. Kept tags are remembered by
//! the daemon (`tag_keep_deleted_on_remote`), so no later fetch asks again.
//! `Esc` (or the cross) decides nothing. Modal like `tag_delete_dialog`: it
//! owns the keyboard (Up/Down, Space, `a`, `d`, `k`, Esc) and the mouse (a
//! row toggles, the buttons act, a click away closes).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, MouseButton, MouseEvent, MouseEventKind};
use gitpoulpi_core::domain::Ref;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::Frame;

use crate::daemon_link::{Action, DaemonLink};
use crate::dialog_kit;
use crate::th;
use gitpoulpi_i18n::msg::tag_where as msg;

const WIN: dialog_kit::Win = dialog_kit::Win::movable("gone_tags");

/// One tag a remote deleted: its name and the remotes that deleted it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gone {
    pub(crate) name: String,
    pub(crate) remotes: Vec<String>,
}

/// The tags a remote deleted, from a refresh's refs, by name.
pub(crate) fn of_refs(refs: &[Ref]) -> Vec<Gone> {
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

/// Per repository: several tabs share the process.
#[derive(Default)]
struct State {
    by_root: HashMap<PathBuf, Watch>,
    active: Option<PathBuf>,
}

#[cfg(not(test))]
static STATE: Mutex<Option<State>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    static STATE: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    #[cfg(not(test))]
    {
        let mut slot = STATE.lock().unwrap_or_else(|e| e.into_inner());
        f(slot.get_or_insert_with(State::default))
    }
    #[cfg(test)]
    {
        STATE.with(|s| f(s.borrow_mut().get_or_insert_with(State::default)))
    }
}

/// Once a frame, with the window's repository and its refs (`None` while
/// they have not loaded). A repository with no ref at all has no tag to ask
/// about, so an empty list never counts as the first load.
pub(crate) fn sync(root: &Path, refs: Option<&[Ref]>) {
    with(|s| {
        s.active = Some(root.to_path_buf());
        let Some(refs) = refs.filter(|r| !r.is_empty()) else {
            return;
        };
        let list = of_refs(refs);
        let w = s.by_root.entry(root.to_path_buf()).or_default();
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

fn active<R>(f: impl FnOnce(&mut Watch) -> R) -> Option<R> {
    with(|s| {
        let root = s.active.clone()?;
        s.by_root.get_mut(&root).map(f)
    })
}

/// The notice to show for the active repository: how many, and on which
/// remotes.
pub(crate) fn notice() -> Option<(usize, Vec<String>)> {
    active(|w| {
        (w.notice && !w.pending.is_empty()).then(|| {
            let mut remotes: Vec<String> =
                w.pending.iter().flat_map(|g| g.remotes.clone()).collect();
            remotes.sort();
            remotes.dedup();
            (w.pending.len(), remotes)
        })
    })
    .flatten()
}

/// The tags waiting for an answer in the active repository.
pub(crate) fn pending() -> Vec<Gone> {
    active(|w| w.pending.clone()).unwrap_or_default()
}

/// `Later`: hides the notice until another tag comes.
pub(crate) fn later() {
    active(|w| w.notice = false);
}

/// The notice's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeButton {
    Review,
    Later,
}

/// The notice's words.
pub(crate) fn notice_text(count: usize, remotes: &[String]) -> String {
    msg::gone_notice(count as u64, remotes.join(", "))
}

/// Draws the notice on `area`'s row; returns each button's rect.
pub(crate) fn render_notice(
    frame: &mut Frame,
    area: Rect,
    count: usize,
    remotes: &[String],
    hovered: Option<NoticeButton>,
) -> Vec<(Rect, NoticeButton)> {
    let list = [
        (NoticeButton::Review, msg::GONE_REVIEW.get()),
        (NoticeButton::Later, msg::GONE_LATER.get()),
    ];
    let drawn: Vec<crate::operation_banner::StripButton<'_>> = list
        .iter()
        .map(|(b, label)| crate::operation_banner::StripButton {
            label,
            danger: false,
            hovered: hovered == Some(*b),
            disabled: false,
        })
        .collect();
    crate::operation_banner::paint_strip(frame, area, &[notice_text(count, remotes)], &drawn)
        .into_iter()
        .map(|(rect, i)| (rect, list[i].0))
        .collect()
}

// -- the dialog --

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Delete,
    Keep,
}

struct Open {
    rows: Vec<(Gone, bool)>,
    selected: usize,
    /// Each painted row's rect with its index, from the last paint.
    row_rects: Vec<(Rect, usize)>,
    buttons: Vec<(Rect, Button)>,
    /// The dialog's frame, from the last paint.
    outer: Rect,
    hovered: Option<Button>,
    close: dialog_kit::CloseHit,
}

static POPUP: Mutex<Option<Open>> = Mutex::new(None);

/// Opens the dialog on `list`, every row ticked. An empty list opens nothing.
pub(crate) fn open(list: Vec<Gone>) -> bool {
    if list.is_empty() {
        return false;
    }
    later();
    if let Ok(mut p) = POPUP.lock() {
        *p = Some(Open {
            rows: list.into_iter().map(|g| (g, true)).collect(),
            selected: 0,
            row_rects: Vec::new(),
            buttons: Vec::new(),
            outer: Rect::default(),
            hovered: None,
            close: Default::default(),
        });
    }
    true
}

pub(crate) fn is_open() -> bool {
    POPUP.lock().is_ok_and(|p| p.is_some())
}

#[cfg(test)]
fn close() {
    if let Ok(mut p) = POPUP.lock() {
        *p = None;
    }
}

/// What the dialog decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Delete these here (one undo entry) and keep the others.
    Delete {
        delete: Vec<String>,
        keep: Vec<String>,
    },
    /// Keep every one.
    KeepAll(Vec<String>),
    /// `Delete locally` with nothing ticked: says so, decides nothing.
    NothingTicked,
}

fn decide(open: &Open, button: Button) -> Decision {
    let (ticked, unticked): (Vec<_>, Vec<_>) = open.rows.iter().partition(|(_, t)| *t);
    let names = |rows: Vec<&(Gone, bool)>| -> Vec<String> {
        rows.into_iter().map(|(g, _)| g.name.clone()).collect()
    };
    match button {
        Button::Keep => KeepAll(open.rows.iter().map(|(g, _)| g.name.clone()).collect()),
        Button::Delete if ticked.is_empty() => Decision::NothingTicked,
        Button::Delete => Decision::Delete {
            delete: names(ticked),
            keep: names(unticked),
        },
    }
}
use Decision::KeepAll;

/// Runs a press of `button` (also the twin of its key): the dialog closes
/// unless nothing was ticked.
fn press(slot: &mut Option<Open>, button: Button) -> Option<Decision> {
    let decision = decide(slot.as_ref()?, button);
    if decision != Decision::NothingTicked {
        *slot = None;
    }
    Some(decision)
}

/// A key while the dialog is open (it swallows them all).
pub(crate) fn on_key(key: KeyEvent) -> Option<Decision> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    let mut slot = POPUP.lock().ok()?;
    let open = slot.as_mut()?;
    let last = open.rows.len().saturating_sub(1);
    match key.code {
        KeyCode::Esc => {
            *slot = None;
            None
        }
        KeyCode::Up => {
            open.selected = open.selected.saturating_sub(1);
            None
        }
        KeyCode::Down => {
            open.selected = (open.selected + 1).min(last);
            None
        }
        KeyCode::Char(' ') => {
            if let Some(row) = open.rows.get_mut(open.selected) {
                row.1 = !row.1;
            }
            None
        }
        KeyCode::Char('a') | KeyCode::Char('A') => {
            let all = open.rows.iter().all(|(_, t)| *t);
            for row in &mut open.rows {
                row.1 = !all;
            }
            None
        }
        KeyCode::Char('d') | KeyCode::Char('D') => press(&mut slot, Button::Delete),
        KeyCode::Char('k') | KeyCode::Char('K') => press(&mut slot, Button::Keep),
        _ => None,
    }
}

/// A mouse event while the dialog is open (it swallows them all).
pub(crate) fn on_mouse(mouse: MouseEvent) -> Option<Decision> {
    let mut slot = POPUP.lock().ok()?;
    let open = slot.as_mut()?;
    let at = (mouse.column, mouse.row);
    let row = dialog_kit::hit_at(&open.row_rects, at.0, at.1);
    let button = dialog_kit::hit_at(&open.buttons, at.0, at.1);
    match mouse.kind {
        MouseEventKind::Moved | MouseEventKind::Drag(_) => {
            open.close.set_hover(at.0, at.1);
            open.hovered = button;
            if let Some(i) = row {
                open.selected = i;
            }
            None
        }
        MouseEventKind::Down(MouseButton::Left) => {
            if open.close.hit(at.0, at.1) {
                *slot = None;
                return None;
            }
            if let Some(b) = button {
                return press(&mut slot, b);
            }
            if let Some(i) = row {
                open.selected = i;
                open.rows[i].1 = !open.rows[i].1;
                return None;
            }
            // A click away closes the dialog and is consumed.
            if !open.outer.contains(at.into()) {
                *slot = None;
            }
            None
        }
        // The wheel walks the list (the selected row stays in view).
        MouseEventKind::ScrollDown => {
            open.selected = (open.selected + 1).min(open.rows.len().saturating_sub(1));
            None
        }
        MouseEventKind::ScrollUp => {
            open.selected = open.selected.saturating_sub(1);
            None
        }
        _ => None,
    }
}

/// Carries a decision out.
pub(crate) fn apply(decision: Decision, link: &DaemonLink, last_message: &mut Option<String>) {
    match decision {
        Decision::Delete { delete, keep } => {
            if !keep.is_empty() {
                link.submit_action(Action::TagsDeletedOnRemote {
                    delete: false,
                    names: keep,
                });
            }
            link.submit_action(Action::TagsDeletedOnRemote {
                delete: true,
                names: delete,
            });
        }
        Decision::KeepAll(names) => {
            *last_message = Some(msg::msg_gone_kept(names.len() as u64));
            link.submit_action(Action::TagsDeletedOnRemote {
                delete: false,
                names,
            });
        }
        Decision::NothingTicked => {
            *last_message = Some(msg::MSG_GONE_NOTHING_TICKED.get().to_string());
        }
    }
}

/// Paints the dialog, last, over the panes.
pub(crate) fn render(frame: &mut Frame) {
    let Ok(mut slot) = POPUP.lock() else {
        return;
    };
    let Some(open) = slot.as_mut() else {
        return;
    };
    let area = frame.area();
    let width = 76u16.min(area.width.saturating_sub(4));
    if width < 34 || area.height < 12 {
        dialog_kit::too_small::paint_closable(
            frame.buffer_mut(),
            area,
            msg::GONE_TITLE.get(),
            &mut open.close,
        );
        return;
    }
    let inner = width.saturating_sub(4);
    let intro = crate::commit_detail::wrap_text(msg::GONE_INTRO.get(), inner as usize);
    // Title row, intro, a blank, the rows, a blank, the buttons, the hint.
    let chrome = intro.len() as u16 + 7;
    let room = area.height.saturating_sub(2).saturating_sub(chrome).max(1);
    let shown = (open.rows.len() as u16).min(room);
    let height = shown + chrome;
    let outer = WIN.place(area, dialog_kit::centered(area, width, height));
    open.outer = outer;
    let buf = frame.buffer_mut();
    open.close
        .framed(buf, outer, msg::GONE_TITLE.get(), &WIN, true);
    let text = Style::default().fg(th().ui.text).bg(th().ui.panel);
    let muted = Style::default().fg(th().ui.muted).bg(th().ui.panel);
    let mut y = outer.y + 1;
    for line in &intro {
        dialog_kit::put(buf, outer.x + 2, y, line, inner, text);
        y += 1;
    }
    y += 1;
    // The selected row stays in view.
    let first = open
        .selected
        .saturating_sub(shown.saturating_sub(1) as usize);
    open.row_rects.clear();
    let body = Rect::new(outer.x + 1, y, outer.width.saturating_sub(2), shown);
    for (i, (gone, ticked)) in open
        .rows
        .iter()
        .enumerate()
        .skip(first)
        .take(shown as usize)
    {
        let selected = i == open.selected;
        let style = if selected {
            Style::default()
                .fg(th().ui.text)
                .bg(th().ui.selection)
                .add_modifier(Modifier::BOLD)
        } else {
            text
        };
        let row = Rect::new(outer.x + 1, y, outer.width.saturating_sub(2), 1);
        dialog_kit::fill(buf, row, style);
        let mark = dialog_kit::checkbox_mark(*ticked);
        let lead = format!("{mark} {}", gone.name);
        let drawn = dialog_kit::put(buf, outer.x + 2, y, &lead, inner, style);
        let note = format!("  {}", msg::gone_row_on(gone.remotes.join(", ")));
        let used = drawn.width;
        if used + 2 < inner {
            let note_style = if selected { style } else { muted };
            dialog_kit::put(buf, drawn.x + used, y, &note, inner - used, note_style);
        }
        // A checklist row toggles on click: a hand, like the checkboxes.
        crate::pointer_map::hand(row);
        open.row_rects.push((row, i));
        y += 1;
    }
    // A longer list than the room shows the shared scrollbar.
    if let Some(track) = crate::scrollbar::Track::vertical(body, open.rows.len(), first) {
        crate::scrollbar::render_buf(buf, track, true, false);
    }
    y += 1;
    open.buttons.clear();
    let mut x = outer.x + 2;
    for (button, label, primary) in [
        (Button::Delete, msg::GONE_DELETE.get(), true),
        (Button::Keep, msg::GONE_KEEP.get(), false),
    ] {
        let hovered = open.hovered == Some(button);
        let state = if primary {
            dialog_kit::ButtonState::Primary {
                hovered,
                focused: false,
            }
        } else {
            dialog_kit::ButtonState::Normal {
                hovered,
                focused: false,
            }
        };
        let rect = dialog_kit::button(buf, x, y, label, state);
        open.buttons.push((rect, button));
        x = rect.x + rect.width + 2;
    }
    let hint_y = outer.y + outer.height.saturating_sub(2);
    dialog_kit::put(buf, outer.x + 2, hint_y, msg::GONE_HINT.get(), inner, muted);
}

#[cfg(test)]
mod tests;
