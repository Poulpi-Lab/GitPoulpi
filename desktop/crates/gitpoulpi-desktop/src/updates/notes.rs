//! The Release notes tab (`Help: Release Notes`, the version chip, the panel's "Release notes" button), the
//! terminal UI's: the release body of a newer version on top when one is known, then the changelog compiled
//! into this build from the running version's section on. A tab of the window after the Radar's, closed by
//! its cross, a middle click, Escape, `q` or `Release Notes: Close Tab`.
//!
//! Buttons (the terminal UI's set, order and conditions), each with a key and the palette command of the
//! same name: Download, Update now / Restart to update, Update options (`p`, the panel), Revert, Skip this
//! version, Check now.

use crate::zoom::zpx;
use std::sync::atomic::{AtomicBool, Ordering};

use gitpoulpi_i18n::msg::updates as msg;
use gitpoulpi_link::updates::{self as shared, UpdatesCommand};
use gpui_kit::component::{h_flex, text::TextView, v_flex};
use gpui_kit::{
    div, App, Context, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window,
};

use crate::commands::status;
use crate::theme::Skin;

/// `CHANGELOG.md` of the repository, compiled into the build: the crate's copy (a package cannot read outside its
/// folder; `util::tests` checks that it matches the root file).
const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

/// How often the open window looks at the state again.
const REFRESH: std::time::Duration = std::time::Duration::from_millis(250);

static OPEN: AtomicBool = AtomicBool::new(false);

/// Whether the window is open (the palette's `Close Tab` row reads it).
pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// The tab was closed: the palette's `Close Tab` row reads this at once, before the view is dropped.
pub(crate) fn mark_closed() {
    OPEN.store(false, Ordering::SeqCst);
}

/// Where the section for `running` starts in `changelog` (byte offset): its `## [x.y.z]` heading, else
/// `## [Unreleased]`, else the top.
pub fn section_start(changelog: &str, running: &str, dev: bool) -> usize {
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
    // A development build starts at `Unreleased`, as the terminal UI's tab does.
    (!dev)
        .then(|| find(&running.to_ascii_lowercase()))
        .flatten()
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
    out.push_str(&changelog[section_start(changelog, running, dev_build())..]);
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

/// The tab asks to be closed (`q`, Esc).
pub struct Close;

impl Button {
    /// The key of the button (the terminal UI's: `R` is shift-r).
    fn key(self) -> &'static str {
        match self {
            Button::Download => "d",
            Button::UpdateNow => "u",
            Button::Restart => "shift-r",
            Button::Revert => "v",
            Button::Skip => "s",
            Button::Check => "r",
            Button::Panel => "p",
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
}

/// The buttons of the tab's second row, in the terminal UI's order and with its conditions.
fn buttons(snapshot: &shared::Snapshot) -> Vec<(Button, String)> {
    use gitpoulpi_update::plan::Procedure;
    use shared::auto::Phase;
    let off = snapshot.mode == gitpoulpi_config::UpdateMode::Off;
    let mut out: Vec<(Button, String)> = Vec::new();
    let known = snapshot.available.is_some() || snapshot.skipped.is_some();
    let install = &snapshot.install;
    if known && !off {
        out.push((Button::Download, msg::BTN_DOWNLOAD.get().to_string()));
    }
    match &install.phase {
        Phase::Ready(_) => out.push((Button::Restart, msg::BTN_RESTART.get().to_string())),
        Phase::Idle | Phase::Failed(_)
            if install.updatable && snapshot.available.is_some() && !off =>
        {
            out.push((Button::UpdateNow, msg::BTN_UPDATE_NOW.get().to_string()))
        }
        Phase::Idle | Phase::Failed(_)
            if matches!(install.procedure, Procedure::Run { .. })
                && snapshot.available.is_some()
                && !off =>
        {
            out.push((Button::UpdateNow, msg::BTN_RUN_UPDATE.get().to_string()))
        }
        _ => {}
    }
    if known
        && !off
        && matches!(
            install.procedure,
            Procedure::Show { .. } | Procedure::Announce { .. }
        )
    {
        out.push((Button::Panel, msg::BTN_PANEL.get().to_string()));
    }
    if let Some(previous) = &install.revert_to {
        if !matches!(install.phase, Phase::Downloading(_) | Phase::Installing(_)) {
            out.push((Button::Revert, msg::btn_revert(previous)));
        }
    }
    if snapshot.available.is_some() && !off {
        out.push((Button::Skip, msg::BTN_SKIP.get().to_string()));
    }
    if !off {
        out.push((Button::Check, msg::BTN_CHECK.get().to_string()));
    }
    out
}

/// The heading and its look (`true`: accent, `None`: danger, else plain bold), the terminal UI's.
fn heading(snapshot: &shared::Snapshot) -> (String, Option<bool>) {
    use shared::auto::Phase;
    match &snapshot.install.phase {
        Phase::Downloading(version) => (
            match shared::auto::progress() {
                Some((done, Some(total))) if total > 0 => {
                    msg::head_downloading(version, done * 100 / total)
                }
                _ => msg::head_downloading_unknown(version),
            },
            Some(true),
        ),
        Phase::Installing(version) => (msg::head_installing(version), Some(true)),
        Phase::Ready(version) => (msg::head_ready(version), Some(true)),
        Phase::Failed(reason) => (msg::head_failed(reason), None),
        _ if snapshot.checking => (msg::HEAD_CHECKING.get().to_string(), Some(false)),
        _ => match (&snapshot.available, &snapshot.skipped) {
            (Some(r), _) => (msg::head_available(&r.version), Some(true)),
            (None, Some(r)) => (msg::head_skipped(&r.version), Some(false)),
            _ => (msg::head_current(shared::RUNNING), Some(false)),
        },
    }
}

pub struct NotesView {
    notice: Option<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    placed: bool,
    _watch: Task<()>,
}

impl gpui_kit::EventEmitter<Close> for NotesView {}

impl Drop for NotesView {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::SeqCst);
    }
}

impl NotesView {
    pub fn new(cx: &mut Context<Self>) -> Self {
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
            scroll: ScrollHandle::new(),
            placed: false,
            _watch: watch,
        }
    }

    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// What the tab shows, as text.
    pub fn text(&self) -> String {
        document(&shared::snapshot(), CHANGELOG, shared::RUNNING)
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// How far the body is scrolled, in pixels.
    pub fn scrolled(&self) -> f32 {
        -self.scroll.offset().y.as_f32()
    }

    /// The buttons now on screen.
    pub fn button_labels(&self) -> Vec<String> {
        buttons(&shared::snapshot())
            .into_iter()
            .map(|b| b.1)
            .collect()
    }

    fn scroll_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let max = self.scroll.max_offset().y.as_f32();
        let y = (self.scrolled() + delta).clamp(0.0, max);
        self.scroll
            .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-y)));
        cx.notify();
    }

    /// Presses a button: the action's answer is the notice (and the status line).
    fn press(&mut self, button: Button, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = button.command() else {
            super::panel::open(window, cx);
            return;
        };
        if let Some(line) = super::perform(command, cx) {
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
        let name = if ks.modifiers.shift && ks.key.len() == 1 {
            format!("shift-{}", ks.key)
        } else {
            ks.key.clone()
        };
        let page = (self.scroll.bounds().size.height.as_f32() - ROW).max(ROW);
        match name.as_str() {
            "escape" | "q" => cx.emit(Close),
            "up" | "k" => self.scroll_by(-ROW, cx),
            "down" | "j" => self.scroll_by(ROW, cx),
            "pageup" => self.scroll_by(-page, cx),
            "pagedown" | "space" => self.scroll_by(page, cx),
            "home" | "g" => self.scroll_by(f32::MIN / 2.0, cx),
            "end" | "shift-g" => self.scroll_by(f32::MAX / 2.0, cx),
            other => {
                let present = buttons(&shared::snapshot());
                match [
                    Button::Download,
                    Button::UpdateNow,
                    Button::Restart,
                    Button::Revert,
                    Button::Skip,
                    Button::Check,
                    Button::Panel,
                ]
                .into_iter()
                .find(|b| b.key() == other)
                {
                    // A key answers like its button; one that is not on screen does nothing, as in the
                    // terminal UI's tab.
                    Some(button) if present.iter().any(|(b, _)| *b == button) => {
                        self.press(button, window, cx)
                    }
                    _ => return,
                }
            }
        }
        cx.stop_propagation();
    }
}

impl Focusable for NotesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Height of one text row, the unit of the keys' scrolling.
const ROW: f32 = 20.0;

impl Render for NotesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let snap = shared::snapshot();
        let (head, look) = heading(&snap);
        let text = document(&snap, CHANGELOG, shared::RUNNING);
        // A newer release's notes come first; otherwise the running version's section.
        if !self.placed {
            self.placed = true;
            if snap.available.is_none() && snap.skipped.is_none() {
                let before = &CHANGELOG[..section_start(CHANGELOG, shared::RUNNING, dev_build())];
                let rows = before.lines().count() as f32;
                let y = rows * ROW;
                self.scroll
                    .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-y)));
            }
        }
        let off = snap.mode == gitpoulpi_config::UpdateMode::Off;
        let row2: gpui_kit::AnyElement =
            if off && snap.install.revert_to.is_none() {
                div()
                    .text_color(skin.muted)
                    .child(msg::HEAD_OFF.get())
                    .into_any_element()
            } else {
                let (bg, bg_hover, fg) = (skin.tb_bg, skin.tb_bg_hover, skin.tb_fg);
                h_flex()
                    .gap_2()
                    .children(
                        buttons(&snap)
                            .into_iter()
                            .enumerate()
                            .map(|(ix, (b, label))| {
                                div()
                                    .id(("notes-act", ix))
                                    .debug_selector(move || format!("notes-act-{ix}"))
                                    .px_2()
                                    .rounded(zpx(3.0))
                                    .bg(bg)
                                    .text_color(fg)
                                    .cursor_pointer()
                                    .hover(move |d| d.bg(bg_hover))
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.press(b, window, cx)
                                    }))
                            }),
                    )
                    .into_any_element()
            };
        let hint = if snap.install.updatable {
            format!("{}  {}", msg::TAB_HINT.get(), msg::TAB_HINT_UPDATE.get())
        } else {
            msg::TAB_HINT.get().to_string()
        };
        let mut title = div()
            .debug_selector(|| "notes-head".into())
            .font_weight(gpui_kit::FontWeight::BOLD)
            .child(SharedString::from(head));
        title = match look {
            Some(true) => title.text_color(skin.accent),
            Some(false) => title.text_color(skin.text),
            None => title.text_color(skin.danger),
        };
        v_flex()
            .id("release-notes")
            .key_context("GpNotes")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .size_full()
            .px_3()
            .pt_1()
            .gap_1()
            .child(title)
            .child(row2)
            .child(div().h(zpx(1.0)).w_full().bg(skin.border))
            .child(
                div()
                    .id("notes-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        crate::util::select_text::keep_focus(div())
                            .child(TextView::markdown("release-notes", text).selectable(true)),
                    ),
            )
            .child(
                div()
                    .min_h(zpx(16.0))
                    .text_xs()
                    .text_color(skin.accent)
                    .child(SharedString::from(self.notice.clone().unwrap_or_default())),
            )
            .child(
                div()
                    .debug_selector(|| "notes-hint".into())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(hint)),
            )
    }
}

fn dev_build() -> bool {
    option_env!("GITPOULPI_GIT_HASH").is_some_and(|h| !h.is_empty())
}

/// Shows the tab (the window's Release notes); the open one is reused.
pub fn open(window: &mut Window, cx: &mut App) {
    let Some(shell) = crate::app::tabs::shell_of(cx) else {
        return;
    };
    shell.update(cx, |s, cx| s.open_notes(window, cx));
}

/// The open tab's view, if any.
pub fn current(cx: &App) -> Option<Entity<NotesView>> {
    crate::app::tabs::shell_of(cx)?.read(cx).notes().cloned()
}

/// `Release Notes: Close Tab`: closes the tab; the reason when it is not open.
pub fn close(window: &mut Window, cx: &mut App) {
    match crate::app::tabs::shell_of(cx) {
        Some(shell) if shell.read(cx).notes().is_some() => {
            shell.update(cx, |s, cx| s.close_notes(window, cx))
        }
        _ => status::set(cx, msg::WHY_NOTES_CLOSED.get()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str =
        "# Changelog\n\n## [Unreleased]\n- next\n\n## [1.2.0]\n- two\n\n## [1.1.0]\n- one\n";

    #[test]
    fn the_changelog_starts_at_the_running_version_else_unreleased_else_the_top() {
        assert!(LOG[section_start(LOG, "1.2.0", false)..].starts_with("## [1.2.0]"));
        assert!(LOG[section_start(LOG, "9.9.9", false)..].starts_with("## [Unreleased]"));
        assert_eq!(section_start("no headings", "1.0.0", false), 0);
    }
}
