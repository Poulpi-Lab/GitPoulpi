//! The window's chrome around the panes: title bar, tab row, toolbar row and status line.

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex, Icon, Sizable as _, TitleBar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, img, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::actions::RunCommand;
use super::workspace::Workspace;
use crate::commands;
use crate::commands::status::{self, Notice};
use crate::prefs::PrefsStore;
use crate::theme::Skin;
use gitpoulpi_app::keymap::Action;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The side of the status line its line is on: under it at the top of the window, over it at the
/// bottom.
fn status_side(top: bool) -> crate::util::focus_mark::Side {
    if top {
        crate::util::focus_mark::Side::Bottom
    } else {
        crate::util::focus_mark::Side::Top
    }
}

/// The jobs indicator's redraw cadence while a job runs (the terminal UI's `jobs_ui::SPIN`).
const JOBS_SPIN: std::time::Duration = std::time::Duration::from_millis(100);

/// The jobs indicator's spinner time base: since the first frame that asked (the terminal UI's).
fn spin_since() -> std::time::Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed()
}

/// Where the title bar's "Open in" button was last painted: the list hangs under it, as the terminal UI's
/// popup does (`open_in_bar::set_anchor`).
pub struct OpenInAnchor(pub gpui_kit::Bounds<gpui_kit::Pixels>);

impl gpui_kit::Global for OpenInAnchor {}

/// The short hash of a development build (`build.rs`; empty for a release build and without the checkout).
const GIT_HASH: &str = match option_env!("GITPOULPI_GIT_HASH") {
    Some(hash) => hash,
    None => "",
};

/// The version chip's text: `v1.3.0`, and `v1.3.0 (abc1234)` for a development build (the terminal UI's).
pub fn version_label() -> String {
    if GIT_HASH.is_empty() {
        format!("v{VERSION}")
    } else {
        format!("v{VERSION} ({GIT_HASH})")
    }
}

/// How far under the logo's top the About flag hangs: below the title bar, on the tab row.
const FLAG_TOP: f32 = 26.0;

/// The About key's flag under the logo while the navigation prefix waits, when the key is one plain
/// character (the terminal UI's rule).
fn about_flag(cx: &gpui_kit::App) -> Option<gpui_kit::Div> {
    if !crate::commands::keys::nav_pending(cx) {
        return None;
    }
    let key =
        gitpoulpi_app::keymap::current().shown_key(gitpoulpi_app::keymap::Action::NavOpenAbout);
    let mut chars = key.chars();
    let (c, None) = (chars.next()?, chars.next()) else {
        return None;
    };
    let skin = cx.global::<Skin>().clone();
    // Just under the title bar, on the tab row (the terminal UI's row 1 under the logo). Deferred: the bar
    // clips what it holds, and the flag hangs below it.
    Some(
        div()
            .absolute()
            .top(zpx(FLAG_TOP))
            .left(gpui_kit::px(0.))
            .child(
                gpui_kit::deferred(div().child(crate::commands::nav_badges::chip(c, &skin)))
                    .with_priority(1),
            ),
    )
}

/// The title bar: the logo, the app's name and version, the open tab's repository path with its "Open in"
/// menu, the global search button and the settings menu. `path` is empty on a tab with no repository (Home,
/// Radar, Workspaces, Release notes): the bar names that `section` in its place, after the same `--`.
pub(super) fn title_bar(
    path: String,
    section: &str,
    window: &gpui_kit::Window,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let labels = labels_fit(&path, section, window, cx);
    let skin = cx.global::<Skin>();
    // The smooth octopus in the installation's colorway (the one About saves), as the shortcut icons wear it,
    // rasterised at exactly the pixels it covers (a picture the toolkit scales down comes out jagged).
    let logo_px = zpx(crate::poulpi_paint::TITLE_SIZE);
    let (slug, logo) = crate::poulpi_paint::title_icon(
        &crate::settings::installation_page::logo_color(cx),
        (logo_px.as_f32() * window.scale_factor()).round() as u32,
    );
    // Every control of the title bar lights up in the toolbar buttons' hover fill: the theme's plain `hover`
    // is almost the title bar's own colour (the bar wears the toolbar's background).
    let (text, muted, hover) = (skin.text, skin.muted, skin.tb_bg_hover);
    let on_home = path.is_empty();
    // The open tab's folder, then ` - Open in` only when the whole path leaves room for it, as the terminal
    // UI's header: the two sit in a one-line box that wraps, so the button goes to a second, clipped line
    // as soon as it does not fit, and the path alone is then cut at the box's end.
    let row_h = zpx(24.0);
    let path_and_open_in = h_flex()
        .debug_selector(|| "title-path-row".into())
        .flex_1()
        .min_w_0()
        .h(row_h)
        .flex_wrap()
        .overflow_hidden()
        .child(
            div()
                .debug_selector(|| "title-path".into())
                .h(row_h)
                .flex()
                .items_center()
                .min_w_0()
                .flex_shrink(1.0)
                .text_color(text)
                .child({
                    // The place names itself for tests: `title-place:` and what it says.
                    let place = if on_home { section.to_string() } else { path };
                    let probe = format!("title-place:{place}");
                    div()
                        .debug_selector(move || probe.clone())
                        .min_w_0()
                        .truncate()
                        .child(place)
                }),
        )
        .when(!on_home, |d| {
            d.child(
                h_flex()
                    .flex_none()
                    .h(row_h)
                    .items_center()
                    .gap(zpx(8.0))
                    .pl(zpx(8.0))
                    .child(div().text_color(muted).child("-"))
                    .child(open_in_button(cx)),
            )
        });
    let left = h_flex()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .items_center()
        .gap(zpx(8.0))
        .child(crate::util::grab::caption_probe())
        // The octopus alone opens About, as the terminal UI's does; the name beside it is plain text.
        .child(
            div()
                .id("title-about")
                .debug_selector(|| "title-about".into())
                .rounded(zpx(3.0))
                .p(zpx(2.0))
                // Out of the window's drag area, as every control of the title bar (`title_button`).
                .occlude()
                .point_hover()
                .hover(move |d| d.bg(hover))
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .on_click(|_, window, cx| crate::info::open_about(window, cx))
                .tooltip(|window, cx| {
                    crate::util::tip::guard(
                        gpui_kit::component::tooltip::Tooltip::new(
                            msg::about::TOOLTIP.get().to_string(),
                        )
                        .build(window, cx),
                        window,
                        cx,
                    )
                })
                .child(
                    div()
                        .relative()
                        .child(
                            div()
                                .debug_selector(move || format!("title-logo-{slug}"))
                                .child(img(logo.clone()).w(logo_px).h(logo_px)),
                        )
                        // The flag under the octopus while Ctrl+N waits: `Ctrl+N a` opens About
                        // (a fixed, rebindable key, so not one of the focus badges).
                        .children(about_flag(cx)),
                ),
        )
        .child(
            div()
                .debug_selector(|| "title-name".into())
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(text)
                .child("GitPoulpi"),
        )
        // The version chip: the update panel when a release is announced, else the Release notes.
        .child(crate::updates::chip::element(cx))
        // The terminal UI's header: `GitPoulpi v1.3.0 (abc1234) -- <path>`, then ` - Open in`.
        .child(div().text_color(muted).child("--"))
        .child(path_and_open_in);
    // The left part lies out of the flow, in a box that takes what Global search and the gear leave: its
    // words never make the bar wider than the window (they are cut at the box's end instead).
    TitleBar::new()
        .child(crate::util::tip::press_tracker())
        .child(
            div()
                .debug_selector(|| "title-left".into())
                .flex_1()
                .min_w_0()
                .h_full()
                .relative()
                .child(left),
        )
        .child(
            h_flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(zpx(4.0))
                .px(zpx(6.0))
                .h_full()
                .relative()
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(crate::util::grab::caption_probe())
                .children(controls_layer(window, cx, hover, text))
                .child(
                    // The command palette (`Ctrl+P`), left of Global search and drawn as it is.
                    div()
                        .id("title-palette-tip")
                        .debug_selector(|| "title-palette".into())
                        .tooltip(crate::util::tip::text(palette_tooltip()))
                        .child(
                            title_button("palette-button", AssetIcon::Command, hover, text)
                                .when(labels, |d| {
                                    d.child(
                                        div()
                                            .debug_selector(|| "palette-button-label".into())
                                            .child(msg::tab_bar::PALETTE.get()),
                                    )
                                })
                                .on_click(|_, window, cx| {
                                    commands::run_id_later("global.palette", window, cx)
                                }),
                        ),
                )
                .child(
                    div()
                        .id("title-search-tip")
                        .debug_selector(|| "title-search".into())
                        .tooltip(crate::util::tip::text(with_key(
                            msg::tooltip::GLOBAL_SEARCH.get(),
                            Action::GlobalWorkspaceSearch,
                        )))
                        .child(
                            title_button("global-search", AssetIcon::Search, hover, text)
                                .when(labels, |d| d.child(msg::tab_bar::SEARCH.get()))
                                // The workspace search (`Ctrl+Alt+F`), as in the terminal UI; the command palette
                                // is `Ctrl+P`.
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(RunCommand("global.workspace_search".into())),
                                        cx,
                                    )
                                }),
                        ),
                )
                .child(
                    // The gear opens Settings directly (`Ctrl+,`), the terminal UI's gear.
                    div()
                        .id("title-gear-tip")
                        .debug_selector(|| "title-gear".into())
                        .tooltip(crate::util::tip::text(with_key(
                            msg::toolbar::SETTINGS_TIP.get(),
                            Action::GlobalSettings,
                        )))
                        .child(
                            title_button("gear", AssetIcon::Settings, hover, text).on_click(
                                |_, window, cx| {
                                    window.dispatch_action(
                                        Box::new(RunCommand("global.settings".into())),
                                        cx,
                                    )
                                },
                            ),
                        ),
                ),
        )
}

/// The width of `text` in the window's text, in pixels.
fn text_width(window: &gpui_kit::Window, text: &str) -> f32 {
    let style = window.text_style();
    let run = gpui_kit::TextRun {
        len: text.len(),
        font: style.font(),
        color: gpui_kit::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(
            text.to_string().into(),
            style.font_size.to_pixels(window.rem_size()),
            &[run],
            None,
        )
        .width
        .as_f32()
}

/// Whether "Palette" and "Global search" keep their words: the terminal UI's search button gives way first,
/// to the icon alone, once the title (logo, name, version, the path and "- Open in") leaves no room for its
/// words before the gear (`render_search_button`); the Palette button gives way with it.
fn labels_fit(path: &str, section: &str, window: &gpui_kit::Window, cx: &gpui_kit::App) -> bool {
    let gap = zpx(8.0).as_f32();
    let on_home = path.is_empty();
    let path = if on_home { section } else { path };
    let open_in = if on_home {
        0.0
    } else {
        gap + text_width(window, "-")
            + gap
            + text_width(window, msg::open_in_bar::BUTTON.get())
            + zpx(28.0).as_f32()
    };
    let title = zpx(10.0 + 18.0).as_f32()
        + gap
        + text_width(window, "GitPoulpi")
        + gap
        + text_width(window, &version_label())
        + zpx(8.0).as_f32()
        + gap
        + text_width(window, "--")
        + gap
        + text_width(window, path)
        + open_in;
    // The gear, then the two buttons with their words, and the bar's padding.
    let button = zpx(4.0 + 16.0 + 14.0 + 6.0).as_f32();
    let right = zpx(6.0 + 4.0 + 30.0 + 6.0).as_f32()
        + button
        + text_width(window, msg::tab_bar::SEARCH.get())
        + button
        + text_width(window, msg::tab_bar::PALETTE.get());
    // The window's own controls at the bar's end.
    let controls = window_controls(window, cx).len() as f32 * CONTROL_W.as_f32();
    title + right + controls <= window.viewport_size().width.as_f32()
}

/// The width of one of the window's own controls (the toolkit's: one title bar height, not zoomed).
const CONTROL_W: gpui_kit::Pixels = gpui_kit::component::TITLE_BAR_HEIGHT;

/// The window controls the toolkit's title bar draws at its right end, in order: minimize, maximize and close
/// on Windows; on Linux the desktop's layout (those the window manager supports) while the window draws its
/// own frame; none on macOS (the traffic lights) or when the system draws the frame. Its left-end controls
/// (a Linux layout that puts them there) get no layer.
fn window_controls(window: &gpui_kit::Window, cx: &gpui_kit::App) -> Vec<gpui_kit::WindowButton> {
    use gpui_kit::WindowButton;
    let _ = (window, cx);
    #[cfg(target_os = "windows")]
    {
        vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ]
    }
    #[cfg(target_os = "linux")]
    {
        if !matches!(
            window.window_decorations(),
            gpui_kit::Decorations::Client { .. }
        ) {
            return Vec::new();
        }
        let supported = window.window_controls();
        cx.button_layout()
            .unwrap_or_else(gpui_kit::WindowButtonLayout::linux_default)
            .right
            .into_iter()
            .flatten()
            .filter(|b| match b {
                WindowButton::Minimize => supported.minimize,
                WindowButton::Maximize => supported.maximize,
                WindowButton::Close => true,
            })
            .collect()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Vec::<WindowButton>::new()
    }
}

/// A layer over the toolkit's window controls, which light up in the theme's faint `hover` and ask for the
/// arrow: minimize and maximize light up in the title bar's hover fill, as its other buttons, and all three
/// show the pointing hand (close keeps the toolkit's red). Drawn after the controls (deferred, under the
/// dialogs), it takes no press: the control under it still answers the system (on Windows the press is the
/// system's minimize, maximize or close, with the maximize button's snap layouts) and its click.
fn controls_layer(
    window: &gpui_kit::Window,
    cx: &gpui_kit::App,
    hover: gpui_kit::Hsla,
    text: gpui_kit::Hsla,
) -> Option<gpui_kit::AnyElement> {
    use gpui_kit::component::{IconName, Sizable as _};
    use gpui_kit::WindowButton;
    let buttons = window_controls(window, cx);
    if buttons.is_empty() {
        return None;
    }
    let maximized = window.is_maximized();
    let transparent = gpui_kit::hsla(0., 0., 0., 0.);
    let cells = buttons.into_iter().map(move |b| {
        let (id, icon): (&'static str, Option<IconName>) = match b {
            WindowButton::Minimize => ("title-minimize", Some(IconName::WindowMinimize)),
            WindowButton::Maximize if maximized => {
                ("title-maximize", Some(IconName::WindowRestore))
            }
            WindowButton::Maximize => ("title-maximize", Some(IconName::WindowMaximize)),
            // Close keeps the toolkit's red: the hand only.
            WindowButton::Close => ("title-close", None),
        };
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(CONTROL_W)
            .h_full()
            .point_hover()
            .when_some(icon, |d, icon| {
                // Unlit, the toolkit's control shows through; lit, this one covers it, icon included.
                d.text_color(transparent)
                    .hover(move |d| d.bg(hover).text_color(text))
                    .child(gpui_kit::component::Icon::new(icon).small())
            })
    });
    Some(
        gpui_kit::deferred(
            h_flex()
                .absolute()
                .top_0()
                .bottom_0()
                .left(gpui_kit::relative(1.0))
                .children(cells),
        )
        .with_priority(1)
        .into_any_element(),
    )
}

/// A button of the title bar's right end (Palette, Global search, the gear): an icon, then the caller's
/// words if any, with the pointing hand every other button of the window shows.
fn title_button(
    id: &'static str,
    icon: AssetIcon,
    hover: gpui_kit::Hsla,
    text: gpui_kit::Hsla,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .debug_selector(move || id.to_string())
        .h(zpx(24.0))
        .px(zpx(8.0))
        .gap(zpx(6.0))
        .items_center()
        .rounded(zpx(4.0))
        .text_sm()
        .text_color(text)
        // The title bar under the button is the window's drag area: on Windows the system answers "the
        // caption" there, which shows its own arrow (not our hand) and takes the press for a window move.
        // Covering it (`occlude`) gives the button its pointer and its click, as the "Open in" button.
        .occlude()
        .point_hover()
        .hover(move |d| d.bg(hover))
        .child(Icon::new(icon).size(zpx(14.0)).text_color(text))
}

/// The title bar's "Open in" combobox (the terminal UI's): the entries of `ui.open_in` (the default
/// marked, "Configure..." last) for the open tab's folder, the same list `Alt+O` opens.
fn open_in_button(cx: &gpui_kit::App) -> gpui_kit::Div {
    let skin = cx.global::<Skin>().clone();
    div()
        .relative()
        .debug_selector(|| "title-open-in".into())
        .child(
            gpui_kit::canvas(
                |bounds, window, cx| {
                    // The popup hangs under this button (the terminal UI's anchor); while the button is
                    // pushed out of the title bar for room, from the bar's right end instead.
                    let shown = window.content_mask().bounds.intersects(&bounds);
                    let now = cx.try_global::<OpenInAnchor>().map(|a| a.0);
                    if !shown {
                        if now.is_some() {
                            cx.remove_global::<OpenInAnchor>();
                        }
                    } else if now != Some(bounds) {
                        cx.set_global(OpenInAnchor(bounds));
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .id("open-in-tip")
                .relative()
                .tooltip(crate::util::tip::text(open_in_tip(cx)))
                // The bar under the button is the window's drag area: on Windows a press there is the
                // system's caption, whose move loop swallows the release (the click never came). Taking the
                // button out of the drag area (`occlude`) and keeping the press from the bar (as the gear's
                // group does) makes every press a click.
                .occlude()
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                // A press while the list is open closes it (its click away) and is spent there, as the
                // terminal UI's modal popup: the release must not open it again.
                .capture_any_mouse_down(|_, _, cx| {
                    let open = super::tabs::shell_of(cx)
                        .is_some_and(|s| s.read(cx).open_in_combo().is_some());
                    cx.set_global(OpenInPressClosed(open));
                })
                .child(
                    Button::new("open-in")
                        // Flat at rest, lit in the title bar's hover fill as its other buttons (the
                        // toolkit's ghost hover is the theme's faint `hover`).
                        .custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(skin.text)
                                .hover(skin.tb_bg_hover)
                                .active(skin.tb_bg_hover),
                        )
                        .small()
                        .label(format!("{} \u{25BE}", msg::open_in_bar::BUTTON.get()))
                        .on_click(|_, window, cx| {
                            let spent = cx.try_global::<OpenInPressClosed>().is_some_and(|p| p.0);
                            cx.set_global(OpenInPressClosed(false));
                            if !spent {
                                window.dispatch_action(
                                    Box::new(RunCommand("palette.tab_open_in".into())),
                                    cx,
                                )
                            }
                        }),
                )
                // The pointing hand over the whole button (the toolkit's ghost button asks for the arrow),
                // as the terminal UI's combobox fields: a layer over it that takes no press.
                .child(
                    div()
                        .debug_selector(|| "title-open-in-hand".into())
                        .absolute()
                        .inset_0()
                        .point_hover(),
                ),
        )
}

/// The press on the "Open in" button found its list open (the press closed it): the click that follows does
/// not open it again.
struct OpenInPressClosed(bool);

impl gpui_kit::Global for OpenInPressClosed {}

/// A tooltip with the effective binding of its key twin appended (`" (Ctrl+,)"`), the terminal UI's
/// `tooltip::hint_text`.
pub(crate) fn with_key(base: &str, action: Action) -> String {
    format!(
        "{base}{}",
        gitpoulpi_app::keymap::paren(&gitpoulpi_app::keymap::current(), action)
    )
}

/// The tooltip of the title bar's Palette button: what it opens and its shortcut (`Command palette (Ctrl+P)`).
pub fn palette_tooltip() -> String {
    with_key(msg::tooltip::COMMAND_PALETTE.get(), Action::GlobalPalette)
}

/// The tooltip of the title bar's "Open in" button: "Open in <default entry>...", the plain label with no
/// entry (the terminal UI's `open_in_bar::tooltip`).
fn open_in_tip(cx: &gpui_kit::App) -> String {
    let ui = &PrefsStore::get(cx).common().ui;
    let entries = crate::commands::file_ops::tab_open_in_entries(ui);
    let default = crate::commands::file_ops::tab_default_index(ui, &entries);
    let base = match entries.get(default) {
        Some(e) => msg::open_in_bar::tooltip(&e.label),
        None => msg::open_in_bar::BUTTON.get().to_string(),
    };
    with_key(&base, Action::TabOpenInPopup)
}

impl Workspace {
    /// What the status line says: the one message (a command's answer, a pending chord, an action's
    /// result) first, else a running action or job. `true` marks a failure.
    fn activity_text(&self, cx: &Context<Self>) -> Option<(String, bool)> {
        if let Some(Notice { text, error }) = status::notice(cx) {
            // `ui.pr_terminology`: rewritten as it is drawn, as the terminal UI's footer does, so a message
            // said just before the linked host's wording came in follows it.
            return Some((crate::terminology::tr(&text).into_owned(), error));
        }
        let running = self.backend.with_link(|l| {
            l.activity_handle()
                .in_flight_text(std::time::Duration::ZERO)
        });
        if let Some(text) = running {
            return Some((text, false));
        }
        None
    }

    /// The text the status line draws (tests).
    pub fn status_line_text(&self, cx: &Context<Self>) -> Option<String> {
        self.activity_text(cx).map(|(text, _)| text)
    }

    /// The status line's jobs indicator while jobs run, as the terminal UI's `jobs_ui::indicator`: a
    /// spinner, what runs and how far, the time it has run, and a cross that cancels. One job:
    /// `⠋ Push: tool 42% 12s ×`; several: `⠋ Jobs: 3 42% 12s ×` (the oldest one's progress and time, and
    /// the cross cancels the oldest that can be). A click on the text opens the jobs panel. With no job
    /// running it shows the one that just ended, for a moment.
    fn jobs_indicator(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let host = self.backend.host();
        let live = host.live_jobs();
        if live.is_empty() {
            self.jobs_drawn.replace(None);
            return self.ended_job_indicator(cx);
        }
        let spinner = gitpoulpi_link::activity::spinner_frame(spin_since());
        let running = gitpoulpi_link::jobs_wording::running_text(
            &live,
            crate::panels::activity::jobs::label,
        )?;
        let label = format!("{spinner} {running}");
        // The time spent keeps its place when a long label is cut.
        let ran = host
            .job_seen_at(live[0].id)
            .map(|at| gitpoulpi_link::jobs_wording::elapsed_text(at.elapsed()))
            .unwrap_or_default();
        self.jobs_drawn.replace(Some(if ran.is_empty() {
            label.clone()
        } else {
            format!("{label} {ran}")
        }));
        self.tick_jobs_indicator(cx);
        let cancellable = live
            .iter()
            .find(|j| j.is_cancellable())
            .unwrap_or(&live[0])
            .is_cancellable();
        let skin = cx.global::<Skin>();
        let (accent, hover, text, disabled) =
            (skin.accent, skin.button_hover, skin.text, skin.disabled);
        let backend = self.backend.clone();
        Some(
            h_flex()
                .id("status-jobs")
                .debug_selector(|| "status-jobs".into())
                .gap(zpx(6.0))
                .items_center()
                .child(
                    h_flex()
                        .id("status-jobs-label")
                        .debug_selector(|| "status-jobs-label".into())
                        .gap(zpx(6.0))
                        .px(zpx(4.0))
                        .items_center()
                        .text_color(accent)
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .child(div().min_w_0().max_w(zpx(220.0)).truncate().child(label))
                        .when(!ran.is_empty(), |d| d.child(div().flex_none().child(ran)))
                        .on_click(|_, window, cx| {
                            commands::run_id("nav_prefix.jobs", window, cx);
                        }),
                )
                .child(
                    div()
                        .id("status-jobs-cancel")
                        .debug_selector(|| "status-jobs-cancel".into())
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(if cancellable { text } else { disabled })
                        .cursor_pointer()
                        .when(cancellable, |d| d.hover(move |d| d.bg(hover)))
                        .child("\u{00D7}")
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            crate::panels::activity::jobs::cancel_oldest(&backend, cx);
                        }),
                )
                .into_any_element(),
        )
    }

    /// Draws the status line again in a moment while a job runs: the spinner turns and the time ticks
    /// even when the daemon says nothing (the terminal UI's `jobs_ui::SPIN`).
    fn tick_jobs_indicator(&self, cx: &mut Context<Self>) {
        if self.jobs_tick.borrow().is_some() {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(JOBS_SPIN).await;
            let _ = this.update(cx, |ws, cx| {
                ws.jobs_tick.replace(None);
                cx.notify();
            });
        });
        self.jobs_tick.replace(Some(task));
    }

    /// What the jobs indicator last drew while jobs ran (`⠋ Push: tool 12s`), `None` when it drew none.
    pub fn jobs_indicator_text(&self) -> Option<String> {
        self.jobs_drawn.borrow().clone()
    }

    /// A job that just ended, for a moment: `✓ Push: tool`, or `✗ Push: tool (Failed)` in the danger
    /// colour (the terminal UI's `jobs_ui::indicator`); a click opens the jobs panel.
    fn ended_job_indicator(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        use gitpoulpi_ipc::JobState;
        let job = self.backend.host().ended_job()?;
        let skin = cx.global::<Skin>();
        let (glyph, color) = match job.state {
            JobState::Done => ("\u{2713}", skin.success),
            JobState::Canceled => ("\u{2717}", skin.warning),
            _ => ("\u{2717}", skin.danger),
        };
        let tail = match job.state {
            JobState::Done => String::new(),
            state => format!(" ({})", gitpoulpi_link::jobs_wording::state(state)),
        };
        let label = gitpoulpi_link::jobs_wording::label(&job);
        Some(
            div()
                .id("status-job-ended")
                .debug_selector(|| "status-job-ended".into())
                .text_color(color)
                .font_weight(gpui_kit::FontWeight::BOLD)
                .cursor_pointer()
                .child(format!("{glyph} {label}{tail}"))
                .on_click(|_, window, cx| {
                    commands::run_id("nav_prefix.jobs", window, cx);
                })
                .into_any_element(),
        )
    }

    /// The keys of the field that has the keyboard, when it is one the terminal UI names in its footer.
    pub fn mode_hint(&self, window: &gpui_kit::Window, cx: &gpui_kit::App) -> Option<String> {
        if self.log.read(cx).inline_name_focused(window, cx)
            || self.right.read(cx).new_file_focused(window, cx)
            || self.refs.read(cx).rename_focused(window, cx)
        {
            return Some(msg::footer::CONFIRM_HINT.get().trim().to_string());
        }
        if self.log.read(cx).search_focused(window, cx) {
            return Some(msg::footer::search_hint("\u{2193}", "\u{2191}"));
        }
        if self.refs.read(cx).filter_focused(window, cx) {
            return Some(msg::footer::FILTER_REFS_HINT.get().to_string());
        }
        None
    }

    /// The status line, its line lit along the sub-pane with the keyboard beside it (`util::focus_mark`,
    /// by the workspace's painter: the line clips its content).
    pub(super) fn status_line(
        &self,
        top: bool,
        window: &gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        // A pending Ctrl+G / Ctrl+N takes the line over, as in the terminal UI's footer: every key that
        // follows with its short name (the `<badge>` item included), wrapped over as many rows as it needs.
        let cols = (f32::from(window.viewport_size().width) - crate::zoom::scale(20.0))
            / crate::zoom::scale(6.5);
        if let Some(rows) = crate::commands::keys::pending_hint_rows(cols.max(20.0) as usize, cx) {
            let skin = cx.global::<Skin>();
            return div()
                .id("prefix-hint")
                .debug_selector(|| "prefix-hint".into())
                .flex_none()
                .min_h(zpx(24.0))
                .px(zpx(10.0))
                .py(zpx(4.0))
                .when(top, |d| d.border_b_1())
                .when(!top, |d| d.border_t_1())
                .border_color(skin.border)
                .child(crate::util::focus_mark::border_in(
                    status_side(top),
                    "chrome",
                ))
                .text_xs()
                .text_color(skin.text)
                .children(rows.into_iter().map(|row| div().child(row)))
                .into_any_element();
        }
        // A field that takes the keyboard names its keys, and only them (the terminal UI's footer while
        // `InputMode::SearchingLog`, `FilteringRefs` or `InlineName`).
        if let Some(keys) = self.mode_hint(window, cx) {
            let skin = cx.global::<Skin>();
            return h_flex()
                .id("mode-hint")
                .debug_selector(|| "mode-hint".into())
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .items_center()
                .when(top, |d| d.border_b_1())
                .when(!top, |d| d.border_t_1())
                .border_color(skin.border)
                .child(crate::util::focus_mark::border_in(
                    status_side(top),
                    "chrome",
                ))
                .text_xs()
                .text_color(skin.text)
                .whitespace_nowrap()
                .overflow_hidden()
                .child(keys)
                .into_any_element();
        }
        let skin = cx.global::<Skin>();
        let (muted, text, warning, success, border, danger) = (
            skin.muted,
            skin.text,
            skin.warning,
            skin.success,
            skin.border,
            skin.danger,
        );
        let summary = self.summary.as_ref();
        let dirty = summary.map(|s| !s.status.is_empty()).unwrap_or(false);
        let commits = match summary {
            Some(s) => crate::panels::log::commit_count_text(s.loaded, s.total),
            None => String::new(),
        };
        let branch = match summary {
            Some(s) => s
                .branch
                .clone()
                .unwrap_or_else(|| msg::sidebar::DETACHED.get().to_string()),
            None => String::new(),
        };
        let text_color = text;
        let hint = |t: String| div().child(t);
        // The status line is one line: a message that holds several (git's own error, a rejection) is
        // joined.
        let message = self.activity_text(cx).map(|(t, error)| {
            let line: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            (line.join(" "), error)
        });
        let has_message = message.is_some();
        h_flex()
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(10.0))
            .gap(zpx(8.0))
            .items_center()
            .when(top, |d| d.border_b_1())
            .when(!top, |d| d.border_t_1())
            .border_color(border)
            .child(crate::util::focus_mark::border_in(
                status_side(top),
                "chrome",
            ))
            .text_xs()
            .text_color(muted)
            .child(
                // The left part gives way (clipped, never wrapped) so that `Activity` keeps the right end
                // at any width, as the terminal UI's footer does.
                h_flex()
                    .id("status-left")
                    .debug_selector(|| "status-left".into())
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .gap(zpx(8.0))
                    .items_center()
                    .child(
                        Icon::new(AssetIcon::GitBranch)
                            .size(zpx(12.0))
                            .text_color(text),
                    )
                    .child(div().text_color(text).child(branch))
                    .child("\u{2022}")
                    .child(div().child(commits))
                    .child("\u{2022}")
                    .child(
                        div()
                            .text_color(if dirty { warning } else { success })
                            .child(if dirty {
                                msg::footer::DIRTY.get().trim().to_string()
                            } else {
                                msg::footer::CLEAN.get().trim().to_string()
                            }),
                    )
                    .child("\u{2022}")
                    .child(div().child(msg::footer::session(self.backend.session())))
                    .child("\u{2022}")
                    // A message takes the place of the key hints, on one line and in bold; a failure is
                    // in the error colour and a click on it opens the Activity Log (the terminal UI's
                    // footer and `status_error`).
                    .children(message.map(|(line, error)| {
                        div()
                            .id("status-message")
                            .debug_selector(|| "status-message".into())
                            .min_w_0()
                            .truncate()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(if error { danger } else { text_color })
                            .when(error, |d| {
                                d.cursor_pointer().on_click(|_, window, cx| {
                                    commands::run_id("nav_prefix.activity_log", window, cx);
                                })
                            })
                            .child(line)
                    }))
                    .when(!has_message, |d| {
                        d.child(hint(msg::footer::HINT_HELP.get().to_string()))
                            .child(hint(msg::footer::hint_git("Ctrl+G")))
                            .child(hint(msg::footer::hint_nav("Ctrl+N")))
                            .child(hint(msg::footer::hint_commands("Ctrl+P")))
                            .child(hint(msg::footer::hint_menu("Shift+F10/.")))
                            .child(hint(msg::footer::HINT_QUIT.get().to_string()))
                    }),
            )
            // The jobs indicator sits at the right, just before Activity (the terminal UI's
            // `jobs_ui::indicator`): what runs, or a job that just ended.
            .children(
                self.jobs_indicator(cx)
                    .map(|el| div().flex_none().child(el).into_any_element()),
            )
            .child(crate::panels::activity::status_button(
                "status-activity",
                self.backend.host().unread_errors(),
                cx,
            ))
            .into_any_element()
    }
}
