//! GitPoulpi `ThemeSpec` -> GPUI Kit `Theme` plus the app's own [`Skin`].
//!
//! The kit has its own semantic palette (`ThemeColor`, ~200 fields). [`apply`] switches the kit's
//! light/dark mode first (that loads the kit's own colours), then overwrites the roles that have an
//! obvious GitPoulpi counterpart ([`kit`]). What the kit has no word for (graph lanes, ref colours,
//! toolbar chips) is kept in the [`Skin`] global ([`skin`]).

mod kit;
mod skin;
pub mod syntax;

use std::sync::Arc;

use gitpoulpi_config::theme::{self, ThemeColor, ThemeSpec};
use gpui_kit::{hsla, rgb, App, Global, Hsla};

/// Slug of the theme used when the preferences name none (or an unknown one).
pub const DEFAULT_THEME: &str = "dark";
/// Slug of the light theme `system` stands for while the desktop is in its light appearance.
pub const LIGHT_THEME: &str = "light";

/// The theme `system` (or no theme) stands for: GitPoulpi Dark or Light, as the desktop's appearance is.
pub fn system_slug(dark: bool) -> &'static str {
    if dark {
        DEFAULT_THEME
    } else {
        LIGHT_THEME
    }
}

/// Whether a window appearance is a dark one.
pub fn is_dark(appearance: gpui_kit::WindowAppearance) -> bool {
    matches!(
        appearance,
        gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark
    )
}

/// Everything the GitPoulpi-specific widgets (graph, pills, toolbar, refs) read from the theme.
#[derive(Clone)]
pub struct Skin {
    pub lanes: Arc<Vec<Hsla>>,
    pub wip: Hsla,
    pub stash: Hsla,
    pub local: Hsla,
    pub remote: Hsla,
    pub tag: Hsla,
    pub bg: Hsla,
    pub side_bg: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub border_focused: Hsla,
    pub selection: Hsla,
    /// Selected text (`ui.text_selection_bg`): a drag over text, as the terminal UI paints it.
    pub text_selection: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub info: Hsla,
    pub on_light: Hsla,
    pub on_dark: Hsla,
    pub on_button: Hsla,
    /// A button at rest and under the pointer (`ui.button`, `ui.button_hover`).
    pub button: Hsla,
    pub button_hover: Hsla,
    /// The text on a filled accent (`ui.on_accent`) and a disabled control's text (`ui.disabled`).
    pub on_accent: Hsla,
    pub disabled: Hsla,
    /// The AI buttons' colour (`status.ai`).
    pub ai: Hsla,
    /// A merged request's chip fill and the text on a request chip (`hosting.merged`, `hosting.chip_fg`).
    pub merged: Hsla,
    pub chip_fg: Hsla,
    /// The merge view's side colours (`merge.ours`, `merge.theirs`, `merge.base`) and a typed line's
    /// (`merge.edit`), as the terminal UI draws its headers and the Output's origin letters.
    pub merge_ours: Hsla,
    pub merge_theirs: Hsla,
    pub merge_base: Hsla,
    pub merge_edit: Hsla,
    /// The chip an agent offers a view with (`chrome.marker`) and the text colour on it (`chrome.on_bright`).
    pub marker: Hsla,
    pub on_bright: Hsla,
    pub header_fg: Hsla,
    /// The banner strips' fill and their destructive button's fill (`chrome.banner_bg`, `chrome.banner_danger_bg`).
    pub banner_bg: Hsla,
    pub banner_danger_bg: Hsla,
    /// A confirmation's destructive button (`chrome.confirm_danger`).
    pub confirm_danger: Hsla,
    /// The interactive rebase's pills and dropdowns (`chrome.pill_branch`, `pill_onto`, `dropdown_bg`,
    /// `dropdown_hit`, `action_edit`) and its tinted buttons (`action_reset`, `tint_reset`, `tint_danger`,
    /// `tint_success`).
    pub pill_branch: Hsla,
    pub pill_onto: Hsla,
    pub dropdown_bg: Hsla,
    pub dropdown_hit: Hsla,
    pub action_edit: Hsla,
    pub action_reset: Hsla,
    pub tint_reset: Hsla,
    pub tint_danger: Hsla,
    pub tint_success: Hsla,
    pub input_bg: Hsla,
    pub tb_bg: Hsla,
    pub tb_bg_hover: Hsla,
    pub tb_fg: Hsla,
    pub tb_disabled_bg: Hsla,
    pub tb_disabled_fg: Hsla,
    /// undo, pull, push, branch, tag, stash, lfs, search
    pub toolbar: [Hsla; 8],
    pub rgb_bg: (u8, u8, u8),
    /// What the diff pane paints with (the theme's `diff` colours).
    pub diff: DiffColors,
    /// The minimap's ground, the lifted band over what is in view, its plain ink (`minimap.bg`, `view`, `ink`)
    /// and the inks of an added, a removed and a modified line (`scrollbar.marks_add`, `marks_del`,
    /// `marks_modified`).
    pub minimap: MinimapColors,
}

/// See [`Skin::minimap`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapColors {
    pub bg: Hsla,
    pub view: Hsla,
    pub ink: Hsla,
    pub add: Hsla,
    pub del: Hsla,
    pub modified: Hsla,
    /// The cursor row's tick on the diff's overview ruler (`scrollbar.marks_cursor`).
    pub cursor: Hsla,
    /// A scrollbar's track drawn under its thumb (`scrollbar.track`, the terminal UI's track).
    pub track: Hsla,
}

/// The theme's diff colours: added and removed lines, the stronger background of a changed word, the
/// gutter and the hunk header, with the plain text colours the other roles use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffColors {
    pub text: Hsla,
    pub muted: Hsla,
    pub add_fg: Hsla,
    pub add_bg: Hsla,
    pub add_emph_bg: Hsla,
    pub del_fg: Hsla,
    pub del_bg: Hsla,
    pub del_emph_bg: Hsla,
    pub gutter_fg: Hsla,
    pub hunk_fg: Hsla,
    /// A line selection's band (`diff.range_bg`); the cursor's is `ui.selection`.
    pub range_bg: Hsla,
}

impl Global for Skin {}

/// The text inputs' resting colour set by `ui.input_color`; `None` follows the theme.
pub struct InputColor(pub Option<Hsla>);
impl Global for InputColor {}

/// The [`InputColor`] a `ui.input_color` / `ui.input_color_custom` pair asks for.
pub fn input_color_of(preset: &str, custom: &str) -> Option<Hsla> {
    gitpoulpi_app::settings::input_color_rgb(preset, custom)
        .map(|(r, g, b)| rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into())
}

/// `ui.graph_color_theme`: `None` follows the theme's own lane palette.
pub struct LaneTheme(pub Option<String>);
impl Global for LaneTheme {}

/// Slug of the theme currently applied.
pub struct CurrentTheme(pub String);
impl Global for CurrentTheme {}

pub fn rgb_of(c: Hsla) -> (u8, u8, u8) {
    let r: gpui_kit::Rgba = c.into();
    (
        (r.r * 255.0).round() as u8,
        (r.g * 255.0).round() as u8,
        (r.b * 255.0).round() as u8,
    )
}

fn rgb_hsla(c: (u8, u8, u8)) -> Hsla {
    rgb(((c.0 as u32) << 16) | ((c.1 as u32) << 8) | c.2 as u32).into()
}

impl Skin {
    /// `muted_pill_bg`: the lane colour blended 45/55 toward the app background.
    pub fn pill_bg(&self, lane: Hsla) -> Hsla {
        let (r, g, b) = rgb_of(lane);
        let t = self.rgb_bg;
        let m = |c: u8, t: u8| ((u16::from(c) * 45 + u16::from(t) * 55) / 100) as u8;
        rgb_hsla((m(r, t.0), m(g, t.1), m(b, t.2)))
    }

    /// The ghost pill's fill (`ui.graph_ghost_ref`): the lane's pill colour faded a second time toward the
    /// app background, opaque (the terminal UI's `ghost_pill_spans`, through the shared
    /// `ghost_ref::ghost_fill`).
    pub fn ghost_pill_bg(&self, lane: Hsla) -> Hsla {
        rgb_hsla(gitpoulpi_app::graph::ghost_ref::ghost_fill(
            rgb_of(self.pill_bg(lane)),
            self.rgb_bg,
        ))
    }

    /// The fill of a hovered or focused primary button: the accent leaning 30 towards its label colour (the
    /// terminal UI's `hover_fill(accent, on_accent, 30)`).
    pub fn primary_hover(&self) -> Hsla {
        let tc = |c: Hsla| {
            let (r, g, b) = rgb_of(c);
            ThemeColor::Rgb(r, g, b)
        };
        hsla_of(
            gitpoulpi_config::theme::hover_fill(tc(self.accent), tc(self.on_accent), 30),
            self.accent,
        )
    }

    /// The hover fill of a dialog button: [`Self::primary_hover`] for a primary one, else the hover colour.
    pub fn button_hover(&self, primary: bool) -> Hsla {
        if primary {
            self.primary_hover()
        } else {
            self.hover
        }
    }

    /// `contrasting_fg`.
    pub fn contrasting_fg(&self, bg: Hsla) -> Hsla {
        let (r, g, b) = rgb_of(bg);
        let l = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
        if l > 140.0 {
            self.on_light
        } else {
            self.on_dark
        }
    }
}

/// Paints `el` as the terminal UI paints a primary button (`ButtonState::Primary`): filled with the accent,
/// its label bold in the on-accent colour. Every primary button of a dialog goes through here; its hover
/// fill is [`Skin::button_hover`] (the element takes one hover style only).
pub fn primary_button<E: gpui_kit::Styled>(el: E, skin: &Skin) -> E {
    el.bg(skin.accent)
        .border_color(skin.accent)
        .text_color(skin.on_accent)
        .font_weight(gpui_kit::FontWeight::BOLD)
}

pub(crate) fn hsla_of(c: ThemeColor, fallback: Hsla) -> Hsla {
    match c.approx_rgb() {
        Some((r, g, b)) => rgb_hsla((r, g, b)),
        None => fallback,
    }
}

pub(crate) fn hex(c: Hsla) -> String {
    let (r, g, b) = rgb_of(c);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub(crate) fn lift(c: Hsla, amount: f32, dark: bool) -> Hsla {
    let mut c = c;
    c.l = if dark {
        (c.l + amount).min(1.0)
    } else {
        (c.l - amount).max(0.0)
    };
    c
}

/// Every preset the desktop offers: the terminal UI's, without `theme::DESKTOP_HIDDEN_PRESETS` (the
/// 16-colour `terminal` one is not readable in a window).
pub fn all_presets() -> Vec<ThemeSpec> {
    theme::desktop_presets()
}

/// The preset with this slug, else the first preset.
pub fn find_preset(slug: &str) -> ThemeSpec {
    let mut all = all_presets();
    match all.iter().position(|t| t.slug == slug) {
        Some(ix) => all.swap_remove(ix),
        None => all.remove(0),
    }
}

/// Makes `spec` the active theme: the kit's colours, the diff highlighter and the [`Skin`].
pub fn apply(spec: &ThemeSpec, cx: &mut App) {
    let dark = !spec.light;
    let fallback = if dark {
        hsla(0., 0., 0.1, 1.)
    } else {
        hsla(0., 0., 0.98, 1.)
    };
    kit::apply_kit_colors(spec, fallback, cx);
    crate::zoom::sync_theme(cx);
    syntax::set(&spec.syntax);
    let lane_choice = cx.try_global::<LaneTheme>().and_then(|l| l.0.clone());
    let mut skin = skin::build(spec, fallback, lane_choice.as_deref());
    // `ui.input_color` / `ui.input_color_custom`: the resting colour of text inputs, in the Skin and in
    // the kit's input colour (kept over a theme change, a preview included).
    if let Some(Some(over)) = cx.try_global::<InputColor>().map(|i| i.0) {
        skin.input_bg = over;
        gpui_kit::component::Theme::update(cx, |t| t.colors.input = over);
    }
    cx.set_global(CurrentTheme(spec.slug.clone()));
    cx.set_global(skin);
}
