//! The side panes (Refs, the right pane) drawn from their last frame when nothing they show changed: a Log
//! wheel or a key in the Log no longer lays out and paints them again (`docs/developer/perf-budgets.md`,
//! "Desktop frames").
//!
//! The toolkit reuses a cached view's last frame until the view (or a view drawn inside it) is notified,
//! its bounds, clip or text style change, or the window refreshes (the focus, a tooltip, a press, a drop,
//! a resize, every settings change through `refresh_windows`). A hover change notifies the view whose
//! element is hovered. What a pane reads from outside its own entity changes without any of these, so a
//! [`Gate`] draws the pane afresh, not from its cache, in any frame where:
//!
//! - [`Outside`] differs from the frame before: every change the workspace made (`Workspace` counts its
//!   own notifies and the look and settings globals it observes), every command run (palette, keys,
//!   menus), and the values read from thread-locals and globals set in the middle of a frame, where a
//!   `refresh_windows` is lost (the zoom, the window's scale and rem, the language and git terms with the
//!   pull request wording, the settings epoch, the flow grouping, the `Ctrl+N` badges, the focused
//!   element, the keyboard modifiers, whether the window is active, the authors' pictures landed (they
//!   notify the Log only), the minute (relative dates));
//! - the pane has the keyboard: its focus mark is recorded while it is drawn (`util::focus_mark`);
//! - the pointer is over the pane, or was in the frame before: a hover is painted from the hit test of
//!   the frame that drew it, and the pointer can land elsewhere without a move (a wheel at another place,
//!   something opened under it);
//! - something is carried (the drop highlights follow the pointer).
//!
//! Some of these overlap (a settings change also refreshes the window): `tests/shell/pane_cache_window.rs`
//! says which ones a check turns red without.
//!
//! `GITPOULPI_DESKTOP_PANE_CACHE=0` (or [`set_enabled`]) draws the panes afresh in every frame, as before:
//! the tests compare the two, and the bench measures both.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    canvas, AnyElement, App, Bounds, Entity, FocusHandle, IntoElement, Modifiers, Pixels, Render,
    StyleRefinement, Styled as _, Window,
};

thread_local! {
    /// 0: not read yet, 1: on, 2: off. Per thread: the UI runs on one, and each window test has its own.
    static ENABLED: Cell<u8> = const { Cell::new(0) };
}

/// Whether the side panes may be drawn from their last frame (on unless `GITPOULPI_DESKTOP_PANE_CACHE`
/// is `0`, `off`, `false` or `no`).
pub fn enabled() -> bool {
    ENABLED.with(|e| match e.get() {
        1 => true,
        2 => false,
        _ => {
            let on = !matches!(
                std::env::var("GITPOULPI_DESKTOP_PANE_CACHE").as_deref(),
                Ok("0" | "off" | "false" | "no")
            );
            e.set(if on { 1 } else { 2 });
            on
        }
    })
}

/// Turns the cache on or off on this thread (tests, the bench). The next frame draws every pane afresh
/// either way (the fingerprint of the frame before is dropped when off).
pub fn set_enabled(on: bool) {
    ENABLED.with(|e| e.set(if on { 1 } else { 2 }));
}

/// What a side pane reads that its own notifies do not cover. Equal in two frames: the pane may be
/// drawn from its cache in the second.
#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    /// `Workspace`'s own notifies and the globals it observes.
    pub workspace: u64,
    /// Commands run (palette, keys, menus: `commands::exec::run`).
    pub commands: u64,
    pub settings: u64,
    pub zoom: f32,
    pub scale: f32,
    pub rem: Pixels,
    pub words: u64,
    pub flow: u64,
    pub badges: Vec<(char, crate::commands::nav_badges::NavTarget)>,
    pub focused: Option<FocusHandle>,
    pub modifiers: Modifiers,
    pub active: bool,
    pub pictures: u64,
    pub minute: u64,
}

impl Outside {
    /// Now. `workspace`: the workspace's change count; `pictures`: the authors' pictures landed so far.
    pub fn now(workspace: u64, pictures: u64, window: &Window, cx: &App) -> Self {
        let minute = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 60);
        Outside {
            workspace,
            commands: crate::commands::exec::commands_run(),
            settings: crate::prefs::PrefsStore::get(cx).epoch(),
            zoom: crate::zoom::live_factor(),
            scale: window.scale_factor(),
            rem: window.rem_size(),
            words: gitpoulpi_i18n::epoch(),
            flow: crate::flow::store::version(),
            badges: crate::commands::nav_badges::published(cx),
            focused: window.focused(cx),
            modifiers: window.modifiers(),
            active: window.is_window_active(),
            pictures,
            minute,
        }
    }
}

/// One pane's gate: what [`Outside`] was when it was last drawn, and where the pane's slot was.
#[derive(Default)]
pub struct Gate {
    last: Option<Outside>,
    /// The pointer was over the pane in the last frame.
    pointer_was_over: bool,
    /// The pane's slot as last laid out (recorded by [`Gate::slot_probe`], drawn every frame beside it).
    slot: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Gate {
    /// `view` as this frame draws it: from its cache when [`Outside`] is the last frame's, the pane does
    /// not have the keyboard, the pointer is not over it (nor was in the last frame) and nothing is
    /// carried; afresh otherwise. The pane fills its slot (a cached view is laid out from its style, not
    /// measured). A frame drawn afresh leaves no cache: the next cached frame renders the pane again.
    pub fn element<T: Render>(
        &mut self,
        view: &Entity<T>,
        holds_focus: bool,
        outside: Outside,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let same = self.last.as_ref() == Some(&outside);
        self.last = Some(outside);
        let pointer_over = self
            .slot
            .get()
            .is_some_and(|b| b.contains(&window.mouse_position()));
        let pointer_was_over = std::mem::replace(&mut self.pointer_was_over, pointer_over);
        if enabled()
            && same
            && !holds_focus
            && !pointer_over
            && !pointer_was_over
            && !cx.has_active_drag()
        {
            view.clone()
                .cached(StyleRefinement::default().size_full())
                .into_any_element()
        } else {
            view.clone().into_any_element()
        }
    }

    /// Records where the pane's slot is laid out: a child of the slot (absolute, full size), outside the
    /// cached view so it runs in every frame.
    pub fn slot_probe(&self) -> impl IntoElement {
        let slot = self.slot.clone();
        canvas(move |b, _, _| slot.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }
}
