//! The application shell: startup, the main window and its actions.

mod actions;
mod chrome;
mod fetch_policy;
mod live;
pub mod tabs;
mod toolbar;
pub use toolbar::tip_box_width;
pub(crate) use toolbar::tip_text_width as toolbar_text_width;
mod workspace;

use gitpoulpi_config::ConfigPaths;
use gpui_kit::component::TitleBar;
use gpui_kit::{point, px, size, App, AppContext as _, Bounds, WindowBounds, WindowOptions};

pub use crate::commands::status::Notice;
pub(crate) use actions::workspace as workspace_of;
pub use actions::{
    preview_lane_theme, preview_language, preview_theme, restore_lane_theme, restore_language,
    restore_theme, set_lane_theme, set_language, set_theme,
};
pub use chrome::{palette_tooltip, version_label};
pub use tabs::{Launch, Shell};
pub use workspace::agent::DiffWant;
pub use workspace::group_strip;
pub use workspace::views::View;
pub use workspace::{
    badge_text, banner_text, banner_texts, BannerButton, SidePane, TabMarks, TabNote, Workspace,
    PANE_STEP,
};

use crate::commands;
use crate::daemon::Shared;
pub use crate::prefs::Overrides;
use crate::prefs::PrefsStore;
use crate::{fonts, panels};

/// Application id the window manager groups the windows under.
pub const APP_ID: &str = "gitpoulpi-desktop";

/// Registers fonts, settings, theme, language, shortcuts and action handlers. `paths` is the config
/// folder (`desktop.toml`, `config.toml`; `None` keeps the settings in memory). Call once, before the
/// first window.
pub fn init(cx: &mut App, paths: Option<ConfigPaths>, overrides: &Overrides) -> anyhow::Result<()> {
    crate::process_lock::shared();
    // First: the toolkit asks for the system's interface font as it starts, and panics when neither that
    // font nor one of its known stand-ins (the bundled Adwaita Sans is one) is there.
    fonts::register(cx)?;
    gpui_kit::init(cx);
    cx.set_global(PrefsStore::open(paths, overrides.clone()));
    crate::cjk_font::init(cx);
    crate::cjk_font::open(cx);
    let issues = PrefsStore::install(cx);
    crate::settings::values::refresh(PrefsStore::get(cx));

    crate::paste::install(cx);
    // A rejected token or an unreachable host read by the hosting layer: remembered by its words, so its
    // Activity entry offers the right remedy (the terminal UI installs the same hook).
    gitpoulpi_link::hosting_task::install_failure_kind_hook(crate::problem::remember_kind);
    actions::init(cx);
    commands::keys::install(&issues, cx);
    panels::log::init(cx);
    panels::right::new_file::init(cx);
    panels::right::init_commit_filter(cx);
    panels::commit_column::init(cx);
    panels::refs::init(cx);
    panels::hosting::init(cx);
    panels::item::init(cx);
    panels::review::init(cx);
    panels::board::init(cx);
    #[cfg(feature = "ai")]
    crate::ai::sent_view::init(cx);
    crate::dialogs::init(cx);
    crate::form_dialog::init(cx);
    crate::push_plan::init(cx);
    crate::folder_picker::init(cx);
    crate::history::split::init(cx);
    panels::file_views::insight::init(cx);
    #[cfg(feature = "history-rewrite")]
    crate::history::rewrite::init(cx);
    crate::clone_view::init(cx);
    panels::diff::init(cx);
    panels::activity::init(cx);
    crate::updates::init(cx);
    PrefsStore::watch(cx);
    Ok(())
}

/// The smallest the main window may be made. Below the remembered size's own minimum
/// (`WindowPrefs::min`, the size a new window opens at): a window tiled beside another on a laptop screen
/// is narrower, and the layout degrades for it like the terminal UI's in a small terminal (`narrow`).
pub const WINDOW_MIN: (f32, f32) = (560.0, 400.0);

/// Options of the main window: the remembered size, centred, with the app's own title bar.
pub fn window_options(cx: &App) -> WindowOptions {
    let saved = PrefsStore::get(cx).window();
    let (min_w, min_h) = WINDOW_MIN;
    let bounds = match saved.position {
        Some((x, y)) => Bounds::new(point(px(x), px(y)), size(px(saved.width), px(saved.height))),
        None => Bounds::centered(None, size(px(saved.width), px(saved.height)), cx),
    };
    WindowOptions {
        window_bounds: Some(if saved.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        }),
        window_min_size: Some(size(px(min_w), px(min_h))),
        app_id: Some(APP_ID.into()),
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui_kit::WindowDecorations::Client),
        ..TitleBar::window_options()
    }
}

/// Opens the main window on a running daemon link: its repository is the first tab. Returns the window's
/// handle and that tab's workspace (the window's root view is the [`Shell`]).
pub fn open_main_window(
    backend: Shared,
    cx: &mut App,
) -> anyhow::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>)> {
    let session = backend.session().to_string();
    let (handle, shell) = open_shell(cx, session, move |shell, window, cx| {
        shell.add_backend(backend, window, cx);
    })?;
    let ws = shell
        .read(cx)
        .active_workspace()
        .ok_or_else(|| anyhow::anyhow!("the window opened without a repository tab"))?;
    Ok((handle, ws))
}

/// Opens the main window the way a start does: the session's remembered tabs, the tab the start settings
/// choose (`general.startup_tab_*`, `general.remember_tabs`), the Home when there is none.
pub fn open_launch_window(
    launch: &Launch,
    cx: &mut App,
) -> anyhow::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<Shell>)> {
    let paths = PrefsStore::get(cx).paths().cloned();
    let general = PrefsStore::get(cx).common().general.clone();
    let plan = tabs::startup::plan(paths, &general, launch);
    let session = plan.session.clone();
    // The repository the window opens on is read while the window is being built (`daemon::prestart`).
    if let Some(start) = &plan.start {
        crate::daemon::prestart(&session, start);
    }
    open_shell(cx, session, move |shell, window, cx| {
        shell.restore(plan.tabs, plan.start, window, cx);
    })
}

/// What `main` runs at startup: opens the main window, once. A start never opens a second window in a
/// process that already has one (the window comes forward instead): the application has exactly one
/// window-opening path ([`open_launch_window`]) and this is its only guarded caller.
pub fn start(
    launch: &Launch,
    cx: &mut App,
) -> anyhow::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<Shell>)> {
    if let (Some(shell), Some(window)) = (tabs::shell_of(cx), cx.windows().first().copied()) {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        cx.activate(true);
        return Ok((window, shell));
    }
    open_launch_window(launch, cx)
}

fn open_shell(
    cx: &mut App,
    session: String,
    fill: impl FnOnce(&mut Shell, &mut gpui_kit::Window, &mut gpui_kit::Context<Shell>) + 'static,
) -> anyhow::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<Shell>)> {
    let store =
        tabs::store::SessionStore::new(PrefsStore::get(cx).paths().cloned(), session.clone());
    crate::folder_picker::install_session(store.clone());
    crate::open_trace::mark(crate::open_trace::Mark::WindowOpening);
    let opened = gpui_kit::open_window(window_options(cx), cx, move |window, cx| {
        crate::open_trace::mark(crate::open_trace::Mark::WindowBuilding);
        window.set_window_title("GitPoulpi");
        // A `system` theme is GitPoulpi Dark or Light as the desktop's appearance is, and follows it live.
        PrefsStore::set_system_dark(cx, crate::theme::is_dark(window.appearance()));
        cx.new(|cx| {
            cx.observe_window_appearance(window, |_, window, cx| {
                PrefsStore::set_system_dark(cx, crate::theme::is_dark(window.appearance()));
            })
            .detach();
            let mut shell = Shell::new(session, store, window, cx);
            shell.start_agent(window, cx);
            fill(&mut shell, window, cx);
            shell.watch_external_tabs(window, cx);
            shell
        })
    })?;
    crate::open_trace::mark(crate::open_trace::Mark::WindowCreated);
    cx.activate(true);
    Ok(opened)
}
