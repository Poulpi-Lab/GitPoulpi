//! The window's zoom: Ctrl+Plus / Ctrl+Minus / Ctrl+0 (main keyboard and keypad, `Ctrl+=` too), the
//! View menu's and the palette's Zoom rows. The zoom is a percentage kept in `desktop.toml`
//! (`ui.zoom_percent`, 50..300); it scales the text of the whole window (the toolkit's base font and the
//! rem the text sizes are relative to).

use gpui_kit::component::Theme;
use gpui_kit::{px, App, Keystroke, Window};

use crate::commands::status;
use crate::prefs::PrefsStore;

pub const MIN: u32 = 50;
pub const MAX: u32 = 300;
pub const DEFAULT: u32 = 100;
/// One step of Ctrl+Plus / Ctrl+Minus.
pub const STEP: u32 = 10;

const BASE_REM: f32 = 16.0;
const BASE_FONT: f32 = 13.0;
const BASE_MONO: f32 = 12.0;

/// What a zoom key or row asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomStep {
    In,
    Out,
    Reset,
}

impl ZoomStep {
    pub const ALL: [ZoomStep; 3] = [ZoomStep::In, ZoomStep::Out, ZoomStep::Reset];

    /// The label in the UI language.
    pub fn label(self) -> String {
        use gitpoulpi_i18n::msg::desktop as m;
        match self {
            ZoomStep::In => m::ZOOM_IN.get().to_string(),
            ZoomStep::Out => m::ZOOM_OUT.get().to_string(),
            ZoomStep::Reset => m::ZOOM_RESET.get().to_string(),
        }
    }

    /// The shortcut shown next to the label.
    pub fn shortcut(self) -> &'static str {
        match self {
            ZoomStep::In => "Ctrl++",
            ZoomStep::Out => "Ctrl+-",
            ZoomStep::Reset => "Ctrl+0",
        }
    }

    /// The zoom after this step, kept in range.
    pub fn apply_to(self, percent: u32) -> u32 {
        match self {
            ZoomStep::In => percent.saturating_add(STEP),
            ZoomStep::Out => percent.saturating_sub(STEP),
            ZoomStep::Reset => DEFAULT,
        }
        .clamp(MIN, MAX)
    }
}

/// The zoom step a keystroke asks for: Ctrl (Cmd on macOS) with `+`, `=` (so `Ctrl+=` and
/// `Ctrl+Shift+=`), `-`, `_` or `0`, the keypad's keys included. `Alt` makes it another chord.
pub fn step_of(ks: &Keystroke) -> Option<ZoomStep> {
    let m = &ks.modifiers;
    let held = m.control || (cfg!(target_os = "macos") && m.platform);
    if !held || m.alt || (m.platform && !cfg!(target_os = "macos")) {
        return None;
    }
    let key = ks.key.to_lowercase();
    let typed = ks.key_char.as_deref().unwrap_or("");
    match key.as_str() {
        "+" | "=" | "plus" | "equal" | "equals" | "add" | "kp_add" | "numpadadd" | "numpad+"
        | "kpplus" | "kp_plus" => Some(ZoomStep::In),
        "-" | "_" | "minus" | "subtract" | "kp_subtract" | "numpadsubtract" | "numpad-"
        | "kpminus" | "kp_minus" => Some(ZoomStep::Out),
        "0" | "kp_0" | "numpad0" | "kp0" => Some(ZoomStep::Reset),
        _ => match typed {
            "+" | "=" => Some(ZoomStep::In),
            "-" | "_" => Some(ZoomStep::Out),
            _ => None,
        },
    }
}

/// The stored zoom, in range.
pub fn percent(cx: &App) -> u32 {
    cx.try_global::<PrefsStore>()
        .map_or(DEFAULT, |s| s.ui().zoom_percent)
        .clamp(MIN, MAX)
}

thread_local! {
    /// The zoom factor the layout sizes ([`zpx`]) follow: set with the theme and the window's rem,
    /// read by every fixed pixel size while the window draws (the one UI thread).
    static FACTOR: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// A fixed layout size (a row height, a gap, an icon) in logical pixels, scaled by the zoom: the rem
/// based sizes follow the window's rem, so every literal pixel size goes through this to stay in step
/// with the text. Hairlines (borders under 1.5 px) stay hairlines.
pub fn zpx(v: f32) -> gpui_kit::Pixels {
    px(scale(v))
}

/// [`zpx`]'s number, for sums and comparisons kept as `f32`.
pub fn scale(v: f32) -> f32 {
    let f = FACTOR.with(|f| f.get());
    if v.abs() < 1.5 || (f - 1.0).abs() < f32::EPSILON {
        v
    } else {
        (v * f * 2.0).round() / 2.0
    }
}

/// The factor [`zpx`] applies now.
pub fn live_factor() -> f32 {
    FACTOR.with(|f| f.get())
}

fn set_factor(f: f32) {
    FACTOR.with(|c| c.set(f));
}

/// Sets the factor the layout sizes follow, for the unit tests of the geometry (it is the one UI
/// thread's value, so a test puts it back).
#[cfg(test)]
pub(crate) fn set_factor_for_tests(f: f32) {
    set_factor(f);
}

/// The zoom as a factor (1.0 = 100 %).
pub fn factor(cx: &App) -> f32 {
    percent(cx) as f32 / 100.0
}

/// Gives the toolkit's base font sizes the zoom. Called when the theme is applied and when the
/// settings are read again.
pub fn sync_theme(cx: &mut App) {
    let f = factor(cx);
    set_factor(f);
    crate::fonts::sync(cx);
    let family = crate::fonts::area(gitpoulpi_config::FontArea::Ui).family;
    Theme::update(cx, |t| {
        t.font_family = family;
        t.font_size = px(BASE_FONT * f);
        t.mono_font_size = px(BASE_MONO * f);
    });
}

/// Gives the window the rem the text sizes are relative to. Called by the shell's every render.
pub fn sync_window(window: &mut Window, cx: &App) {
    set_factor(factor(cx));
    // The Interface font's size is the window's rem (16 px built in): every relative text size follows.
    let ui = crate::fonts::area(gitpoulpi_config::FontArea::Ui).size;
    let rem = px(BASE_REM * factor(cx) * ui / BASE_REM);
    if window.rem_size() != rem {
        window.set_rem_size(rem);
    }
}

/// Runs a zoom step: stores the new zoom (the settings are read again and the window redraws) and says
/// the level in the status line.
pub fn run(step: ZoomStep, cx: &mut App) {
    let next = step.apply_to(percent(cx));
    if next != percent(cx) {
        if let Err(why) = PrefsStore::set_setting(cx, "desktop.ui.zoom_percent", &next.to_string())
        {
            status::set(cx, why);
            return;
        }
    }
    status::set(
        cx,
        format!("{} {next}%", gitpoulpi_i18n::msg::desktop::ZOOM_MENU.get()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_in_range() {
        assert_eq!(ZoomStep::In.apply_to(MAX), MAX);
        assert_eq!(ZoomStep::Out.apply_to(MIN), MIN);
        assert_eq!(ZoomStep::Out.apply_to(0), MIN);
        assert_eq!(ZoomStep::In.apply_to(u32::MAX), MAX);
        assert_eq!(ZoomStep::Reset.apply_to(170), DEFAULT);
    }
}
