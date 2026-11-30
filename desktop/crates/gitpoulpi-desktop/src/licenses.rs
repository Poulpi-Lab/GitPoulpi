//! The Licenses and credits window (`Help: Licenses and Credits`, the About window's twin of the terminal
//! UI's `t` view): the notices of the desktop frontend, the crates this build is made of, then the
//! third-party licenses and credits built into every GitPoulpi program (`gitpoulpi_core::licenses`).
//!
//! The crate list is read from the desktop workspace's `Cargo.lock`, compiled into the build, so it needs
//! no build script, no `cargo metadata` and no network: it names every external crate with its version.
//! (The shared notices carry the license column for the crates of the main workspace; a license column
//! for the desktop's own crates would come from a shared generator, see the extraction requests.)
//!
//! Keys: Up / Down, PageUp / PageDown, Home / End scroll; Escape, `t` and `q` close, like the cross.

use crate::zoom::zpx;
use std::rc::Rc;

use gitpoulpi_i18n::msg::about as msg;
use gpui_kit::component::{v_flex, WindowExt as _};
use gpui_kit::{
    div, uniform_list, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollStrategy,
    SharedString, Styled as _, UniformListScrollHandle, Window,
};

use crate::theme::Skin;

/// The notices of the desktop frontend (its fonts).
const DESKTOP_NOTICES: &str = include_str!("../../../THIRD-PARTY-NOTICES.md");
/// The desktop workspace's lock file: every crate of the build, with its version.
const LOCK: &str = include_str!("../../../Cargo.lock");

/// Lines of one page for PageUp / PageDown.
const PAGE: usize = 20;

/// The external crates of a `Cargo.lock` (the ones with a `source`), as `name version`, sorted and
/// without repeats.
pub fn crates_of(lock: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut name, mut version, mut external) = (None::<&str>, None::<&str>, false);
    let mut flush = |name: &mut Option<&str>, version: &mut Option<&str>, external: &mut bool| {
        if let (Some(n), Some(v), true) = (name.take(), version.take(), *external) {
            out.push(format!("{n} {v}"));
        }
        *external = false;
    };
    for line in lock.lines() {
        if line.starts_with("[[package]]") {
            flush(&mut name, &mut version, &mut external);
        } else if let Some(v) = line.strip_prefix("name = ") {
            name = Some(v.trim_matches('"'));
        } else if let Some(v) = line.strip_prefix("version = ") {
            version = Some(v.trim_matches('"'));
        } else if line.starts_with("source = ") {
            external = true;
        }
    }
    flush(&mut name, &mut version, &mut external);
    out.sort();
    out.dedup();
    out
}

/// What the window shows, one line each: the desktop notices, the crate list, the shared notices.
pub fn lines() -> Vec<String> {
    let crates = crates_of(LOCK);
    let mut out: Vec<String> = DESKTOP_NOTICES.lines().map(str::to_string).collect();
    out.push(String::new());
    out.push(msg::crates_title(crates.len()));
    out.push("=".repeat(24));
    out.extend(crates);
    out.push(String::new());
    out.push(msg::LICENSES_TITLE.get().to_string());
    out.push("=".repeat(24));
    out.extend(
        gitpoulpi_core::licenses::THIRD_PARTY
            .lines()
            .map(str::to_string),
    );
    out
}

struct Open(gpui_kit::WeakEntity<LicensesView>);
impl gpui_kit::Global for Open {}

/// The open window, if any.
pub fn current(cx: &App) -> Option<Entity<LicensesView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

pub struct LicensesView {
    lines: Rc<Vec<SharedString>>,
    scroll: UniformListScrollHandle,
    top: usize,
    focus: FocusHandle,
}

impl LicensesView {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            lines: Rc::new(lines().into_iter().map(SharedString::from).collect()),
            scroll: UniformListScrollHandle::new(),
            top: 0,
            focus: cx.focus_handle(),
        }
    }

    /// The text shown, line by line.
    pub fn lines(&self) -> &[SharedString] {
        &self.lines
    }

    /// The first line on screen.
    pub fn top(&self) -> usize {
        self.top
    }

    /// Scrolls by `delta` lines (clamped to the text).
    pub fn scroll_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = self.lines.len().saturating_sub(1) as isize;
        self.top = (self.top as isize + delta).clamp(0, last) as usize;
        self.scroll.scroll_to_item(self.top, ScrollStrategy::Top);
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        match ks.key.as_str() {
            "escape" | "t" | "q" => window.close_dialog(cx),
            "up" | "k" => self.scroll_by(-1, cx),
            "down" | "j" => self.scroll_by(1, cx),
            "pageup" => self.scroll_by(-(PAGE as isize), cx),
            "pagedown" | "space" => self.scroll_by(PAGE as isize, cx),
            "home" => self.scroll_by(isize::MIN / 2, cx),
            "end" => self.scroll_by(isize::MAX / 2, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Focusable for LicensesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for LicensesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let lines = self.lines.clone();
        let list = uniform_list("licenses-lines", lines.len(), {
            let lines = lines.clone();
            let text = skin.text;
            move |range, _window, _cx| {
                range
                    .map(|ix| {
                        div()
                            .h(zpx(18.0))
                            .px_3()
                            .text_xs()
                            .text_color(text)
                            .font_family(crate::fonts::MONO_FAMILY)
                            .whitespace_nowrap()
                            .child(lines[ix].clone())
                            .into_any_element()
                    })
                    .collect()
            }
        })
        .flex_1()
        .min_h_0()
        .track_scroll(&self.scroll);
        v_flex()
            .id("licenses")
            .key_context("GpLicenses")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .w_full()
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(msg::LICENSES_TITLE.get()),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::LICENSES_HINT.get()),
            )
            .child(
                div()
                    .h(zpx(440.0))
                    .flex()
                    .border_t_1()
                    .border_color(skin.border)
                    .child(list),
            )
    }
}

/// Shows the window.
pub fn open(window: &mut Window, cx: &mut App) -> Entity<LicensesView> {
    let view = cx.new(LicensesView::new);
    cx.set_global(Open(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, _, _| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                .w(zpx(820.0))
                .p_0()
                .content(move |content, _, _| content.child(view.clone()))
        }
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crate_list_has_the_external_crates_only() {
        let lock = "version = 4\n\n[[package]]\nname = \"mine\"\nversion = \"0.1.0\"\n\n\
[[package]]\nname = \"serde\"\nversion = \"1.0.1\"\nsource = \"registry+https://x\"\n\n\
[[package]]\nname = \"anyhow\"\nversion = \"1.0.2\"\nsource = \"registry+https://x\"\n";
        assert_eq!(crates_of(lock), vec!["anyhow 1.0.2", "serde 1.0.1"]);
    }

    #[test]
    fn the_real_lock_lists_many_crates_and_the_text_ends_with_the_shared_notices() {
        let crates = crates_of(LOCK);
        assert!(crates.len() > 100, "{}", crates.len());
        assert!(crates.iter().any(|c| c.starts_with("serde ")));
        let all = lines();
        assert!(all.iter().any(|l| l.contains("Adwaita Sans")));
        assert!(all
            .iter()
            .any(|l| l.contains(&msg::crates_title(crates.len()))));
        assert!(all.len() > 10_000);
    }
}
