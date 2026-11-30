//! The Release notes window (`Help: Release Notes`, the panel's "Release notes" button): the release
//! body of a newer version on top when one is known, then the changelog compiled into this build from the
//! running version's section on. The terminal UI shows it as a tab of the Home window; here it is a
//! dialog of its own, closed by its cross, Escape, `q` or `Release Notes: Close Tab`.
//!
//! Buttons, each with a key and the palette command of the same name: Download, Update now, Restart to
//! update, Revert, Skip this version, Check now, Update options (the panel). A button the state does not
//! allow is dimmed; its key still answers with the reason.

use crate::zoom::zpx;
use std::sync::atomic::{AtomicBool, Ordering};

use gitpoulpi_i18n::msg::updates as msg;
use gitpoulpi_link::updates::{self as shared, UpdatesCommand};
use gpui_kit::component::{h_flex, text::TextView, v_flex, WindowExt as _};
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, WeakEntity, Window,
};

use crate::commands::status;
use crate::panels::activity::widgets::chip;
use crate::theme::Skin;

/// `CHANGELOG.md` of the repository, compiled into the build.
const CHANGELOG: &str = include_str!("../../../../../CHANGELOG.md");

/// How often the open window looks at the state again.
const REFRESH: std::time::Duration = std::time::Duration::from_millis(250);

static OPEN: AtomicBool = AtomicBool::new(false);

/// Whether the window is open (the palette's `Close Tab` row reads it).
pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// Where the section for `running` starts in `changelog` (byte offset): its `## [x.y.z]` heading, else
/// `## [Unreleased]`, else the top.
pub fn section_start(changelog: &str, running: &str) -> usize {
    let find = |needle: &str| -> Option<usize> {
        let mut at = 0;
        for line in changelog.split_inclusive('\n') {
            let t = line.trim_start();
            if t.starts_with("## ")
                && t[3..]
                    .trim_start_matches('[')
                    .to_ascii_lowercase()
                    .starts_with(needle)
            {
                return Some(at);
            }
            at += line.len();
        }
        None
    };
    find(&running.to_ascii_lowercase())
        .or_else(|| find("unreleased"))
        .unwrap_or(0)
}

/// What the window says: the newer release's notes (a line of advice first when this build cannot take
/// it), then the changelog from the running version on.
pub fn document(snap: &shared::Snapshot, changelog: &str, running: &str) -> String {
    use gitpoulpi_update::plan::Procedure;
    let mut out = String::new();
    if let Some(release) = snap.available.as_ref().or(snap.skipped.as_ref()) {
        match &snap.install.procedure {
            Procedure::Nothing(_) => {
                out.push_str(msg::NOTE_NOT_UPDATABLE.get());
                out.push_str("\n\n");
            }
            Procedure::Show { .. } | Procedure::Announce { .. } => {
                out.push_str(msg::NOTE_SEE_PANEL.get());
                out.push_str("\n\n");
            }
            Procedure::Swap { .. } | Procedure::Run { .. } => {}
        }
        if release.notes.trim().is_empty() {
            out.push_str(msg::NOTES_EMPTY.get());
        } else {
            out.push_str(release.notes.trim());
        }
        out.push_str("\n\n---\n\n");
    }
    out.push_str(&changelog[section_start(changelog, running)..]);
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Button {
    Download,
    UpdateNow,
    Restart,
    Revert,
    Skip,
    Check,
    Panel,
}

impl Button {
    const ALL: [Button; 7] = [
        Button::Download,
        Button::UpdateNow,
        Button::Restart,
        Button::Revert,
        Button::Skip,
        Button::Check,
        Button::Panel,
    ];

    fn key(self) -> &'static str {
        match self {
            Button::Download => "d",
            Button::UpdateNow => "u",
            Button::Restart => "shift-r",
            Button::Revert => "v",
            Button::Skip => "s",
            Button::Check => "r",
            Button::Panel => "o",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Button::Restart => "R",
            other => other.key(),
        }
    }

    fn label(self, snap: &shared::Snapshot) -> String {
        match self {
            Button::Download => msg::BTN_DOWNLOAD.get().to_string(),
            Button::UpdateNow => msg::BTN_UPDATE_NOW.get().to_string(),
            Button::Restart => msg::BTN_RESTART.get().to_string(),
            Button::Revert => match &snap.install.revert_to {
                Some(previous) => msg::btn_revert(previous),
                None => msg::btn_revert("..."),
            },
            Button::Skip => msg::BTN_SKIP.get().to_string(),
            Button::Check => msg::BTN_CHECK.get().to_string(),
            Button::Panel => msg::BTN_PANEL.get().to_string(),
        }
    }

    fn command(self) -> Option<UpdatesCommand> {
        Some(match self {
            Button::Download => UpdatesCommand::Download,
            Button::UpdateNow => UpdatesCommand::UpdateNow,
            Button::Restart => UpdatesCommand::Restart,
            Button::Revert => UpdatesCommand::Revert,
            Button::Skip => UpdatesCommand::Skip,
            Button::Check => UpdatesCommand::CheckNow,
            Button::Panel => return None,
        })
    }

    /// Why the button does nothing now (`None`: it works).
    fn why(self, whys: &shared::Whys, known: bool) -> Option<&'static str> {
        match self {
            Button::Download | Button::Skip => (!known).then_some(msg::WHY_NO_UPDATE.get()),
            Button::UpdateNow => whys.update_now,
            Button::Restart => whys.restart,
            Button::Revert => whys.revert,
            Button::Check | Button::Panel => None,
        }
    }
}

struct OpenNotes(WeakEntity<NotesView>);
impl Global for OpenNotes {}

pub struct NotesView {
    notice: Option<String>,
    focus: FocusHandle,
    _watch: Task<()>,
}

impl Drop for NotesView {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::SeqCst);
    }
}

impl NotesView {
    fn new(cx: &mut Context<Self>) -> Self {
        // Repaints while open (the download's percentage, the answer of a check): a look every moment,
        // never a wait on a process-wide wake-up.
        let watch = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        OPEN.store(true, Ordering::SeqCst);
        Self {
            notice: None,
            focus: cx.focus_handle(),
            _watch: watch,
        }
    }

    /// What the window shows, as text.
    pub fn text(&self) -> String {
        document(&shared::snapshot(), CHANGELOG, shared::RUNNING)
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Presses a button: the action's answer is the notice (and the status line).
    fn press(&mut self, button: Button, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = button.command() else {
            OPEN.store(false, Ordering::SeqCst);
            window.close_dialog(cx);
            window.defer(cx, super::panel::open);
            return;
        };
        let snap = shared::snapshot();
        let known = snap.available.is_some() || snap.skipped.is_some();
        let line = match button.why(&shared::whys(), known) {
            Some(why) => Some(why.to_string()),
            None => super::perform(command, cx),
        };
        if let Some(line) = line {
            self.notice = Some(line.clone());
            status::set(cx, line);
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let name = if ks.modifiers.shift {
            format!("shift-{}", ks.key)
        } else {
            ks.key.clone()
        };
        if matches!(name.as_str(), "escape" | "q") {
            OPEN.store(false, Ordering::SeqCst);
            window.close_dialog(cx);
        } else if let Some(button) = Button::ALL.into_iter().find(|b| b.key() == name) {
            self.press(button, window, cx);
        }
    }
}

impl Focusable for NotesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for NotesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let snap = shared::snapshot();
        let whys = shared::whys();
        let known = snap.available.is_some() || snap.skipped.is_some();
        let (head, _) = super::model::status(&snap, shared::auto::progress());
        let text = document(&snap, CHANGELOG, shared::RUNNING);
        let buttons = Button::ALL.into_iter().map(|b| {
            let enabled = b.why(&whys, known).is_none();
            chip(
                ("notes-act", b as usize),
                b.label(&snap),
                b.hint(),
                enabled,
                false,
                &skin,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.press(b, window, cx)))
        });
        v_flex()
            .key_context("GpNotes")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .w_full()
            .p_3()
            .gap_2()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(msg::TAB_TITLE.get()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(skin.accent)
                    .child(SharedString::from(head)),
            )
            .child(h_flex().gap_2().flex_wrap().children(buttons))
            .child(
                div()
                    .id("notes-body")
                    .h(zpx(360.0))
                    .overflow_y_scroll()
                    .border_t_1()
                    .border_color(skin.border)
                    .pt_2()
                    .child(TextView::markdown("release-notes", text).selectable(true)),
            )
            .child(
                div()
                    .min_h(zpx(18.0))
                    .text_xs()
                    .text_color(skin.accent)
                    .child(SharedString::from(self.notice.clone().unwrap_or_default())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::TAB_HINT.get()),
            )
    }
}

/// Shows the window; the open one is reused.
pub fn open(window: &mut Window, cx: &mut App) {
    if current(cx).is_some() {
        return;
    }
    let view = cx.new(NotesView::new);
    cx.set_global(OpenNotes(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, _, _| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                .w(zpx(760.0))
                .p_0()
                .content(move |content, _, _| content.child(view.clone()))
        }
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
}

/// The open window, if any.
pub fn current(cx: &App) -> Option<Entity<NotesView>> {
    cx.try_global::<OpenNotes>().and_then(|o| o.0.upgrade())
}

/// `Release Notes: Close Tab`: closes the window; the reason when it is not open.
pub fn close(window: &mut Window, cx: &mut App) {
    if current(cx).is_some() {
        OPEN.store(false, Ordering::SeqCst);
        window.close_dialog(cx);
    } else {
        status::set(cx, msg::WHY_NOTES_CLOSED.get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str =
        "# Changelog\n\n## [Unreleased]\n- next\n\n## [1.2.0]\n- two\n\n## [1.1.0]\n- one\n";

    #[test]
    fn the_changelog_starts_at_the_running_version_else_unreleased_else_the_top() {
        assert!(LOG[section_start(LOG, "1.2.0")..].starts_with("## [1.2.0]"));
        assert!(LOG[section_start(LOG, "9.9.9")..].starts_with("## [Unreleased]"));
        assert_eq!(section_start("no headings", "1.0.0"), 0);
    }
}
