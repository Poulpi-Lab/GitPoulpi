//! Input handling: the one command layer, and the key-event dispatch (modal
//! guard chain, input modes, Normal mode).

/// The tab-level actions' borrow of the window's state (`tabs::TabCtx`).
macro_rules! tab_ctx {
    ($cx:expr) => {
        TabCtx {
            session: $cx.session,
            link: $cx.link,
            current: $cx.repo,
            cwd: $cx.cwd,
            dialogs: &mut *$cx.repo_dialogs,
            tabs: &mut *$cx.repo_tabs,
            active_tab: &mut *$cx.active_tab,
            switch_to: &mut *$cx.switch_to,
            close_window: &mut *$cx.close_window,
            show_management: &mut *$cx.show_management,
            management: &mut *$cx.management,
            repo_menu: &mut *$cx.repo_menu,
            input_mode: &mut *$cx.input_mode,
            clipboard: &mut *$cx.clipboard,
            pending_worktree_tab: &mut *$cx.pending_worktree_tab,
            remote_ui: &mut *$cx.remote_ui,
        }
    };
}

pub(super) mod commands;
mod keys_modes;
mod keys_normal;
mod keys_normal_lists;
mod keys_normal_nav;
mod keys_prefix;
pub(super) mod menu_actions;
mod modal;
mod mouse_drag;
mod mouse_left;
mod mouse_left_menus;
mod mouse_left_panes;
mod mouse_modes;
mod mouse_moved;
mod mouse_prelude;
mod mouse_right;
mod mouse_scroll;
#[cfg(test)]
mod msg_tests;
mod pointer;
mod prompt_host;

use crate::event_loop::*;
use crate::keymap::term::TermKeymap;
use commands::CommandCtx;
pub(in crate::event_loop) use commands::Flow;
use crossterm::event::MouseEvent;
pub(in crate::event_loop) use keys_prefix::open_rewrite_proposed;
pub(in crate::event_loop) use mouse_modes::{overflow_menu_event, popup_list_mouse, ListMouse};
pub(in crate::event_loop) use mouse_prelude::main_field_event;

/// The per-event values the key handlers read besides the window state.
pub(in crate::event_loop) struct KeyEnv<'a> {
    pub(in crate::event_loop) km: &'a keymap::Keymap,
    /// The vim-style count prefix accumulated so far (1 when none).
    pub(in crate::event_loop) count: i32,
    pub(in crate::event_loop) palette_ctx: PaletteContext,
    pub(in crate::event_loop) unpushed_tags: &'a HashSet<String>,
}

/// Routes one key press. The order is the precedence between surfaces:
/// popups, dialogs and overlays first (`modal`), then the input mode that
/// has the keyboard, then the Normal-mode keymap.
pub(in crate::event_loop) fn handle_key(
    cx: &mut CommandCtx<'_>,
    env: &KeyEnv<'_>,
    key: KeyEvent,
) -> io::Result<Flow> {
    let slots = open_menu::MenuSlots::of(cx);
    let flow = handle_key_inner(cx, env, key);
    slots.keep_only_the_newest(cx);
    flow
}

/// What the Activity Log (an entry's remedy button) or the palette asked the
/// window to do.
pub(in crate::event_loop) fn apply_card_command(
    cx: &mut CommandCtx<'_>,
    command: crate::activity_log::Command,
) {
    use crate::activity_log::Command;
    match command {
        Command::Submit(action) => cx.link.submit_action(action),
        Command::Message(text) => *cx.last_message = Some(text),
        Command::OpenIntegrations => {
            let mut state = PreferencesState::open(cx.repo_root);
            let _ = state.show_page(Some(gitpoulpi_ipc::ui::SettingsPage::Integrations), None);
            *cx.preferences = Some(state);
        }
        Command::OpenRepoAuth => {
            let mut state = PreferencesState::open(cx.repo_root);
            state.open_repo_auth_page();
            *cx.preferences = Some(state);
        }
    }
}

/// The jobs panel's Enter / double click on a job of another repository:
/// show that repository's tab. A job of the repository on screen, or of no
/// repository (a clone), only closes the panel.
fn apply_jobs_goto(cx: &mut CommandCtx<'_>) {
    let Some(id) = crate::jobs_ui::take_goto() else {
        return;
    };
    if id == cx.repo.id {
        return;
    }
    let Some(index) = cx
        .repo_tabs
        .iter()
        .position(|t| crate::tabs::repo_ref_for(t.path.clone()).id == id)
    else {
        return;
    };
    if let Some(message) = crate::tabs::apply_switcher_action(
        repo_switcher::SwitcherAction::Focus(index),
        cx.session,
        cx.link,
        cx.repo,
        &mut *cx.repo_dialogs,
        &mut *cx.repo_tabs,
        &mut *cx.active_tab,
        &mut *cx.switch_to,
        &mut *cx.close_window,
    ) {
        *cx.last_message = Some(message);
    }
    *cx.should_quit |= cx.switch_to.is_some() || *cx.close_window;
}

/// What the update panel asked of the window: a status line, or the Release
/// notes tab.
fn apply_update_panel(cx: &mut CommandCtx<'_>, event: crate::updates::panel::Event) {
    use crate::updates::panel::Event;
    match event {
        Event::None => {}
        Event::Message(line) => *cx.last_message = Some(line),
        Event::ReleaseNotes => {
            go_to_management(ManagementEntry::ReleaseNotes, &mut tab_ctx!(cx));
            *cx.should_quit |= cx.show_management.is_some();
        }
    }
}

fn handle_key_inner(cx: &mut CommandCtx<'_>, env: &KeyEnv<'_>, key: KeyEvent) -> io::Result<Flow> {
    if key.kind == KeyEventKind::Press {
        if let Some(flow) = dialog_frame_key(cx, env, key) {
            return Ok(flow);
        }
    }
    // The Activity Log is modal and takes every key.
    // `Ctrl+N` starts the badge prefix over it (`activity_log::nav_targets`);
    // the key after it is read by `keys_prefix::navigation`.
    if key.kind == KeyEventKind::Press
        && crate::activity_log::is_open()
        && matches!(*cx.input_mode, InputMode::Normal)
    {
        if env.km.is(Bind::GlobalNavPrefix, &key) && !crate::activity_log::nav_targets().is_empty()
        {
            *cx.input_mode = InputMode::Navigation;
            return Ok(Flow::Handled);
        }
        if let Some(command) = crate::activity_log::on_panel_key(key) {
            apply_card_command(cx, command);
        }
        return Ok(Flow::Handled);
    }
    // So is the update panel.
    if key.kind == KeyEventKind::Press && crate::updates::panel::is_open() {
        let event = crate::updates::panel::on_key(key);
        apply_update_panel(cx, event);
        return Ok(Flow::Handled);
    }
    // So is the jobs panel; its Enter may ask for another repository's tab.
    if key.kind == KeyEventKind::Press && crate::jobs_ui::panel_open() {
        crate::jobs_ui::panel_key(key);
        apply_jobs_goto(cx);
        return Ok(Flow::Handled);
    }
    if modal::handle(cx, env, key)? == Flow::Handled {
        return Ok(Flow::Handled);
    }
    if !matches!(*cx.input_mode, InputMode::Normal) {
        return keys_modes::handle(cx, env, key);
    }
    // `Ctrl+J` / `Ctrl+K` move every list like the arrows do (the popups' own
    // lists read them in `popup_list::nav`). Here, in the main window, they
    // are the arrows unless a text field has the keyboard: `Ctrl+K` there
    // keeps killing to the end of the line.
    let key = ctrl_list_key(cx, key);
    if keys_normal::handle(cx, env, key)? == Flow::Handled
        || keys_normal_lists::handle(cx, env, key)? == Flow::Handled
    {
        return Ok(Flow::Handled);
    }
    keys_normal_nav::handle(cx, env, key)
}

/// `Ctrl+J` / `Ctrl+K` as `Down` / `Up` when no text field of the main window
/// has the keyboard.
fn ctrl_list_key(cx: &CommandCtx<'_>, key: KeyEvent) -> KeyEvent {
    if key.modifiers != KeyModifiers::CONTROL
        || MainField::active(
            &InputMode::Normal,
            *cx.composer_focus,
            *cx.commit_filter_focus,
        )
        .is_some()
    {
        return key;
    }
    match key.code {
        KeyCode::Char('j' | 'J') => {
            KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, key.kind)
        }
        KeyCode::Char('k' | 'K') => {
            KeyEvent::new_with_kind(KeyCode::Up, KeyModifiers::NONE, key.kind)
        }
        _ => key,
    }
}

/// The keyboard twin of the dialogs' move and resize (`dialog_kit::frame`) and
/// the `Ctrl+N` badges of every framed dialog and popup that offers none of
/// its own: `Ctrl+N` shows a badge on each control (`frame::top_badges`), the
/// key after it presses that control (a left click on it), `m` starts the
/// arrange mode and anything else cancels. `Alt+G` (`palette.arrange`)
/// arranges the dialog in front directly, on every one of them.
fn dialog_frame_key(cx: &mut CommandCtx<'_>, env: &KeyEnv<'_>, key: KeyEvent) -> Option<Flow> {
    use crate::chrome::NavigationAction;
    use crate::dialog_kit::frame;
    if frame::on_key(key) {
        return Some(Flow::Handled);
    }
    if frame::any_live() && env.km.is(Bind::PaletteArrange, &key) && frame::arrange_top() {
        *cx.last_message = Some(gitpoulpi_i18n::msg::dialog_frame::ARRANGING.get().into());
        return Some(Flow::Handled);
    }
    if frame::armed() {
        frame::disarm();
        match crate::chrome::navigation_key_action_mods(key.code, key.modifiers) {
            NavigationAction::ArrangeDialog => {
                *cx.last_message = Some(gitpoulpi_i18n::msg::dialog_frame::ARRANGING.get().into());
                frame::arrange_top();
            }
            NavigationAction::FocusByBadge(c) => {
                let cell = cx
                    .nav_badge_targets
                    .iter()
                    .find_map(|(badge, target)| match target {
                        FocusTarget::Dialog(col, row) if *badge == c => Some((*col, *row)),
                        _ => None,
                    });
                match cell {
                    Some((column, row)) => frame::inject_click(column, row),
                    None => {
                        *cx.last_message =
                            Some(gitpoulpi_i18n::msg::input::NAVIGATION_CANCELED.get().into())
                    }
                }
            }
            _ => *cx.last_message = Some(gitpoulpi_i18n::msg::input::CANCELED.get().into()),
        }
        return Some(Flow::Handled);
    }
    if !env.km.is(Bind::GlobalNavPrefix, &key) || !frame::any_live() {
        return None;
    }
    // The palette and the pickers have no other use for the key: `Ctrl+N`
    // badges them like any dialog. Their mode is not Normal while they live
    // (the registry still names a closed one until the next paint).
    if frame::top_is_popup() {
        if !matches!(*cx.input_mode, InputMode::Normal) || *cx.show_help {
            frame::arm_prefix();
            return Some(Flow::Handled);
        }
        return None;
    }
    let own_badges = (cx.repo_dialogs.is_open() && !cx.repo_dialogs.nav_targets().is_empty())
        || (crate::activity_log::is_open() && !crate::activity_log::nav_targets().is_empty());
    // Surfaces with a `Ctrl+N` badge prefix of their own keep it: the Radar's
    // review choice over Home, and the commit message form and the rewrite
    // page while they badge their controls (a flag on the form, read in
    // `keys_modes`, where `m` starts the arrange mode too). A dialog the
    // rewrite page opened (a question, purge, the AI dialogs...) badges
    // nothing of its own, so there the frame's badges are `Ctrl+N`.
    let plain_mode = match &*cx.input_mode {
        InputMode::Normal | InputMode::Confirm { .. } | InputMode::Guide(_) => true,
        InputMode::Rewrite(view) => !view.badge_ready(),
        _ => false,
    };
    if plain_mode && !own_badges && !frame::top_is("review_choice") {
        frame::arm_prefix();
        return Some(Flow::Handled);
    }
    None
}

/// Routes one mouse event. The popups and forms that own the mouse come first,
/// then the surfaces over the panes (`mouse_prelude`), then the handler for the
/// kind of event, which resolves what is under the pointer.
pub(in crate::event_loop) fn handle_mouse(
    cx: &mut CommandCtx<'_>,
    env: &KeyEnv<'_>,
    mouse: MouseEvent,
    forced_hit: &mut Option<HitTarget>,
) -> io::Result<Flow> {
    let slots = open_menu::MenuSlots::of(cx);
    cx.tooltip.take_fed();
    cancel_pending_prefix(cx, mouse);
    let mut ordinary = false;
    let flow = handle_mouse_inner(cx, env, mouse, forced_hit, &mut ordinary);
    // The ordinary path set the pointer in `mouse_moved`; every surface that
    // owns the mouse returned before it, and sets it here.
    if matches!(mouse.kind, MouseEventKind::Moved) && !ordinary {
        pointer::owned_surface(cx, mouse.column, mouse.row)?;
    }
    // A carried item (a ref, a header, a tab, a list row, a card...): the
    // closed hand, whichever surface runs the drag.
    pointer::after_mouse(cx, mouse, ordinary)?;
    // A surface that owns the pointer (the Radar, the Workspaces body, a
    // popup...) returns before `mouse_moved` feeds the tooltip rule, which
    // would keep the tooltip of the target the pointer just left. Feed it
    // here: only a plain hint under the pointer keeps one.
    if matches!(mouse.kind, MouseEventKind::Moved) && !cx.tooltip.take_fed() {
        let key = find_hit_target(&*cx.hit_targets, mouse.column, mouse.row)
            .and_then(|t| crate::tooltip::hint_for(&t))
            .map(crate::tooltip::TooltipKey::Hint);
        cx.tooltip
            .pointer_moved(key, (mouse.column, mouse.row), Instant::now());
    }
    slots.keep_only_the_newest(cx);
    flow
}

/// A pending chord prefix (`Ctrl+G`, `Ctrl+N`, and the `Ctrl+N` badges over a
/// framed dialog) is cancelled by a mouse press, as `Esc` does (same reset,
/// same status line). Decision: the press is not swallowed: it cancels the
/// chord and then goes on to the normal mouse handling (a click still selects,
/// opens its menu...). The wheel and the pointer moving alone leave the chord
/// pending, as they do for an open menu. The hint lives in the footer and has no clickable entry.
fn cancel_pending_prefix(cx: &mut CommandCtx<'_>, mouse: MouseEvent) {
    if !matches!(mouse.kind, MouseEventKind::Down(_)) {
        return;
    }
    let message = match &*cx.input_mode {
        InputMode::Leader => None,
        InputMode::Navigation => Some(gitpoulpi_i18n::msg::input::NAVIGATION_CANCELED.get()),
        _ if crate::dialog_kit::frame::armed() => Some(gitpoulpi_i18n::msg::input::CANCELED.get()),
        _ => return,
    };
    if matches!(*cx.input_mode, InputMode::Leader | InputMode::Navigation) {
        *cx.input_mode = InputMode::Normal;
    } else {
        crate::dialog_kit::frame::disarm();
    }
    if let Some(message) = message {
        *cx.last_message = Some(message.into());
    }
}

fn handle_mouse_inner(
    cx: &mut CommandCtx<'_>,
    env: &KeyEnv<'_>,
    mouse: MouseEvent,
    forced_hit: &mut Option<HitTarget>,
    ordinary: &mut bool,
) -> io::Result<Flow> {
    // A framed dialog's move / resize gesture (title or border press, the
    // drag, its release, wherever the pointer is) is the frame's alone.
    if crate::dialog_kit::frame::on_mouse(mouse) == crate::dialog_kit::frame::FrameMouse::Consumed {
        *cx.hovered_target = None;
        return Ok(Flow::Handled);
    }
    // A popup menu over a status-bar control (the Activity button, the jobs
    // indicator) or the version chip is above it: the control must not see
    // the event (`popup_row_at`).
    let over_popup = mouse_prelude::popup_row_at(cx, mouse.column, mouse.row);
    // The Activity Log window, the status line's error and the status bar's
    // Activity button come before anything else; nothing behind them hovers.
    let activity = if over_popup {
        crate::activity_log::Routed::Pass
    } else {
        crate::activity_log::route_mouse(mouse)
    };
    if let crate::activity_log::Routed::Consumed(command) = activity {
        *cx.hovered_target = None;
        if let Some(command) = command {
            apply_card_command(cx, command);
        }
        return Ok(Flow::Handled);
    }
    // The jobs panel, and the status bar's jobs indicator (its label opens
    // the panel, its [x] cancels).
    if !over_popup && crate::jobs_ui::route_mouse(mouse) {
        *cx.hovered_target = None;
        apply_jobs_goto(cx);
        return Ok(Flow::Handled);
    }
    // A tall context menu's scrollbar and wheel (the popup floats over all).
    if crate::context_menu::on_mouse(mouse) {
        *cx.hovered_target = None;
        return Ok(Flow::Handled);
    }
    // The update panel is modal: it takes every mouse event while open.
    if let Some(event) = crate::updates::panel::route_mouse(mouse) {
        *cx.hovered_target = None;
        apply_update_panel(cx, event);
        return Ok(Flow::Handled);
    }
    // The version chip in the title bar: the update panel when a release is
    // announced, else the Release notes tab.
    // Settings covers the status bar: its stale chip rect must not take a click.
    if !over_popup
        && crate::updates::chip::route_mouse(mouse)
        && matches!(*cx.input_mode, InputMode::Normal)
        && cx.preferences.is_none()
    {
        *cx.hovered_target = None;
        if crate::updates::chip::opens_panel() {
            crate::updates::panel::open();
        } else {
            apply_update_panel(cx, crate::updates::panel::Event::ReleaseNotes);
        }
        return Ok(Flow::Handled);
    }
    // The name box's buttons and cross; a press anywhere else falls through.
    if matches!(&*cx.input_mode, InputMode::InlineName { .. }) {
        if let Some(flow) = mouse_modes::ref_name_box(cx, env, mouse) {
            return flow;
        }
    }
    match &*cx.input_mode {
        InputMode::EditingCommitMessage(_) => {
            return mouse_modes::editing_commit_message(cx, mouse)
        }
        InputMode::Guide(_) => return mouse_modes::guide(cx, mouse),
        InputMode::Prompt(_) => return prompt_host::mouse(cx, mouse),
        InputMode::ComposeCommits(_) => return mouse_modes::composer_review(cx, mouse),
        InputMode::SplitCommit(_) => return mouse_modes::split_commit(cx, mouse),
        InputMode::Rewrite(_) => return mouse_modes::rewrite(cx, mouse),
        InputMode::InteractiveRebase(_) => return mouse_modes::interactive_rebase(cx, mouse),
        _ => {}
    }
    if let Some(flow) = commit_text_mouse(cx, mouse) {
        return Ok(flow);
    }
    let Some(g) = mouse_prelude::prelude(cx, mouse)? else {
        return Ok(Flow::Handled);
    };
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => mouse_left::handle(cx, &g, mouse, forced_hit),
        MouseEventKind::Down(MouseButton::Right) => mouse_right::handle(cx, env, &g, mouse),
        MouseEventKind::Drag(MouseButton::Left) => mouse_drag::drag(cx, &g, mouse),
        MouseEventKind::Up(MouseButton::Left) => mouse_drag::up(cx, &g, mouse),
        MouseEventKind::ScrollLeft
        | MouseEventKind::ScrollRight
        | MouseEventKind::ScrollUp
        | MouseEventKind::ScrollDown => mouse_scroll::handle(cx, &g, mouse),
        MouseEventKind::Moved => {
            *ordinary = true;
            mouse_moved::handle(cx, &g, mouse)
        }
        _ => Ok(Flow::Continue),
    }
}

/// A drag over the commit message block selects its text; a press that does
/// not grow into one stays the click it was (the double-click that amends,
/// a reference link). `None`: not the message's, the event goes on.
fn commit_text_mouse(cx: &mut CommandCtx<'_>, mouse: MouseEvent) -> Option<Flow> {
    if *cx.right_panel != RightPanel::CommitDetail
        || cx.commit_message_area.height == 0
        || !matches!(*cx.input_mode, InputMode::Normal)
        || cx.repo_dialogs.is_open()
    {
        return None;
    }
    let (col, row) = (mouse.column, mouse.row);
    match mouse.kind {
        MouseEventKind::Drag(MouseButton::Left) => {
            cx.commit_text.drag(col, row).then_some(Flow::Handled)
        }
        MouseEventKind::Up(MouseButton::Left) => cx.commit_text.release().then_some(Flow::Handled),
        MouseEventKind::Down(MouseButton::Left) => {
            let on_link = matches!(
                find_hit_target(&*cx.hit_targets, col, row),
                Some(HitTarget::CommitReference(_) | HitTarget::CompareCard(_))
            );
            if on_link {
                cx.commit_text.clear();
            } else {
                cx.commit_text.press(col, row);
            }
            None
        }
        _ => None,
    }
}
