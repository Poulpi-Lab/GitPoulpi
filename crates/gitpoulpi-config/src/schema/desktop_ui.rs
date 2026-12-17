//! The schema of `desktop.toml`: the interface settings of the native desktop
//! frontend (see `crate::split` for the three-file design).
//!
//! `[ui]` holds every key the classification table ([`crate::split::KEY_HOME`])
//! homes as [`Home::PerInterface`](crate::split::Home::PerInterface), with the
//! same name, type and default as the terminal UI's `[ui]` (the defaults are
//! taken from `UiConfig::default()`, so the two cannot drift), plus the
//! desktop-only keys in [`DESKTOP_ONLY_KEYS`]: window geometry, pane
//! visibility and widths, and column widths, all in logical pixels.
//! `[keybindings]` is the desktop's own action set. `[repos."<path>"]` holds
//! what is remembered per repository (column widths).
//!
//! The desktop is **not** seeded from `tui.toml`: a missing file is the
//! built-in defaults (language `auto`, theme `system`).
//!
//! **Validation.** Enumerations and booleans are checked by serde, like the
//! terminal UI's. Pixel values are *clamped* when loaded
//! ([`DesktopConfig::load`]): a hand-edited `left_pane_width = 5` shows the
//! minimum instead of breaking the window. The typed setters clamp too and
//! return what they stored. The generic writer behind
//! `gitpoulpi config set desktop.ui.<key>` instead *refuses* an out-of-range
//! value ([`DesktopConfig::validate`]), because a shell user wants to be told.
//! Floats (an older build stored pixels as floats) are accepted and rounded.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::quantity::DisplayUnit;
use super::ui::retired_slug;
use super::*;
use crate::keybindings::KeybindingsConfig;
use crate::{Error, Result};

/// The `[ui]` keys only the desktop has (everything else of
/// [`DesktopUiConfig`] is classified `PerInterface` in `KEY_HOME`).
pub const DESKTOP_ONLY_KEYS: &[&str] = &[
    "window_width",
    "window_height",
    "window_x",
    "window_y",
    "window_maximized",
    "left_pane_visible",
    "right_pane_visible",
    "left_pane_width",
    "right_pane_width",
    "column_widths_px",
    "commit_column",
    "commit_column_mode",
    "commit_column_widths_px",
    "menu_bar",
    "zoom_percent",
    "font_ui_family",
    "font_ui_size",
    "font_ui_weight",
    "font_log_family",
    "font_log_size",
    "font_log_weight",
    "font_sidebar_family",
    "font_sidebar_size",
    "font_sidebar_weight",
    "font_details_family",
    "font_details_size",
    "font_details_weight",
    "font_code_family",
    "font_code_size",
    "font_code_weight",
    "log_row_spacing",
    "log_node_size",
    "log_node_style",
    "log_commit_style",
];

/// The room between two Log rows (`desktop.ui.log_row_spacing`): the row is taller, the text, the lanes
/// and the nodes stay centred in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogRowSpacing {
    /// The 22 px rows (default).
    #[default]
    Compact,
    /// 4 px more.
    Comfortable,
    /// 8 px more.
    Spacious,
}

impl LogRowSpacing {
    pub const ALL: [LogRowSpacing; 3] = [
        LogRowSpacing::Compact,
        LogRowSpacing::Comfortable,
        LogRowSpacing::Spacious,
    ];

    pub fn word(self) -> &'static str {
        match self {
            LogRowSpacing::Compact => "compact",
            LogRowSpacing::Comfortable => "comfortable",
            LogRowSpacing::Spacious => "spacious",
        }
    }

    /// What the row gains over the compact 22 px, in logical pixels at 100 % zoom.
    pub fn extra_px(self) -> f32 {
        match self {
            LogRowSpacing::Compact => 0.0,
            LogRowSpacing::Comfortable => 4.0,
            LogRowSpacing::Spacious => 8.0,
        }
    }
}

/// The size of the Log's commit circles and of the avatars drawn in them (`desktop.ui.log_node_size`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogNodeSize {
    Small,
    /// The built-in size (default).
    #[default]
    Normal,
    Large,
}

impl LogNodeSize {
    pub const ALL: [LogNodeSize; 3] = [LogNodeSize::Small, LogNodeSize::Normal, LogNodeSize::Large];

    pub fn word(self) -> &'static str {
        match self {
            LogNodeSize::Small => "small",
            LogNodeSize::Normal => "normal",
            LogNodeSize::Large => "large",
        }
    }

    /// The share of the built-in radius.
    pub fn factor(self) -> f32 {
        match self {
            LogNodeSize::Small => 0.8,
            LogNodeSize::Normal => 1.0,
            LogNodeSize::Large => 1.15,
        }
    }
}

/// How the Log graph draws a merge commit (`desktop.ui.log_node_style`). The other commits do not
/// follow it: `ui.avatars` alone decides whether they hold their author's picture (else the small
/// circles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeNodeStyle {
    /// A small dot with a ring around it.
    Ringed,
    /// One filled dot in the lane's colour, a little larger than the small circles (default).
    #[default]
    Dot,
    /// The author's picture, as the other commits hold it, only while `ui.avatars` is `graph` or
    /// `both`;
    /// otherwise the filled dot, as `Dot`.
    Avatar,
}

impl MergeNodeStyle {
    pub const ALL: [MergeNodeStyle; 3] = [
        MergeNodeStyle::Ringed,
        MergeNodeStyle::Dot,
        MergeNodeStyle::Avatar,
    ];

    pub fn word(self) -> &'static str {
        match self {
            MergeNodeStyle::Ringed => "ringed",
            MergeNodeStyle::Dot => "dot",
            MergeNodeStyle::Avatar => "avatar",
        }
    }

    /// The style a `desktop.toml` word names, the words of the earlier commit node style included
    /// (`dots` and `large_dots` read as `dot`, `avatars` as `avatar`); `None` for any other word.
    pub fn from_word(word: &str) -> Option<MergeNodeStyle> {
        match word.trim() {
            "dots" | "large_dots" => Some(MergeNodeStyle::Dot),
            "avatars" => Some(MergeNodeStyle::Avatar),
            w => MergeNodeStyle::ALL.into_iter().find(|v| v.word() == w),
        }
    }
}

/// How the Log graph draws a commit that is not a merge and holds no picture
/// (`desktop.ui.log_commit_style`): with `ui.avatars = graph` every commit holds its author's picture
/// (or the avatar fallback), so this is the look of the commits while the avatars are not in the graph.
/// The merge commits follow [`MergeNodeStyle`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitNodeStyle {
    /// The small hollow ring in the lane's colour (default).
    #[default]
    Ring,
    /// A small dot filled with the lane's colour, as wide as the ring.
    Dot,
    /// A small dot with a ring around it, as the ringed merge look, at the small size.
    Ringed,
}

impl CommitNodeStyle {
    pub const ALL: [CommitNodeStyle; 3] = [
        CommitNodeStyle::Ring,
        CommitNodeStyle::Dot,
        CommitNodeStyle::Ringed,
    ];

    pub fn word(self) -> &'static str {
        match self {
            CommitNodeStyle::Ring => "ring",
            CommitNodeStyle::Dot => "dot",
            CommitNodeStyle::Ringed => "ringed",
        }
    }
}

/// A weight a desktop font setting asks for (`desktop.ui.font_<area>_weight`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontWeightPref {
    Light,
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
}

impl FontWeightPref {
    pub const ALL: [FontWeightPref; 5] = [
        FontWeightPref::Light,
        FontWeightPref::Regular,
        FontWeightPref::Medium,
        FontWeightPref::Semibold,
        FontWeightPref::Bold,
    ];

    /// The word stored in `desktop.toml`.
    pub fn word(self) -> &'static str {
        match self {
            FontWeightPref::Light => "light",
            FontWeightPref::Regular => "regular",
            FontWeightPref::Medium => "medium",
            FontWeightPref::Semibold => "semibold",
            FontWeightPref::Bold => "bold",
        }
    }

    /// The weight a stored word names, `None` for any other word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.word() == word.trim())
    }

    /// The OpenType weight class (300, 400, 500, 600, 700).
    pub fn number(self) -> u16 {
        match self {
            FontWeightPref::Light => 300,
            FontWeightPref::Regular => 400,
            FontWeightPref::Medium => 500,
            FontWeightPref::Semibold => 600,
            FontWeightPref::Bold => 700,
        }
    }
}

/// A part of the desktop window with a font of its own (`desktop.ui.font_<area>_family`, `_size`,
/// `_weight`). An empty family is the font the window ships with; a size or a weight the file does not
/// hold, or holds wrongly, is the area's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontArea {
    /// The toolbar, menus, tabs, dialogs, Settings and the status line: the window's base text.
    Ui,
    /// The Log's rows (Message, Author, Date, SHA) and its column headers.
    Log,
    /// The Refs pane and the right pane's lists.
    Sidebar,
    /// The selected commit's details and message.
    Details,
    /// Diffs, file views, the editor and the merge editor (monospace).
    Code,
}

impl FontArea {
    pub const ALL: [FontArea; 5] = [
        FontArea::Ui,
        FontArea::Log,
        FontArea::Sidebar,
        FontArea::Details,
        FontArea::Code,
    ];

    /// The area's word in its keys (`font_<word>_size`).
    pub fn word(self) -> &'static str {
        match self {
            FontArea::Ui => "ui",
            FontArea::Log => "log",
            FontArea::Sidebar => "sidebar",
            FontArea::Details => "details",
            FontArea::Code => "code",
        }
    }

    /// The `[ui]` key of the area's family.
    pub fn family_key(self) -> &'static str {
        match self {
            FontArea::Ui => "font_ui_family",
            FontArea::Log => "font_log_family",
            FontArea::Sidebar => "font_sidebar_family",
            FontArea::Details => "font_details_family",
            FontArea::Code => "font_code_family",
        }
    }

    /// The `[ui]` key of the area's size.
    pub fn size_key(self) -> &'static str {
        match self {
            FontArea::Ui => "font_ui_size",
            FontArea::Log => "font_log_size",
            FontArea::Sidebar => "font_sidebar_size",
            FontArea::Details => "font_details_size",
            FontArea::Code => "font_code_size",
        }
    }

    /// The `[ui]` key of the area's weight.
    pub fn weight_key(self) -> &'static str {
        match self {
            FontArea::Ui => "font_ui_weight",
            FontArea::Log => "font_log_weight",
            FontArea::Sidebar => "font_sidebar_weight",
            FontArea::Details => "font_details_weight",
            FontArea::Code => "font_code_weight",
        }
    }

    /// The built-in size, in logical pixels at 100 % zoom. The window's base text (Ui, Sidebar) is the
    /// rem the smaller labels are relative to; Details is its message text, Code the diff's text, Log
    /// its rows' text.
    pub const fn default_size(self) -> u32 {
        match self {
            FontArea::Ui => 16,
            FontArea::Log => 13,
            FontArea::Sidebar => 16,
            FontArea::Details => 13,
            FontArea::Code => 12,
        }
    }

    /// The sizes the area accepts (inclusive): wide enough to matter, narrow enough that the fixed row
    /// heights still hold the text (the Log's 22 px rows hold 18 px text).
    pub const fn size_range(self) -> (u32, u32) {
        match self {
            FontArea::Ui | FontArea::Sidebar => (12, 22),
            FontArea::Log => (10, 18),
            FontArea::Details => (10, 20),
            FontArea::Code => (9, 24),
        }
    }

    /// The area a font key belongs to (`font_log_size`, `ui.font_log_size` or
    /// `desktop.ui.font_log_size`), with its part: `family`, `size` or `weight`.
    pub fn of_key(key: &str) -> Option<(FontArea, &'static str)> {
        let key = key.strip_prefix("desktop.").unwrap_or(key);
        let key = key.strip_prefix("ui.").unwrap_or(key);
        Self::ALL.into_iter().find_map(|a| {
            if key == a.family_key() {
                Some((a, "family"))
            } else if key == a.size_key() {
                Some((a, "size"))
            } else if key == a.weight_key() {
                Some((a, "weight"))
            } else {
                None
            }
        })
    }
}

/// One area's font as `desktop.toml` holds it, after the fallbacks (an empty family is the built-in
/// font).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaFontPref {
    pub family: String,
    pub size: u32,
    pub weight: FontWeightPref,
}

/// Whether the commit column beside a diff / file view is shown: follow the
/// window's width, or forced on or off (the terminal UI keeps the same
/// three-way choice in its session file).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitColumnPref {
    #[default]
    Auto,
    On,
    Off,
}

/// When the desktop window shows its menu bar: always, when `Alt` is
/// pressed (or `F10`), or never.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuBarPref {
    /// Hidden until `Alt` or `F10` shows it (default).
    #[default]
    Auto,
    /// Always visible.
    Always,
    /// Never shown: `Alt` and `F10` do nothing, the command palette reaches
    /// every command.
    Never,
}

/// Which list the commit column shows when it is shown: the `File | All`
/// selector. Kept while the column is hidden.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitColumnMode {
    /// Every commit, with the Log's graph.
    All,
    /// The commits of the open file (the default).
    #[default]
    File,
}

/// Inclusive pixel range of one dragged part of the commit column.
pub const COMMIT_COLUMN_PART_PX: (u32, u32) = (24, 800);

/// The part names (`Part::config_name`) a `commit_column_widths_px` key may
/// use: the Log's stable column names.
pub const COMMIT_COLUMN_PART_NAMES: [&str; 7] = [
    "ref", "graph", "message", "author", "date", "changes", "sha",
];

/// Inclusive pixel range of a desktop-only numeric key, `None` for a key
/// without one. The single source of both the clamping and the error text.
pub fn pixel_range(key: &str) -> Option<(i64, i64)> {
    Some(match key {
        "window_width" => (900, 16_000),
        "window_height" => (560, 16_000),
        "window_x" | "window_y" => (-32_000, 32_000),
        "left_pane_width" => (180, 520),
        "right_pane_width" => (280, 760),
        "zoom_percent" => (50, 300),
        _ => {
            let (area, part) = FontArea::of_key(key)?;
            if part != "size" {
                return None;
            }
            let (lo, hi) = area.size_range();
            (i64::from(lo), i64::from(hi))
        }
    })
}

/// The Log columns the desktop sizes, with their pixel limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopColumn {
    Ref,
    Graph,
    Author,
    Date,
    Sha,
}

impl DesktopColumn {
    pub const ALL: [DesktopColumn; 5] = [
        DesktopColumn::Ref,
        DesktopColumn::Graph,
        DesktopColumn::Author,
        DesktopColumn::Date,
        DesktopColumn::Sha,
    ];

    /// The key under `column_widths_px`.
    pub fn key(self) -> &'static str {
        match self {
            DesktopColumn::Ref => "ref_w",
            DesktopColumn::Graph => "graph_w",
            DesktopColumn::Author => "author_w",
            DesktopColumn::Date => "date_w",
            DesktopColumn::Sha => "sha_w",
        }
    }

    /// Smallest width, in logical pixels.
    pub const fn min(self) -> u32 {
        match self {
            DesktopColumn::Ref => 64,
            DesktopColumn::Graph => 48,
            DesktopColumn::Author => 72,
            DesktopColumn::Date => 124,
            DesktopColumn::Sha => 72,
        }
    }

    /// Largest width, in logical pixels.
    pub const fn max(self) -> u32 {
        match self {
            DesktopColumn::Ref => 420,
            DesktopColumn::Graph => 700,
            DesktopColumn::Author => 400,
            DesktopColumn::Date => 240,
            DesktopColumn::Sha => 160,
        }
    }
}

/// The preferred width of each fixed Log column, in logical pixels (Message
/// takes what the others leave, except in the `scroll` layout once sized).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopColumnWidths {
    #[serde(deserialize_with = "lenient_u32")]
    pub ref_w: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub graph_w: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub author_w: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub date_w: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub sha_w: u32,
    /// Message's width in the `scroll` layout (dragged or fitted there, as the
    /// terminal UI's scroll widths), within
    /// [`DesktopColumnWidths::MESSAGE_MIN`]..=[`DesktopColumnWidths::MESSAGE_MAX`];
    /// `0`, the default, lets Message take what the others leave. The `fit`
    /// layout never reads it.
    #[serde(deserialize_with = "lenient_u32", skip_serializing_if = "is_zero")]
    pub message_w: u32,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Default for DesktopColumnWidths {
    fn default() -> Self {
        Self {
            ref_w: 190,
            graph_w: 180,
            author_w: 130,
            date_w: 132,
            sha_w: 72,
            message_w: 0,
        }
    }
}

impl DesktopColumnWidths {
    /// The narrowest a sized Message may be (the terminal UI's 8 cells).
    pub const MESSAGE_MIN: u32 = 80;
    /// The widest a sized Message may be.
    pub const MESSAGE_MAX: u32 = 4000;

    /// Message's `scroll` width kept inside its limits, `0` (automatic) left alone.
    pub fn clamp_message(width: u32) -> u32 {
        if width == 0 {
            0
        } else {
            width.clamp(Self::MESSAGE_MIN, Self::MESSAGE_MAX)
        }
    }

    pub fn get(&self, col: DesktopColumn) -> u32 {
        match col {
            DesktopColumn::Ref => self.ref_w,
            DesktopColumn::Graph => self.graph_w,
            DesktopColumn::Author => self.author_w,
            DesktopColumn::Date => self.date_w,
            DesktopColumn::Sha => self.sha_w,
        }
    }

    /// Sets one width, kept inside the column's limits.
    pub fn set(&mut self, col: DesktopColumn, width: u32) {
        let w = width.clamp(col.min(), col.max());
        match col {
            DesktopColumn::Ref => self.ref_w = w,
            DesktopColumn::Graph => self.graph_w = w,
            DesktopColumn::Author => self.author_w = w,
            DesktopColumn::Date => self.date_w = w,
            DesktopColumn::Sha => self.sha_w = w,
        }
    }

    /// A copy with every width inside its column's limits.
    pub fn sanitized(self) -> Self {
        let mut out = self;
        for col in DesktopColumn::ALL {
            out.set(col, self.get(col));
        }
        out.message_w = Self::clamp_message(self.message_w);
        out
    }
}

/// A pixel count a file may spell as an integer or a float.
fn lenient_u32<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<u32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Int(i64),
        Float(f64),
    }
    match Number::deserialize(d)? {
        Number::Int(i) => Ok(i.clamp(0, i64::from(u32::MAX)) as u32),
        Number::Float(f) if f.is_finite() => Ok(f.round().clamp(0.0, f64::from(u32::MAX)) as u32),
        Number::Float(_) => Err(serde::de::Error::custom("not a finite number")),
    }
}

/// [`lenient_u32`] for every value of a name -> pixels table.
fn lenient_u32_map<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<String, u32>, D::Error> {
    #[derive(Deserialize)]
    struct Px(#[serde(deserialize_with = "lenient_u32")] u32);
    let raw = BTreeMap::<String, Px>::deserialize(d)?;
    Ok(raw.into_iter().map(|(k, Px(v))| (k, v)).collect())
}

/// [`lenient_u32`] for an optional signed coordinate.
fn lenient_opt_i32<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<i32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Int(i64),
        Float(f64),
    }
    Ok(match Option::<Number>::deserialize(d)? {
        None => None,
        Some(Number::Int(i)) => Some(i.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32),
        Some(Number::Float(f)) if f.is_finite() => {
            Some(f.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32)
        }
        Some(Number::Float(_)) => return Err(serde::de::Error::custom("not a finite number")),
    })
}

/// The desktop's `[ui]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopUiConfig {
    // ---- Per-interface keys: same names, types and defaults as `[ui]`. ----
    pub language: UiLanguage,
    pub translate_git_terms: bool,
    pub git_terms_english: bool,
    #[serde(deserialize_with = "retired_slug")]
    pub theme: String,
    pub graph_colorization: GraphColorization,
    pub graph_lane_background: GraphLaneBackground,
    pub toolbar_position: ToolbarPosition,
    pub toolbar_align: ToolbarAlign,
    pub dialog_geometry: DialogGeometry,
    pub toolbar_pr_pinned: bool,
    pub statusbar_position: StatusbarPosition,
    pub tabs_position: TabsPosition,
    pub graph_row_tint_strength: GraphRowTintStrength,
    #[serde(deserialize_with = "retired_slug")]
    pub graph_color_theme: String,
    pub ref_tree: bool,
    pub graph_show_stashes: bool,
    pub ref_connector: bool,
    pub log_wip_counts_in_message: bool,
    pub reveal_on_ref_click: bool,
    pub tree_folders_first: bool,
    pub graph_ghost_ref: bool,
    pub allow_agent_view_control: bool,
    pub tab_dir_follow: TabDirFollow,
    pub reuse_window: bool,
    pub image_view: bool,
    pub image_view_max_mib: u32,
    pub image_view_max_unit: DisplayUnit,
    pub image_view_pixelated_from: ImagePixelatedFrom,
    pub image_view_sync: bool,
    pub show_avatars: bool,
    pub avatars: Option<AvatarPlacement>,
    pub avatar_fallback: AvatarFallback,
    pub author_tooltip_avatar: bool,
    pub composer_files: ComposerFiles,
    pub blame_side: BlameSide,
    pub log_columns_layout: LogColumnsLayout,
    pub date_locale: String,
    pub date_format: String,
    pub date_time_format: String,
    pub date_verbose_format: String,
    pub diff_layout: DiffLayout,
    pub pr_terminology: PrTerminology,
    pub hide_finished_pr_chip: bool,
    pub diff_hunks_only: bool,
    pub diff_whitespace_glyphs: bool,
    pub diff_ignore_whitespace: bool,
    /// Legacy, read only: see `UiConfig::diff_show_whitespace`; folded into
    /// `diff_ignore_whitespace` by [`DesktopConfig::from_toml_str`].
    #[serde(skip_serializing)]
    pub diff_show_whitespace: Option<bool>,
    pub diff_word_wrap: bool,
    pub diff_intraline: bool,
    pub minimap: bool,
    pub input_color: String,
    pub input_color_custom: String,
    pub log_columns_hidden: Vec<String>,
    pub log_columns_order: Vec<String>,
    pub commit_column_columns_visible: Vec<String>,
    pub commit_column_columns_order: Vec<String>,
    pub sidebar_sections_hidden: Vec<String>,
    pub sidebar_sections_scope: SidebarSectionsScope,

    // ---- Desktop-only keys (see `DESKTOP_ONLY_KEYS`), logical pixels. ----
    /// Window size, 900x560 up to 16000x16000. Default 1500x900.
    #[serde(deserialize_with = "lenient_u32")]
    pub window_width: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub window_height: u32,
    /// Window position (top-left, -32000..32000); absent: the window manager
    /// places it.
    #[serde(deserialize_with = "lenient_opt_i32")]
    pub window_x: Option<i32>,
    #[serde(deserialize_with = "lenient_opt_i32")]
    pub window_y: Option<i32>,
    pub window_maximized: bool,
    /// The refs sidebar and the right pane (both shown by default).
    pub left_pane_visible: bool,
    pub right_pane_visible: bool,
    /// Pane widths: left 180..520 (default 260), right 280..760 (default 380).
    #[serde(deserialize_with = "lenient_u32")]
    pub left_pane_width: u32,
    #[serde(deserialize_with = "lenient_u32")]
    pub right_pane_width: u32,
    /// Log column widths for repositories with none of their own.
    pub column_widths_px: DesktopColumnWidths,
    /// The commit column beside a diff, file or blame view: shown from the
    /// window's width (`auto`), or forced `on` / `off`.
    pub commit_column: CommitColumnPref,
    /// Which list it shows when shown: `file` (default) or `all`.
    pub commit_column_mode: CommitColumnMode,
    /// Dragged widths of the commit column's parts, by the Log's stable
    /// column names (`ref`, `graph`, `message`, `author`, `date`, `changes`,
    /// `sha`), in logical pixels, 24..800; a part left out is automatic. The
    /// terminal UI's `commit_column_columns_widths` is the same thing in
    /// cells. Which parts are shown and their order are the per-interface
    /// `commit_column_columns_visible` / `commit_column_columns_order`.
    #[serde(deserialize_with = "lenient_u32_map")]
    pub commit_column_widths_px: BTreeMap<String, u32>,
    /// The window's menu bar: `auto` (hidden until `Alt` / `F10`, default),
    /// `always` (always visible) or `never`.
    pub menu_bar: MenuBarPref,
    /// The whole window's zoom (UI scale and font size) in percent, 50..300 (default 100):
    /// Ctrl+Plus / Ctrl+Minus / Ctrl+0.
    #[serde(deserialize_with = "lenient_u32")]
    pub zoom_percent: u32,
    /// Per-area fonts ([`FontArea`]): a family (empty: the built-in font), a size in logical pixels at
    /// 100 % zoom and a weight. A value that cannot be read, or a size out of its range, is the area's
    /// default ([`DesktopUiConfig::sanitize`]), never an error that would drop the whole file.
    #[serde(deserialize_with = "lenient_family")]
    pub font_ui_family: String,
    #[serde(deserialize_with = "lenient_font_size")]
    pub font_ui_size: u32,
    #[serde(deserialize_with = "lenient_weight")]
    pub font_ui_weight: FontWeightPref,
    #[serde(deserialize_with = "lenient_family")]
    pub font_log_family: String,
    #[serde(deserialize_with = "lenient_font_size")]
    pub font_log_size: u32,
    #[serde(deserialize_with = "lenient_weight")]
    pub font_log_weight: FontWeightPref,
    #[serde(deserialize_with = "lenient_family")]
    pub font_sidebar_family: String,
    #[serde(deserialize_with = "lenient_font_size")]
    pub font_sidebar_size: u32,
    #[serde(deserialize_with = "lenient_weight")]
    pub font_sidebar_weight: FontWeightPref,
    #[serde(deserialize_with = "lenient_family")]
    pub font_details_family: String,
    #[serde(deserialize_with = "lenient_font_size")]
    pub font_details_size: u32,
    #[serde(deserialize_with = "lenient_weight")]
    pub font_details_weight: FontWeightPref,
    #[serde(deserialize_with = "lenient_family")]
    pub font_code_family: String,
    #[serde(deserialize_with = "lenient_font_size")]
    pub font_code_size: u32,
    #[serde(deserialize_with = "lenient_weight")]
    pub font_code_weight: FontWeightPref,
    /// The room between two Log rows: `compact` (default), `comfortable`, `spacious`. Any other value
    /// is the default.
    #[serde(deserialize_with = "lenient_spacing")]
    pub log_row_spacing: LogRowSpacing,
    /// The size of the commit circles and their avatars: `small`, `normal` (default), `large`. Any
    /// other value is the default.
    #[serde(deserialize_with = "lenient_node_size")]
    pub log_node_size: LogNodeSize,
    /// How the graph draws a merge commit: `ringed`, `dot` (default), `avatar` (the author's picture
    /// only while `ui.avatars` is `graph` or `both`). The earlier words still read (`dots` and
    /// `large_dots` as `dot`, `avatars` as `avatar`); any other value is the default.
    #[serde(deserialize_with = "lenient_node_style")]
    pub log_node_style: MergeNodeStyle,
    /// How the graph draws the other commits while they hold no picture (the avatars not in the
    /// graph): `ring` (default), `dot`, `ringed`. Any other value is the default.
    #[serde(deserialize_with = "lenient_commit_style")]
    pub log_commit_style: CommitNodeStyle,
}

impl Default for DesktopUiConfig {
    /// Every per-interface default comes from `UiConfig::default()`.
    fn default() -> Self {
        let u = UiConfig::default();
        Self {
            language: u.language,
            translate_git_terms: u.translate_git_terms,
            git_terms_english: u.git_terms_english,
            theme: u.theme,
            graph_colorization: u.graph_colorization,
            graph_lane_background: u.graph_lane_background,
            toolbar_position: u.toolbar_position,
            toolbar_align: u.toolbar_align,
            dialog_geometry: u.dialog_geometry,
            toolbar_pr_pinned: u.toolbar_pr_pinned,
            statusbar_position: u.statusbar_position,
            tabs_position: u.tabs_position,
            graph_row_tint_strength: u.graph_row_tint_strength,
            graph_color_theme: u.graph_color_theme,
            ref_tree: u.ref_tree,
            graph_show_stashes: u.graph_show_stashes,
            ref_connector: u.ref_connector,
            log_wip_counts_in_message: u.log_wip_counts_in_message,
            reveal_on_ref_click: u.reveal_on_ref_click,
            tree_folders_first: u.tree_folders_first,
            graph_ghost_ref: u.graph_ghost_ref,
            allow_agent_view_control: u.allow_agent_view_control,
            tab_dir_follow: u.tab_dir_follow,
            reuse_window: u.reuse_window,
            image_view: u.image_view,
            image_view_max_mib: u.image_view_max_mib,
            image_view_max_unit: u.image_view_max_unit,
            image_view_pixelated_from: u.image_view_pixelated_from,
            image_view_sync: u.image_view_sync,
            show_avatars: u.show_avatars,
            // Desktop-only default: avatars on, drawn in the graph circle
            // (the terminal UI's stays off). An explicit value in the file wins.
            avatars: Some(AvatarPlacement::Graph),
            avatar_fallback: u.avatar_fallback,
            author_tooltip_avatar: u.author_tooltip_avatar,
            composer_files: u.composer_files,
            blame_side: u.blame_side,
            log_columns_layout: u.log_columns_layout,
            date_locale: u.date_locale,
            date_format: u.date_format,
            date_time_format: u.date_time_format,
            date_verbose_format: u.date_verbose_format,
            diff_layout: u.diff_layout,
            pr_terminology: u.pr_terminology,
            hide_finished_pr_chip: u.hide_finished_pr_chip,
            diff_hunks_only: u.diff_hunks_only,
            diff_whitespace_glyphs: u.diff_whitespace_glyphs,
            diff_ignore_whitespace: u.diff_ignore_whitespace,
            diff_show_whitespace: None,
            diff_word_wrap: u.diff_word_wrap,
            diff_intraline: u.diff_intraline,
            minimap: u.minimap,
            input_color: u.input_color,
            input_color_custom: u.input_color_custom,
            log_columns_hidden: u.log_columns_hidden,
            log_columns_order: u.log_columns_order,
            commit_column_columns_visible: u.commit_column_columns_visible,
            commit_column_columns_order: u.commit_column_columns_order,
            sidebar_sections_hidden: u.sidebar_sections_hidden,
            sidebar_sections_scope: u.sidebar_sections_scope,
            window_width: 1500,
            window_height: 900,
            window_x: None,
            window_y: None,
            window_maximized: false,
            left_pane_visible: true,
            right_pane_visible: true,
            left_pane_width: 260,
            right_pane_width: 380,
            column_widths_px: DesktopColumnWidths::default(),
            commit_column: CommitColumnPref::default(),
            commit_column_mode: CommitColumnMode::default(),
            commit_column_widths_px: BTreeMap::new(),
            menu_bar: MenuBarPref::default(),
            zoom_percent: 100,
            font_ui_family: String::new(),
            font_ui_size: FontArea::Ui.default_size(),
            font_ui_weight: FontWeightPref::Regular,
            font_log_family: String::new(),
            font_log_size: FontArea::Log.default_size(),
            font_log_weight: FontWeightPref::Regular,
            font_sidebar_family: String::new(),
            font_sidebar_size: FontArea::Sidebar.default_size(),
            font_sidebar_weight: FontWeightPref::Regular,
            font_details_family: String::new(),
            font_details_size: FontArea::Details.default_size(),
            font_details_weight: FontWeightPref::Regular,
            font_code_family: String::new(),
            font_code_size: FontArea::Code.default_size(),
            font_code_weight: FontWeightPref::Regular,
            log_row_spacing: LogRowSpacing::Compact,
            log_node_size: LogNodeSize::Normal,
            log_node_style: MergeNodeStyle::Dot,
            log_commit_style: CommitNodeStyle::Ring,
        }
    }
}

impl DesktopUiConfig {
    /// Pulls every pixel value into its supported range.
    pub fn sanitize(&mut self) {
        let clamp = |key: &str, v: i64| {
            let (lo, hi) = pixel_range(key).expect("a ranged key");
            v.clamp(lo, hi)
        };
        self.window_width = clamp("window_width", i64::from(self.window_width)) as u32;
        self.window_height = clamp("window_height", i64::from(self.window_height)) as u32;
        self.window_x = self
            .window_x
            .map(|v| clamp("window_x", i64::from(v)) as i32);
        self.window_y = self
            .window_y
            .map(|v| clamp("window_y", i64::from(v)) as i32);
        self.left_pane_width = clamp("left_pane_width", i64::from(self.left_pane_width)) as u32;
        self.right_pane_width = clamp("right_pane_width", i64::from(self.right_pane_width)) as u32;
        self.zoom_percent = clamp("zoom_percent", i64::from(self.zoom_percent)) as u32;
        // A font size out of its range is the area's default, not the nearest end (a stray `130` is a
        // typo, not a wish for the largest text); a family that cannot be a font name is the built-in.
        for area in FontArea::ALL {
            let (lo, hi) = area.size_range();
            let (family, size, _) = self.font_fields_mut(area);
            if !(lo..=hi).contains(size) {
                *size = area.default_size();
            }
            if !family_is_valid(family) {
                family.clear();
            }
        }
        self.column_widths_px = self.column_widths_px.sanitized();
        // Unknown part names are dropped, the widths clamped.
        let (lo, hi) = COMMIT_COLUMN_PART_PX;
        self.commit_column_widths_px
            .retain(|name, _| COMMIT_COLUMN_PART_NAMES.contains(&name.as_str()));
        for width in self.commit_column_widths_px.values_mut() {
            *width = (*width).clamp(lo, hi);
        }
    }
}

impl DesktopUiConfig {
    /// The font of `area` as stored (after the fallbacks of [`DesktopUiConfig::sanitize`]).
    pub fn area_font(&self, area: FontArea) -> AreaFontPref {
        let mut copy = self.clone();
        let (family, size, weight) = copy.font_fields_mut(area);
        AreaFontPref {
            family: family.trim().to_string(),
            size: *size,
            weight: *weight,
        }
    }

    fn font_fields_mut(&mut self, area: FontArea) -> (&mut String, &mut u32, &mut FontWeightPref) {
        match area {
            FontArea::Ui => (
                &mut self.font_ui_family,
                &mut self.font_ui_size,
                &mut self.font_ui_weight,
            ),
            FontArea::Log => (
                &mut self.font_log_family,
                &mut self.font_log_size,
                &mut self.font_log_weight,
            ),
            FontArea::Sidebar => (
                &mut self.font_sidebar_family,
                &mut self.font_sidebar_size,
                &mut self.font_sidebar_weight,
            ),
            FontArea::Details => (
                &mut self.font_details_family,
                &mut self.font_details_size,
                &mut self.font_details_weight,
            ),
            FontArea::Code => (
                &mut self.font_code_family,
                &mut self.font_code_size,
                &mut self.font_code_weight,
            ),
        }
    }
}

/// Whether `family` can be a font family name: empty (the built-in font), or one line of printable
/// text of a sane length with no blank at either end.
fn family_is_valid(family: &str) -> bool {
    family.is_empty()
        || (family.len() <= 128 && family.trim() == family && !family.chars().any(char::is_control))
}

/// A font family: any text (trimmed); anything else is the built-in font.
fn lenient_family<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s.trim().to_string(),
        _ => String::new(),
    })
}

/// A font size: a whole number (a float is rounded); anything else reads as 0, out of every range, so
/// [`DesktopUiConfig::sanitize`] puts the area's default in.
fn lenient_font_size<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<u32, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Number(n) => n
            .as_i64()
            .map(|i| i.clamp(0, i64::from(u32::MAX)) as u32)
            .or_else(|| {
                n.as_f64()
                    .filter(|f| f.is_finite())
                    .map(|f| f.round().clamp(0.0, f64::from(u32::MAX)) as u32)
            })
            .unwrap_or(0),
        _ => 0,
    })
}

/// A font weight: one of the [`FontWeightPref`] words; any other value is the default (regular).
fn lenient_weight<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<FontWeightPref, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => FontWeightPref::from_word(&s).unwrap_or_default(),
        _ => FontWeightPref::default(),
    })
}

/// A row spacing word; any other value is the default.
fn lenient_spacing<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<LogRowSpacing, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => LogRowSpacing::ALL
            .into_iter()
            .find(|v| v.word() == s.trim())
            .unwrap_or_default(),
        _ => LogRowSpacing::default(),
    })
}

/// A node size word; any other value is the default.
fn lenient_node_size<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<LogNodeSize, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => LogNodeSize::ALL
            .into_iter()
            .find(|v| v.word() == s.trim())
            .unwrap_or_default(),
        _ => LogNodeSize::default(),
    })
}

/// A commit node style word; any other value is the default.
fn lenient_commit_style<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<CommitNodeStyle, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => CommitNodeStyle::ALL
            .into_iter()
            .find(|v| v.word() == s.trim())
            .unwrap_or_default(),
        _ => CommitNodeStyle::default(),
    })
}

/// A merge node style word ([`MergeNodeStyle::from_word`], the earlier words included); any other
/// value is the default.
fn lenient_node_style<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<MergeNodeStyle, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => MergeNodeStyle::from_word(&s).unwrap_or_default(),
        _ => MergeNodeStyle::default(),
    })
}

/// What is remembered for one repository (keyed by its path).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopRepoConfig {
    /// This repository's own Log column widths; absent follows
    /// `[ui] column_widths_px`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column_widths_px: Option<DesktopColumnWidths>,
}

/// The whole of `desktop.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    pub ui: DesktopUiConfig,
    pub keybindings: KeybindingsConfig,
    /// Per-repository state, by repository path (never reachable from
    /// `config get|set`: a path holds dots).
    pub repos: BTreeMap<String, DesktopRepoConfig>,
}

impl DesktopConfig {
    /// Parses `desktop.toml` text and clamps the pixel values.
    pub fn from_toml_str(raw: &str) -> Result<Self> {
        let doc: toml::Value = toml::from_str(raw)?;
        let mut config: Self = doc.clone().try_into()?;
        // The old WS meaning (`UiConfig::migrate_legacy` does the same).
        if let Some(ignore) =
            super::legacy_ignore_whitespace(config.ui.diff_show_whitespace, doc.get("ui"))
        {
            config.ui.diff_ignore_whitespace = ignore;
        }
        config.sanitize();
        Ok(config)
    }

    /// Reads `desktop.toml` from the config directory. A missing or blank
    /// file is the defaults and is **never created** by a read. A file that
    /// does not parse is an error (see [`DesktopConfig::load_or_default`]).
    pub fn load(paths: &crate::ConfigPaths) -> Result<Self> {
        Self::load_file(&paths.desktop_file())
    }

    /// [`DesktopConfig::load`] for an explicit file.
    pub fn load_file(path: &std::path::Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(raw) if raw.trim().is_empty() => Ok(Self::default()),
            Ok(raw) => Self::from_toml_str(&raw),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err.into()),
        }
    }

    /// For a window that must start whatever the file says: the defaults
    /// when the file cannot be read or parsed.
    pub fn load_or_default(paths: &crate::ConfigPaths) -> Self {
        Self::load(paths).unwrap_or_default()
    }

    pub fn sanitize(&mut self) {
        self.ui.sanitize();
        for repo in self.repos.values_mut() {
            repo.column_widths_px = repo.column_widths_px.map(DesktopColumnWidths::sanitized);
        }
    }

    /// Refuses a pixel value outside its range (the file is not sanitized
    /// first). Used by the writers behind `config set`.
    pub fn validate(&self) -> Result<()> {
        let mut clamped = self.clone();
        clamped.sanitize();
        let (now, fit) = (
            serde_json::to_value(&self.ui)?,
            serde_json::to_value(&clamped.ui)?,
        );
        for key in DESKTOP_ONLY_KEYS {
            if now[key] != fit[key] {
                let expected = match (pixel_range(key), FontArea::of_key(key)) {
                    (Some((lo, hi)), _) => format!("a whole number from {lo} to {hi}"),
                    (None, Some(_)) => "a font family name on one line".to_string(),
                    (None, None) => "a width inside the column's limits".to_string(),
                };
                return Err(Error::BadValue {
                    key: format!("ui.{key}"),
                    value: now[key].to_string(),
                    expected,
                });
            }
        }
        Ok(())
    }

    /// Own widths of `repo`, else the shared default.
    pub fn column_widths_for(&self, repo: &str) -> DesktopColumnWidths {
        self.repos
            .get(repo)
            .and_then(|r| r.column_widths_px)
            .unwrap_or(self.ui.column_widths_px)
    }

    /// Reads a dotted key relative to `desktop.toml` (`ui.theme`) as JSON.
    pub fn get(&self, key: &str) -> Result<serde_json::Value> {
        let root = serde_json::to_value(self)?;
        let mut cursor = &root;
        for segment in key.split('.') {
            cursor = cursor
                .get(segment)
                .ok_or_else(|| Error::UnknownKey(key.to_string()))?;
        }
        Ok(cursor.clone())
    }

    /// Sets a dotted key (`ui.theme`) from text, typed by the schema and
    /// validated by deserializing back; `self` is untouched on error.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let mut root = serde_json::to_value(&*self)?;
        let (last, parents) = split_key(key)?;
        if parents.first() == Some(&"repos") || parents.is_empty() {
            return Err(Error::UnknownKey(key.to_string()));
        }
        let mut cursor = &mut root;
        for segment in parents {
            cursor = cursor
                .get_mut(segment)
                .ok_or_else(|| Error::UnknownKey(key.to_string()))?;
        }
        let leaf = cursor
            .get_mut(last)
            .ok_or_else(|| Error::UnknownKey(key.to_string()))?;
        *leaf = coerce_desktop(key, leaf, value)?;
        let next: Self = serde_json::from_value(root).map_err(|err| Error::BadValue {
            key: key.to_string(),
            value: value.to_string(),
            expected: err.to_string(),
        })?;
        next.validate()?;
        *self = next;
        Ok(())
    }
}

fn split_key(key: &str) -> Result<(&str, Vec<&str>)> {
    let mut segments: Vec<&str> = key.split('.').collect();
    let last = segments.pop().filter(|s| !s.is_empty());
    last.map(|l| (l, segments))
        .ok_or_else(|| Error::UnknownKey(key.to_string()))
}

/// Like the shared coercion, plus an optional integer (a window coordinate
/// that is not set yet reads as `null`).
pub(crate) fn coerce_desktop(
    key: &str,
    current: &serde_json::Value,
    value: &str,
) -> Result<serde_json::Value> {
    // A font weight is one of its words: the lenient reader would turn any other into the default, so a
    // shell user is told here instead.
    let bare = key.strip_prefix("ui.").unwrap_or(key);
    let words: Option<Vec<&str>> = match bare {
        "log_row_spacing" => Some(LogRowSpacing::ALL.iter().map(|v| v.word()).collect()),
        "log_node_size" => Some(LogNodeSize::ALL.iter().map(|v| v.word()).collect()),
        "log_node_style" => Some(MergeNodeStyle::ALL.iter().map(|v| v.word()).collect()),
        "log_commit_style" => Some(CommitNodeStyle::ALL.iter().map(|v| v.word()).collect()),
        _ => None,
    };
    if let Some(words) = words {
        return match words.iter().find(|w| **w == value.trim()) {
            Some(w) => Ok(serde_json::Value::from(*w)),
            None => Err(Error::BadValue {
                key: key.to_string(),
                value: value.to_string(),
                expected: words.join(", "),
            }),
        };
    }
    if let Some((_, "weight")) = FontArea::of_key(key) {
        return match FontWeightPref::from_word(value) {
            Some(w) => Ok(serde_json::Value::from(w.word())),
            None => Err(Error::BadValue {
                key: key.to_string(),
                value: value.to_string(),
                expected: "light, regular, medium, semibold or bold".to_string(),
            }),
        };
    }
    if current.is_null() && DESKTOP_ONLY_KEYS.iter().any(|k| key.ends_with(k)) {
        return value
            .parse::<i64>()
            .map(serde_json::Value::from)
            .map_err(|_| Error::BadValue {
                key: key.to_string(),
                value: value.to_string(),
                expected: "expected a whole number".to_string(),
            });
    }
    crate::coerce(key, current, value)
}
