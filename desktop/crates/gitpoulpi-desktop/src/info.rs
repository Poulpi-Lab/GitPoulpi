//! The About window, the terminal UI's (`crates/gitpoulpi-tui/src/about.rs`) in the same layout and with the
//! same texts: the octopus at the left (the installation's colorway, drawn from the shared table,
//! `gitpoulpi_link::logo_colors`, as the smooth animated vector of `poulpi.rs`: the one deliberate
//! difference from the terminal UI's 16x16 sprite), the lines of `gitpoulpi_app::about::rows` beside it (name,
//! tagline, version, the license link, the build's features, the two addresses, the crates and licenses
//! links, the trademark notice), a hint at the bottom and the close cross at the top right.
//!
//! Keys: Esc, Enter and `q` close; `s`, `d` and `i` open the source, the documentation and the license text
//! in the browser; `l` lists the third-party crates (Up / Down / PageUp / PageDown / Home / End move, Enter
//! opens the crate's page, Esc or `l` goes back); `t` reads the licenses and credits (the same keys scroll,
//! Esc or `t` goes back); Space spins the logo onto the next colorway (saved), `c` opens the color list.
//! Mouse: a click on the logo spins it, a right click on it opens the color list, a click on a link follows
//! it, a click outside the window or on the cross closes it. The eyes follow the pointer; now and then
//! the octopus blows bubbles.

use crate::movable::Movable as _;
use crate::zoom::zpx;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gitpoulpi_app::about::{
    crate_lines, features_line, key_target, rows, short_url, split_crate, Look, Target, DOCS_URL,
    LICENSE_URL, REPOSITORY_URL,
};
use gitpoulpi_app::features::Feature;
use gitpoulpi_i18n::msg::about as msg;
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, uniform_list, App, AppContext as _, Bounds, Context, Entity, FocusHandle,
    Focusable, FontWeight, Global, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement as _, Pixels, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, UniformListScrollHandle, WeakEntity,
    Window,
};

use crate::poulpi::{Palette, Poulpi, Scene};
use crate::theme::Skin;

/// The third-party crates this build uses directly: `name version url license` per line
/// (`build_crates.rs`).
const CRATES: &str = include_str!(concat!(env!("OUT_DIR"), "/third_party_crates.txt"));
/// The notices of the desktop frontend (its fonts), which the shared notices do not carry.
const DESKTOP_NOTICES: &str = include_str!("../../../THIRD-PARTY-NOTICES.md");

/// Side of the logo, in logical pixels.
const LOGO: f32 = 128.0;
/// One layer the logo's last paint drew: its colour and opacity.
pub type Painted = ((u8, u8, u8), f32);

/// The time between two frames of the logo's animation.
const FRAME: Duration = Duration::from_millis(16);
/// Rows of the crate list and of the licenses text.
const ROW_H: f32 = 20.0;
const CRATES_ROWS: usize = 14;
const LICENSES_ROWS: usize = 22;

/// The names of the features this build contains, space separated (`-` for none).
pub fn built_features() -> String {
    let flags: Vec<(&str, bool)> = Feature::ALL.iter().map(|f| (f.name(), f.built())).collect();
    features_line(&flags)
}

/// The crate lines of the build.
pub fn crates() -> Vec<&'static str> {
    crate_lines(CRATES).collect()
}

/// The licenses and credits text: the shared notices of every GitPoulpi program, then the desktop's own.
pub fn notice_lines() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = gitpoulpi_core::licenses::THIRD_PARTY.lines().collect();
    out.push("");
    out.extend(DESKTOP_NOTICES.lines());
    out
}

/// What the window shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Facts,
    Crates,
    Licenses,
}

struct OpenAbout(WeakEntity<AboutView>);
impl Global for OpenAbout {}

pub struct AboutView {
    mode: Mode,
    /// The colorway shown (index into `colors::ways()`).
    way: usize,
    /// The animated octopus: spin, pupils, bubbles (`poulpi.rs`).
    poulpi: Poulpi,
    /// When the window opened: the animation's clock, unless a test sets its own.
    origin: Instant,
    clock: Option<f64>,
    /// What the last paint drew: `(colour, opacity)` per layer.
    painted: Rc<RefCell<Vec<Painted>>>,
    /// The open color list: the highlighted row.
    picker: Option<usize>,
    /// What was typed (or pasted) to narrow the color list: a substring of a name, any case.
    filter: String,
    logo: Rc<Cell<Bounds<Pixels>>>,
    crates_sel: usize,
    crates_scroll: UniformListScrollHandle,
    lic_scroll: UniformListScrollHandle,
    lic_top: usize,
    focus: FocusHandle,
    /// The window it was opened in (its keys are its own there, `takes_window_keys`).
    window: Option<gpui_kit::AnyWindowHandle>,
    _anim: Task<()>,
}

impl AboutView {
    fn new(mode: Mode, cx: &mut Context<Self>) -> Self {
        let slug = crate::settings::installation_page::logo_color(cx);
        let way = colors::index_of(&slug);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        let mut poulpi = Poulpi::new(way, 0.0, seed);
        poulpi.frame(0.0, &palette_of);
        // The animation runs while the window is open and ends with it (the task goes with the entity).
        let anim = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(FRAME).await;
            if this.update(cx, |v, cx| v.tick(cx)).is_err() {
                break;
            }
        });
        Self {
            mode,
            way,
            poulpi,
            origin: Instant::now(),
            clock: None,
            painted: Rc::new(RefCell::new(Vec::new())),
            picker: None,
            filter: String::new(),
            logo: Rc::new(Cell::new(Bounds::default())),
            crates_sel: 0,
            crates_scroll: UniformListScrollHandle::new(),
            lic_scroll: UniformListScrollHandle::new(),
            lic_top: 0,
            focus: cx.focus_handle(),
            window: None,
            _anim: anim,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The colorway shown now.
    pub fn way(&self) -> usize {
        self.way
    }

    pub fn spinning(&self) -> bool {
        self.poulpi.spinning()
    }

    /// The colorway on show now: the one of `way`, and during a spin the one the drawing shows (it swaps
    /// at the half).
    pub fn shown_way(&self) -> usize {
        self.poulpi.way()
    }

    /// The animated octopus, for the tests.
    pub fn poulpi(&self) -> &Poulpi {
        &self.poulpi
    }

    /// The `(colour, opacity)` of the layers the last paint drew, back to front.
    pub fn painted(&self) -> Vec<Painted> {
        self.painted.borrow().clone()
    }

    /// The scene the next paint draws.
    pub fn scene(&self) -> Option<Scene> {
        self.poulpi.scene()
    }

    /// Takes the animation's clock (milliseconds since the window opened) from the caller instead of the
    /// system, for the tests; `None` goes back to the system's.
    pub fn set_clock(&mut self, ms: Option<f64>) {
        self.clock = ms;
    }

    fn now_ms(&self) -> f64 {
        self.clock
            .unwrap_or_else(|| self.origin.elapsed().as_secs_f64() * 1000.0)
    }

    /// The pointer at window position `at`, as the octopus's eyes see it: in the drawing's own units.
    pub fn look_at_window(&mut self, at: Option<(f32, f32)>) {
        let b = self.logo.get();
        let (w, h) = (b.size.width.as_f32(), b.size.height.as_f32());
        let (vx, vy, vw, vh) = crate::poulpi::LIVE_VIEW;
        let units = at.filter(|_| w > 0.0 && h > 0.0).map(|(x, y)| {
            (
                (x - b.origin.x.as_f32()) / w * vw + vx,
                (y - b.origin.y.as_f32()) / h * vh + vy,
            )
        });
        self.poulpi.look_at(units);
    }

    /// The row of the open color list that is highlighted.
    pub fn picker(&self) -> Option<usize> {
        self.picker
    }

    /// The search line of the open color list.
    pub fn picker_filter(&self) -> &str {
        &self.filter
    }

    /// The colorways the search keeps, as indexes into `colors::ways()`.
    pub fn shown_ways(&self) -> Vec<usize> {
        let q = self.filter.trim().to_lowercase();
        colors::ways()
            .iter()
            .enumerate()
            .filter(|(_, w)| q.is_empty() || colors::name(&w.slug).to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    /// Whether the list has a search line (the terminal UI's combobox: more than seven rows).
    pub fn picker_searchable(&self) -> bool {
        colors::ways().len() > crate::panels::radar::combo::SEARCH_ABOVE
    }

    /// Text typed or pasted into the list's search line: the highlight goes to the first match.
    pub fn picker_type(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.picker.is_none() || !self.picker_searchable() {
            return;
        }
        self.filter.push_str(text);
        self.picker = self.shown_ways().first().copied().or(self.picker);
        cx.notify();
    }

    /// A paste into the search line (one line, control characters dropped).
    pub fn picker_paste(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = crate::paste::clean(text, crate::paste::Rule::OneLine, 0);
        self.picker_type(&text, cx);
    }

    pub fn crates_sel(&self) -> usize {
        self.crates_sel
    }

    /// The first line of the licenses text on screen.
    pub fn licenses_top(&self) -> usize {
        self.lic_top
    }

    /// Where the pupils are, in the drawing's units.
    pub fn pupils(&self) -> [(f32, f32); 2] {
        self.poulpi.pupils()
    }

    fn go(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.crates_sel = 0;
        self.lic_top = 0;
        cx.notify();
    }

    /// The crates link, the `l` key.
    fn toggle_crates(&mut self, cx: &mut Context<Self>) {
        let next = if self.mode == Mode::Crates {
            Mode::Facts
        } else {
            Mode::Crates
        };
        self.go(next, cx);
    }

    /// The licenses link, the `t` key.
    fn toggle_licenses(&mut self, cx: &mut Context<Self>) {
        let next = if self.mode == Mode::Licenses {
            Mode::Facts
        } else {
            Mode::Licenses
        };
        self.go(next, cx);
    }

    fn follow(&mut self, target: Target, cx: &mut Context<Self>) {
        match target {
            Target::Url(url) => open_link(url, cx),
            Target::Crates => self.toggle_crates(cx),
            Target::Licenses => self.toggle_licenses(cx),
        }
    }

    /// Starts the spin towards the next colorway (no-op while one runs).
    pub fn start_spin(&mut self, cx: &mut Context<Self>) {
        if self.poulpi.spinning() {
            return;
        }
        let to = (self.way + 1) % colors::ways().len();
        let now = self.now_ms();
        self.poulpi.start_spin(now, to);
        cx.notify();
    }

    /// A frame of the animation: pupils, swim, bubbles, the spin; lands (and saves) the colorway when a
    /// spin is over. Only the views that show the octopus redraw.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        let now = self.now_ms();
        let landed = self.poulpi.frame(now, &palette_of);
        if let Some(to) = landed {
            self.way = to;
            self.persist(cx);
        }
        if self.mode != Mode::Licenses || landed.is_some() {
            cx.notify();
        }
    }

    fn persist(&self, cx: &mut Context<Self>) {
        let slug = colors::ways()[self.way].slug.clone();
        let _ = crate::settings::installation_page::write_logo_color(cx, &slug);
        // The title bar's octopus wears the same colorway.
        cx.refresh_windows();
    }

    /// Picks colorway `ix` outright and saves it.
    pub fn choose(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.way = ix.min(colors::ways().len().saturating_sub(1));
        self.poulpi.set_way(self.way);
        self.picker = None;
        self.filter.clear();
        self.persist(cx);
        cx.notify();
    }

    /// The color list; a build with one colorway has nothing to list.
    pub fn open_picker(&mut self, cx: &mut Context<Self>) {
        if colors::ways().len() < 2 {
            return;
        }
        self.picker = Some(self.way);
        self.filter.clear();
        cx.notify();
    }

    fn crates_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = crates().len().saturating_sub(1);
        self.crates_sel = self.crates_sel.saturating_add_signed(delta).min(last);
        self.crates_scroll
            .scroll_to_item(self.crates_sel, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn open_crate(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.crates_sel = ix;
        let list = crates();
        if let Some(line) = list.get(ix) {
            let url = split_crate(line).2;
            if url != "-" {
                open_link(url, cx);
            }
        }
        cx.notify();
    }

    fn licenses_scroll(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = notice_lines().len().saturating_sub(1);
        self.lic_top = self.lic_top.saturating_add_signed(delta).min(last);
        self.lic_scroll
            .scroll_to_item(self.lic_top, ScrollStrategy::Top);
        cx.notify();
    }

    /// Enter, however it arrives (the key, or the kit's Confirm bound to it): the highlighted colour while
    /// the color list is up (the About stays open), the highlighted crate in the crate list, nothing in the
    /// licenses, and from the facts it closes.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sel) = self.picker {
            if self.shown_ways().contains(&sel) {
                self.choose(sel, cx);
            }
            cx.notify();
            return;
        }
        match self.mode {
            Mode::Facts => window.close_dialog(cx),
            Mode::Crates => self.open_crate(self.crates_sel, cx),
            Mode::Licenses => {}
        }
    }

    /// Whether a key typed in `window` is the About's although the keyboard is not inside it: the About is
    /// modal there, as the terminal UI's (`about::on_key` sees every key while it is open), so a focus left
    /// outside it (a click on its body, a refresh behind it) never sends its keys elsewhere or to nobody.
    pub fn takes_window_keys(&self, window: &Window, cx: &App) -> bool {
        self.window == Some(window.window_handle()) && !self.focus.contains_focused(window, cx)
    }

    /// A key of the About (see [`AboutView::takes_window_keys`]): the keyboard comes back to it, then the key
    /// does what it does inside it.
    pub fn take_key(
        &mut self,
        ks: &gpui_kit::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.key(ks, window, cx);
    }

    fn key(&mut self, ks: &gpui_kit::Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_some() && crate::paste::is_paste_key(ks) {
            if let Some(text) = crate::paste::clipboard_text(cx) {
                self.picker_paste(&text, cx);
            }
            cx.stop_propagation();
            return;
        }
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let key = ks.key.as_str();
        if let Some(sel) = self.picker {
            let shown = self.shown_ways();
            let at = shown.iter().position(|i| *i == sel).unwrap_or(0);
            let last = shown.len().saturating_sub(1);
            let go = |to: usize| shown.get(to).copied().or(Some(sel));
            let searchable = self.picker_searchable();
            match key {
                "up" => self.picker = go(at.saturating_sub(1)),
                "down" => self.picker = go((at + 1).min(last)),
                "home" => self.picker = go(0),
                "end" => self.picker = go(last),
                "enter" => self.enter(window, cx),
                "escape" => {
                    self.picker = None;
                    self.filter.clear();
                }
                "backspace" if searchable => {
                    self.filter.pop();
                    self.picker = self.shown_ways().first().copied().or(Some(sel));
                }
                "space" if searchable => self.picker_type(" ", cx),
                _ if searchable => {
                    if let Some(text) = ks
                        .key_char
                        .as_deref()
                        .filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()))
                    {
                        self.picker_type(text, cx);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match self.mode {
            Mode::Licenses => match key {
                "escape" | "t" => self.toggle_licenses(cx),
                "up" | "k" => self.licenses_scroll(-1, cx),
                "down" | "j" => self.licenses_scroll(1, cx),
                "pageup" => self.licenses_scroll(-(LICENSES_ROWS as isize), cx),
                "pagedown" | "space" => self.licenses_scroll(LICENSES_ROWS as isize, cx),
                "home" => self.licenses_scroll(isize::MIN / 2, cx),
                "end" => self.licenses_scroll(isize::MAX / 2, cx),
                "q" => window.close_dialog(cx),
                _ => {}
            },
            Mode::Crates => match key {
                "escape" | "l" => self.toggle_crates(cx),
                "up" | "k" => self.crates_move(-1, cx),
                "down" | "j" => self.crates_move(1, cx),
                "pageup" => self.crates_move(-(CRATES_ROWS as isize), cx),
                "pagedown" => self.crates_move(CRATES_ROWS as isize, cx),
                "home" => self.crates_move(isize::MIN / 2, cx),
                "end" => self.crates_move(isize::MAX / 2, cx),
                "enter" => self.enter(window, cx),
                "q" => window.close_dialog(cx),
                _ => {}
            },
            Mode::Facts => match key {
                "enter" => self.enter(window, cx),
                "escape" | "q" => window.close_dialog(cx),
                "space" => self.start_spin(cx),
                "c" => self.open_picker(cx),
                other => {
                    let mut chars = other.chars();
                    if let (Some(c), None) = (chars.next(), chars.next()) {
                        if let Some(target) = key_target(c) {
                            self.follow(target, cx);
                        }
                    }
                }
            },
        }
        cx.stop_propagation();
    }
}

/// The palette of colorway `i` of the shared table.
fn palette_of(i: usize) -> Palette {
    Palette::from_way(&colors::ways()[i])
}

/// Opens `url` in the browser the way the terminal UI's About does (`repo_menu::open_url`: the shared
/// launcher, which honors `GITPOULPI_OPEN_LOG`); a failure is reported on the status line.
fn open_link(url: &'static str, cx: &mut App) {
    if let Err(why) = gitpoulpi_config::browser::open_url(url) {
        crate::commands::status::set_error(
            cx,
            gitpoulpi_i18n::msg::help_page::open_docs_failed(
                url,
                gitpoulpi_i18n::msg::menu_repo::no_browser(why),
            ),
        );
    }
}

impl Focusable for AboutView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A link line: its `[k]` access key in bold, then the label underlined, both in the accent color.
fn link_row(
    ix: usize,
    key: char,
    text: &str,
    target: Target,
    skin: &Skin,
    cx: &mut Context<AboutView>,
) -> gpui_kit::AnyElement {
    let label = text.get(4..).unwrap_or("").to_string();
    h_flex()
        .id(("about-link", ix))
        .debug_selector(move || format!("about-link-{key}"))
        .gap(zpx(6.0))
        .cursor_pointer()
        .text_color(skin.accent)
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child(format!("[{key}]")),
        )
        .child(div().underline().child(label))
        .on_click(cx.listener(move |this, _, _, cx| this.follow(target, cx)))
        .into_any_element()
}

/// The shared About lines with the desktop's own name and tagline (the terminal UI keeps its wording).
pub fn desktop_rows(features: &str, crates: usize) -> Vec<gitpoulpi_app::about::Row> {
    use gitpoulpi_i18n::msg::desktop as d;
    let mut lines = rows(features, crates);
    lines[0].text = d::ABOUT_NAME.get().to_string();
    lines[1].text = d::ABOUT_TAGLINE.get().to_string();
    lines
}

fn facts(view: &AboutView, skin: &Skin, cx: &mut Context<AboutView>) -> gpui_kit::AnyElement {
    let lines = desktop_rows(&built_features(), crates().len());
    let mut col = v_flex().flex_1().min_w_0().gap(zpx(2.0));
    let _ = view;
    for (ix, row) in lines.into_iter().enumerate() {
        let el = match row.look {
            Look::Title => div()
                .text_color(skin.accent)
                .font_weight(FontWeight::BOLD)
                .child(row.text)
                .into_any_element(),
            Look::Plain if row.text.is_empty() => div().h(zpx(10.0)).into_any_element(),
            Look::Plain => div().child(row.text).into_any_element(),
            Look::Muted => div()
                .text_xs()
                .text_color(skin.muted)
                .child(row.text)
                .into_any_element(),
            Look::Link(target, key) => link_row(ix, key, &row.text, target, skin, cx),
        };
        col = col.child(el);
    }
    col.into_any_element()
}

/// The title of the crate list or the licenses text: the way back to the facts.
fn back_title(
    id: &'static str,
    text: String,
    skin: &Skin,
    cx: &mut Context<AboutView>,
) -> impl IntoElement {
    let hover = skin.hover;
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .cursor_pointer()
        .text_color(skin.accent)
        .font_weight(FontWeight::BOLD)
        .rounded(zpx(3.0))
        .hover(move |d| d.bg(hover))
        .child(format!("\u{2039} {text}"))
        .on_click(cx.listener(|this, _, _, cx| this.go(Mode::Facts, cx)))
}

fn crates_view(view: &AboutView, skin: &Skin, cx: &mut Context<AboutView>) -> gpui_kit::AnyElement {
    let all: Vec<&'static str> = crates();
    let split: Rc<Vec<(&str, &str, &str, &str)>> =
        Rc::new(all.iter().copied().map(split_crate).collect());
    let name_w = split.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    let version_w = split.iter().map(|r| r.1.chars().count()).max().unwrap_or(0);
    let url_w = split
        .iter()
        .map(|r| short_url(r.2).chars().count())
        .max()
        .unwrap_or(0)
        .min(46);
    let (text, accent, selection, hover) = (skin.text, skin.accent, skin.selection, skin.hover);
    let sel = view.crates_sel;
    let me = cx.entity();
    let list = uniform_list("about-crates", split.len(), {
        let split = split.clone();
        move |range, _window, _cx| {
            range
                .map(|ix| {
                    let (name, version, url, license) = split[ix];
                    let linked = url != "-";
                    let me = me.clone();
                    let head = format!("{name:<name_w$}  {version:<version_w$}  ");
                    let short: String = short_url(url).chars().take(url_w).collect();
                    h_flex()
                        .id(("about-crate", ix))
                        .debug_selector(move || format!("about-crate-{ix}"))
                        .h(zpx(ROW_H))
                        .px_1()
                        .text_xs()
                        .font_family(crate::fonts::MONO_FAMILY)
                        .whitespace_nowrap()
                        .text_color(text)
                        .when(ix == sel, |d| d.bg(selection))
                        .when(linked, |d| d.cursor_pointer())
                        .hover(move |d| d.bg(hover))
                        .child(head)
                        .child(
                            div()
                                .w(zpx(url_w as f32 * 7.3))
                                .flex_none()
                                .overflow_hidden()
                                .when(linked, |d| d.text_color(accent).underline())
                                .child(if linked { short } else { String::new() }),
                        )
                        .child(div().pl_2().child(license.to_string()))
                        .on_click(move |_, _, cx| {
                            me.update(cx, |v, cx| v.open_crate(ix, cx));
                        })
                        .into_any_element()
                })
                .collect()
        }
    })
    .h(zpx(ROW_H * CRATES_ROWS as f32))
    .track_scroll(&view.crates_scroll);
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(zpx(4.0))
        .child(back_title(
            "about-back",
            msg::crates_title(all.len()),
            skin,
            cx,
        ))
        .child(
            div()
                .border_1()
                .border_color(skin.border)
                .rounded(zpx(3.0))
                .child(list),
        )
        .into_any_element()
}

fn licenses_view(
    view: &AboutView,
    skin: &Skin,
    cx: &mut Context<AboutView>,
) -> gpui_kit::AnyElement {
    let lines: Rc<Vec<&'static str>> = Rc::new(notice_lines());
    let text = skin.text;
    let list = uniform_list("about-licenses", lines.len(), {
        let lines = lines.clone();
        move |range, _window, _cx| {
            range
                .map(|ix| {
                    div()
                        .h(zpx(ROW_H))
                        .px_1()
                        .text_xs()
                        .text_color(text)
                        .font_family(crate::fonts::MONO_FAMILY)
                        .whitespace_nowrap()
                        .child(lines[ix].to_string())
                        .into_any_element()
                })
                .collect()
        }
    })
    .h(zpx(ROW_H * LICENSES_ROWS as f32))
    .track_scroll(&view.lic_scroll);
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(zpx(4.0))
        .child(back_title(
            "about-back",
            msg::LICENSES_TITLE.get().to_string(),
            skin,
            cx,
        ))
        .child(
            div()
                .border_1()
                .border_color(skin.border)
                .rounded(zpx(3.0))
                .child(list),
        )
        .into_any_element()
}

impl Render for AboutView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity();
        let logo_bounds = self.logo.clone();
        // The color list runs from under the logo down to the window's bottom, as the terminal UI's
        // combobox takes the room below its field (all 24 colorways at the usual size).
        let list_room = {
            let logo = self.logo.get();
            let below = window.viewport_size().height - logo.origin.y - zpx(LOGO) - zpx(8.0);
            below.max(zpx(120.0))
        };
        let with_logo = self.mode != Mode::Licenses;
        let scene = self.poulpi.scene();
        let painted = self.painted.clone();
        let body = match self.mode {
            Mode::Facts => facts(self, &skin, cx),
            Mode::Crates => crates_view(self, &skin, cx),
            Mode::Licenses => licenses_view(self, &skin, cx),
        };
        let hint = match self.mode {
            Mode::Facts => msg::CLOSE_HINT.get(),
            Mode::Crates => msg::CRATES_HINT.get(),
            Mode::Licenses => msg::LICENSES_HINT.get(),
        };
        let (searchable, filter, shown) = (
            self.picker_searchable(),
            self.filter.clone(),
            self.shown_ways(),
        );
        let current = self.way;
        let picker = self.picker.map(|sel| {
            let hover = skin.hover;
            let ways = colors::ways();
            let list = v_flex()
                .id("about-picker")
                .debug_selector(|| "about-picker".into())
                .occlude()
                .w(zpx(200.0))
                .max_h(list_room)
                .overflow_y_scroll()
                .py_1()
                .bg(skin.bg)
                .border_1()
                .border_color(skin.border)
                .rounded(zpx(4.0))
                .shadow_md()
                .when(searchable, |d| {
                    let (text, color) = if filter.is_empty() {
                        (
                            format!(
                                "\u{2315} {}",
                                gitpoulpi_i18n::msg::combo::TYPE_TO_SEARCH.get()
                            ),
                            skin.muted,
                        )
                    } else {
                        (format!("\u{2315} {filter}\u{2588}"), skin.text)
                    };
                    d.child(
                        div()
                            .debug_selector(|| "about-picker-search".into())
                            .h(zpx(24.0))
                            .flex_none()
                            .px_2()
                            .flex()
                            .items_center()
                            .text_color(color)
                            .child(SharedString::from(text)),
                    )
                })
                .children(shown.iter().map(|&ix| (ix, &ways[ix])).map(|(ix, w)| {
                    h_flex()
                        .id(("about-way", ix))
                        .debug_selector(move || format!("about-way-{ix}"))
                        .px_2()
                        .h(zpx(24.0))
                        .items_center()
                        .gap(zpx(8.0))
                        .cursor_pointer()
                        .when(ix == sel, |d| d.bg(skin.selection))
                        .hover(move |d| d.bg(hover))
                        // The colorway in force carries the terminal UI's check mark (no swatch:
                        // its list is names only).
                        .child(div().w(zpx(12.0)).flex_none().when(ix == current, |d| {
                            d.debug_selector(|| "about-way-check".into())
                                .child("\u{2713}")
                        }))
                        .child(colors::name(&w.slug))
                        .on_click(cx.listener(move |this, _, _, cx| this.choose(ix, cx)))
                }));
            // Under the logo, painted after the rest of the window (the facts beside the logo
            // are drawn later in the tree and showed through a list painted in tree order).
            div().absolute().left(zpx(0.0)).top(zpx(LOGO)).child(
                gpui_kit::deferred(
                    gpui_kit::anchored()
                        .snap_to_window_with_margin(zpx(8.0))
                        .child(list),
                )
                // Above the dialog it is in: dialogs are deferred at 10 and up, and every deferred
                // element is painted by priority, nested or not.
                .with_priority(gpui_kit::base::POPUP_PRIORITY),
            )
        });
        v_flex()
            .id("about")
            .key_context("GpAbout")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.key(&ev.keystroke, window, cx)
            }))
            // Esc (the kit's Cancel) closes the color list, then goes back to the facts, then closes.
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                if this.picker.take().is_some() {
                    cx.notify();
                } else if this.mode != Mode::Facts {
                    this.go(Mode::Facts, cx);
                } else {
                    window.close_dialog(cx);
                }
                cx.stop_propagation();
            }))
            // Enter (the kit's Confirm, which would close the dialog) is the About's own key: it picks the
            // highlighted colour and keeps the About open while the color list is up, opens the highlighted
            // crate in the crate list, and closes from the facts (the terminal UI's `about::on_key`).
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                this.enter(window, cx);
                cx.stop_propagation();
            }))
            .w_full()
            .p_3()
            .gap_2()
            .child(
                div()
                    .pr(zpx(40.0))
                    .text_base()
                    .font_weight(FontWeight::BOLD)
                    .child(msg::TITLE.get()),
            )
            .child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .when(with_logo, |d| d.w(zpx(LOGO + 8.0)).h(zpx(LOGO)))
                            .when(!with_logo, |d| d.w(zpx(0.0)))
                            .when(with_logo, |d| {
                                d.child(
                                    div()
                                        .id("about-logo")
                                        .debug_selector(|| "about-logo".into())
                                        .size(zpx(LOGO))
                                        .cursor_pointer()
                                        .child(
                                            canvas(
                                                {
                                                    let logo = logo_bounds.clone();
                                                    move |b, _, _| logo.set(b)
                                                },
                                                {
                                                    let me = me.clone();
                                                    move |bounds, _, window, _| {
                                                        if let Some(scene) = &scene {
                                                            let drawn = crate::poulpi_paint::paint(
                                                                window, scene, bounds,
                                                            );
                                                            *painted.borrow_mut() = drawn;
                                                        }
                                                        // Window-level: the eyes follow the pointer anywhere.
                                                        window.on_mouse_event({
                                                            let me = me.clone();
                                                            move |e: &gpui_kit::MouseMoveEvent,
                                                                  phase,
                                                                  _,
                                                                  cx| {
                                                                if !phase.bubble() {
                                                                    return;
                                                                }
                                                                let at = (
                                                                    e.position.x.as_f32(),
                                                                    e.position.y.as_f32(),
                                                                );
                                                                me.update(cx, |v, _| {
                                                                    if v.picker.is_none() {
                                                                        v.look_at_window(Some(at));
                                                                    }
                                                                });
                                                            }
                                                        });
                                                        // The pointer left the window: back to the bottom right.
                                                        window.on_mouse_event(
                                                            move |_: &gpui_kit::MouseExitEvent,
                                                                  phase,
                                                                  _,
                                                                  cx| {
                                                                if phase.bubble() {
                                                                    me.update(cx, |v, _| {
                                                                        v.look_at_window(None)
                                                                    });
                                                                }
                                                            },
                                                        );
                                                    }
                                                },
                                            )
                                            .absolute()
                                            .size_full(),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| this.start_spin(cx)))
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                                this.open_picker(cx)
                                            }),
                                        ),
                                )
                            })
                            .children(picker),
                    )
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(hint)),
            )
    }
}

/// Shows the window on `mode`; the open one is reused.
fn open_on(mode: Mode, window: &mut Window, cx: &mut App) -> Entity<AboutView> {
    if let Some(view) = current(cx).filter(|_| window.has_active_dialog(cx)) {
        view.update(cx, |v, cx| v.go(mode, cx));
        return view;
    }
    let view = cx.new(|cx| AboutView::new(mode, cx));
    let handle = window.window_handle();
    view.update(cx, |v, _| v.window = Some(handle));
    cx.set_global(OpenAbout(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                // Centred, as the terminal UI's About (`dialog_kit::centered`).
                .centered()
                .w(zpx(820.0))
                .p_0()
                .framed(
                    crate::movable::Frame::movable("about").centered(),
                    view.clone(),
                    window,
                    cx,
                )
        }
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
    view
}

/// Opens the About window (the octopus of the title bar, `Help: About GitPoulpi`).
pub fn open_about(window: &mut Window, cx: &mut App) {
    open_on(Mode::Facts, window, cx);
}

/// Opens the About window on the licenses and credits (`Help: Licenses and Credits`).
pub fn open_licenses(window: &mut Window, cx: &mut App) {
    open_on(Mode::Licenses, window, cx);
}

/// The open window, if any.
pub fn current(cx: &App) -> Option<Entity<AboutView>> {
    cx.try_global::<OpenAbout>().and_then(|o| o.0.upgrade())
}

/// The addresses the window opens, for the tests.
pub fn addresses() -> [&'static str; 3] {
    [REPOSITORY_URL, DOCS_URL, LICENSE_URL]
}
