//! The status line's one message: what a command, a pending key chord or an action said last.
//!
//! Kept deliberately small: a global holding the [`Notice`], setters and getters. Commands, the
//! workspace (`say`, the link's results in `app::live`) and the key handling all write here, and the
//! status line reads it when it draws, so there is one place a line can come from.

use std::time::{Duration, Instant};

use gpui_kit::{App, Global, SharedString};

/// One line of the status line; `error` marks a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: true,
        }
    }
}

#[derive(Default)]
struct Message(Option<Notice>);
impl Global for Message {}

/// When the message on show was set, and which one it is (every `set` counts one more): what a refresh
/// that ends a message reads ([`clear_if_stale`]).
#[derive(Default)]
struct Shown {
    serial: u64,
    at: Option<Instant>,
}
impl Global for Shown {}

/// The last messages set, oldest first, even those a refresh has ended since: what was said, for a reader
/// that comes late (the headless tests on a loaded machine).
#[derive(Default)]
struct Said(std::collections::VecDeque<(u64, Notice)>);
impl Global for Said {}

/// How many messages [`said`] remembers.
const SAID_LEN: usize = 64;

/// The last messages set, oldest first (at most 64), whether or not they are still on show.
pub fn said(cx: &App) -> Vec<Notice> {
    said_since(cx, 0)
}

/// The messages set after the one numbered `serial` ([`serial`]), oldest first (of the last 64).
pub fn said_since(cx: &App, serial: u64) -> Vec<Notice> {
    cx.try_global::<Said>()
        .map(|s| {
            s.0.iter()
                .filter(|(n, _)| *n > serial)
                .map(|(_, notice)| notice.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// How long a message is immune to the refresh that ends it (the terminal UI's `MESSAGE_MIN_LIFETIME`).
pub const MIN_LIFETIME: Duration = Duration::from_secs(3);

/// Shows `text` in the status line until the next message or [`clear`].
pub fn set(cx: &mut App, text: impl Into<String>) {
    // `ui.pr_terminology`: the terminal UI rewrites its status messages the same way.
    let text = crate::terminology::tr(&text.into()).into_owned();
    set_notice(cx, Notice::info(text));
}

/// Shows `text` as a failure.
pub fn set_error(cx: &mut App, text: impl Into<String>) {
    set_notice(cx, Notice::error(text));
}

/// Shows `notice`.
pub fn set_notice(cx: &mut App, notice: Notice) {
    let serial = cx.try_global::<Shown>().map_or(0, |s| s.serial) + 1;
    cx.set_global(Shown {
        serial,
        at: Some(Instant::now()),
    });
    let said = &mut cx.default_global::<Said>().0;
    if said.len() == SAID_LEN {
        said.pop_front();
    }
    said.push_back((serial, notice.clone()));
    cx.set_global(Message(Some(notice)));
    cx.refresh_windows();
}

/// Which message is on show (it changes with every `set`).
pub fn serial(cx: &App) -> u64 {
    cx.try_global::<Shown>().map_or(0, |s| s.serial)
}

/// A refresh landed: as in the terminal UI it ends a message that has been showing for
/// [`MIN_LIFETIME`] (an in-flight "checking out main..." line, a stale error), never one that has only
/// just appeared. Returns how long the message on show still has before a refresh may end it, when it is
/// too young now.
pub fn clear_if_stale(cx: &mut App) -> Option<Duration> {
    notice(cx)?;
    let age = cx
        .try_global::<Shown>()
        .and_then(|s| s.at)
        .map_or(MIN_LIFETIME, |at| at.elapsed());
    if age >= MIN_LIFETIME {
        clear(cx);
        None
    } else {
        Some(MIN_LIFETIME - age)
    }
}

/// Removes the message.
pub fn clear(cx: &mut App) {
    if notice(cx).is_some() {
        cx.set_global(Message(None));
        cx.refresh_windows();
    }
}

/// The message to show, if any.
pub fn notice(cx: &App) -> Option<Notice> {
    cx.try_global::<Message>().and_then(|m| m.0.clone())
}

/// The text of the message to show, if any.
pub fn current(cx: &App) -> Option<SharedString> {
    notice(cx).map(|n| SharedString::from(n.text))
}
