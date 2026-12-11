//! Builds the [`Skin`] from a theme spec.

use std::sync::Arc;

use gitpoulpi_config::theme::{self, ThemeColor, ThemeSpec};
use gpui_kit::Hsla;

use super::{hsla_of, DiffColors, MinimapColors, Skin};

pub(super) fn build(spec: &ThemeSpec, fallback: Hsla, lane_choice: Option<&str>) -> Skin {
    let c = |t: ThemeColor| hsla_of(t, fallback);
    let palette: Vec<ThemeColor> = match lane_choice.and_then(theme::lane_palette) {
        Some(p) => p.colors,
        None if spec.graph_palette.is_empty() => theme::lane_palette("gitpoulpi")
            .map(|p| p.colors)
            .unwrap_or_default(),
        None => spec.graph_palette.clone(),
    };
    let lanes: Vec<Hsla> = palette.iter().map(|t| c(*t)).collect();
    let on_light = if spec.light {
        c(spec.ui.text)
    } else {
        c(spec.chrome.on_bright)
    };
    Skin {
        lanes: Arc::new(lanes),
        wip: c(spec.graph.wip),
        stash: c(spec.graph.stash),
        local: c(spec.refs.local),
        remote: c(spec.refs.remote),
        tag: c(spec.refs.tag),
        bg: c(spec.effective_bg()),
        side_bg: c(spec.effective_side_bg()),
        text: c(spec.ui.text),
        muted: c(spec.ui.muted),
        border: c(spec.ui.border),
        border_focused: c(spec.ui.border_focused),
        selection: c(spec.ui.selection),
        text_selection: c(spec.ui.text_selection_bg),
        hover: c(spec.ui.hover),
        accent: c(spec.ui.accent),
        success: c(spec.status.success),
        warning: c(spec.status.warning),
        danger: c(spec.status.danger),
        info: c(spec.status.info),
        on_light,
        on_dark: c(spec.ui.on_button),
        on_button: c(spec.ui.on_button),
        button: c(spec.ui.button),
        button_hover: c(spec.ui.button_hover),
        on_accent: c(spec.ui.on_accent),
        disabled: c(spec.ui.disabled),
        ai: c(spec.status.ai),
        merged: c(spec.hosting.merged),
        chip_fg: c(spec.hosting.chip_fg),
        merge_ours: c(spec.merge.ours),
        merge_theirs: c(spec.merge.theirs),
        merge_base: c(spec.merge.base),
        merge_edit: c(spec.merge.edit),
        marker: c(spec.chrome.marker),
        on_bright: c(spec.chrome.on_bright),
        header_fg: c(spec.ui.header_fg),
        banner_bg: c(spec.chrome.banner_bg),
        banner_danger_bg: c(spec.chrome.banner_danger_bg),
        confirm_danger: c(spec.chrome.confirm_danger),
        pill_branch: c(spec.chrome.pill_branch),
        pill_onto: c(spec.chrome.pill_onto),
        dropdown_bg: c(spec.chrome.dropdown_bg),
        dropdown_hit: c(spec.chrome.dropdown_hit),
        action_edit: c(spec.chrome.action_edit),
        action_reset: c(spec.chrome.action_reset),
        tint_reset: c(spec.chrome.tint_reset),
        tint_danger: c(spec.chrome.tint_danger),
        tint_success: c(spec.chrome.tint_success),
        input_bg: c(spec.ui.input_rest),
        tb_bg: c(spec.chrome.toolbar_bg),
        tb_bg_hover: c(spec.chrome.toolbar_bg_hover),
        tb_arrow_bg: c(spec.chrome.toolbar_arrow_bg),
        tb_fg: c(spec.chrome.toolbar_fg),
        tb_disabled_bg: c(spec.chrome.disabled_button_bg),
        tb_disabled_fg: c(spec.chrome.toolbar_disabled_fg),
        toolbar: [
            c(spec.toolbar.undo),
            c(spec.toolbar.pull),
            c(spec.toolbar.push),
            c(spec.toolbar.branch),
            c(spec.toolbar.tag),
            c(spec.toolbar.stash),
            c(spec.toolbar.lfs),
            c(spec.toolbar.search),
        ],
        rgb_bg: spec.effective_bg().approx_rgb().unwrap_or((34, 36, 46)),
        diff: DiffColors {
            text: c(spec.ui.text),
            muted: c(spec.ui.muted),
            add_fg: c(spec.diff.add_fg),
            add_bg: c(spec.diff.add_bg),
            add_emph_bg: c(spec.diff.add_emph_bg),
            del_fg: c(spec.diff.del_fg),
            del_bg: c(spec.diff.del_bg),
            del_emph_bg: c(spec.diff.del_emph_bg),
            gutter_fg: c(spec.diff.gutter_fg),
            hunk_fg: c(spec.diff.hunk_fg),
            range_bg: c(spec.diff.range_bg),
        },
        minimap: MinimapColors {
            bg: c(spec.minimap.bg),
            view: c(spec.minimap.view),
            ink: c(spec.minimap.ink),
            add: c(spec.scrollbar.marks_add),
            del: c(spec.scrollbar.marks_del),
            modified: c(spec.scrollbar.marks_modified),
            cursor: c(spec.scrollbar.marks_cursor),
            track: c(spec.scrollbar.track),
        },
    }
}
