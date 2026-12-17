//! Ref pills in the Log's Ref column (the terminal UI's `ref_pills_for_commit` and its drawing).

use crate::zoom::zpx;
use gitpoulpi_app::refs_tree::RefRowKind;
use gitpoulpi_core::domain::TagWhere;
use gitpoulpi_core::domain::{Ref, RefKind, RemoteTargetState};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use crate::theme::Skin;
use crate::util::grab::Grab as _;

/// A pill's corner radius at 100 % (the pill, its `+N` chip and remotes badge, a row of the expanded refs).
pub const PILL_RADIUS: f32 = 3.0;

/// A pill's height at 100 % (the pill, its `+N` chip and remotes badge, a row of the expanded refs).
pub const PILL_HEIGHT: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillKind {
    Local,
    Remote,
    Tag,
}

/// A ref pill as `log_pills.rs::RefPill`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    pub name: String,
    /// The ref's full name as the Refs sidebar spells it (`remote/name` for a remote branch).
    pub full: String,
    pub kind: PillKind,
    pub checked_out: bool,
    /// A local branch whose remote twin points at the same commit shares its pill.
    pub combined_remote: bool,
    /// For a tag: where it lives (local only, on a remote only, both, at different commits), drawn as the
    /// terminal UI's marker after the tag icon; `None` for a branch, or a tag whose place is not known.
    pub tag_where: Option<TagWhere>,
    /// For a local branch with extra push targets: where each remote stands (the `⇉N` badge).
    pub multi_remote: Option<Vec<RemoteTargetState>>,
    /// Shown in advance (`general.optimistic_display`): drawn as pending until the real refs confirm it.
    pub pending: bool,
}

/// Port of `ref_pills_for_commit`: the pills of the refs at `idxs`, most important first.
pub fn pills_for(refs: &[Ref], idxs: &[usize]) -> Vec<Pill> {
    let mut locals: Vec<(String, bool, Option<Vec<RemoteTargetState>>)> = Vec::new();
    let mut remotes: Vec<(String, String)> = Vec::new();
    let mut tags: Vec<(String, Option<TagWhere>)> = Vec::new();
    for &i in idxs {
        let r = &refs[i];
        match &r.kind {
            RefKind::LocalBranch { name } => {
                locals.push((name.clone(), r.is_head, r.multi_remote.clone()))
            }
            RefKind::RemoteBranch { remote, name } => remotes.push((remote.clone(), name.clone())),
            RefKind::Tag { name } => tags.push((name.clone(), r.tag_where())),
        }
    }
    let mut out = Vec::new();
    for (name, head, multi_remote) in locals {
        let combined = match remotes.iter().position(|(_, n)| *n == name) {
            Some(p) => {
                remotes.remove(p);
                true
            }
            None => false,
        };
        out.push(Pill {
            pending: crate::pending_refs::is_pending(RefRowKind::Local, &name, combined),
            full: name.clone(),
            name,
            kind: PillKind::Local,
            checked_out: head,
            combined_remote: combined,
            tag_where: None,
            multi_remote,
        });
    }
    for (remote, name) in remotes {
        out.push(Pill {
            full: format!("{remote}/{name}"),
            pending: crate::pending_refs::is_pending(RefRowKind::Remote, &name, false),
            name,
            kind: PillKind::Remote,
            checked_out: false,
            combined_remote: false,
            tag_where: None,
            multi_remote: None,
        });
    }
    for (name, tag_where) in tags {
        out.push(Pill {
            full: name.clone(),
            pending: crate::pending_refs::is_pending(RefRowKind::Tag, &name, false),
            name,
            kind: PillKind::Tag,
            checked_out: false,
            combined_remote: false,
            tag_where,
            multi_remote: None,
        });
    }
    out.sort_by_key(|p| {
        let rank = match (p.kind, p.checked_out) {
            (PillKind::Local, true) => 0u8,
            (PillKind::Local, false) => 1,
            (PillKind::Remote, _) => 2,
            (PillKind::Tag, _) => 3,
        };
        (rank, p.name.clone())
    });
    out
}

/// Pixels a pill's icons take, for auto-fitting the Ref column.
pub fn icons_width(p: &Pill) -> f32 {
    let marker = if p.tag_where.is_some() { 14.0 } else { 0.0 };
    marker + if p.combined_remote { 42.0 } else { 24.0 }
}

/// What a click on the `+N` chip does.
pub type ChipClick = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;

/// What a ref carried over the `+N` chip does: the chip's bounds and the pointer.
pub type ChipDragOver = std::rc::Rc<
    dyn Fn(
        gpui_kit::Bounds<gpui_kit::Pixels>,
        gpui_kit::Point<gpui_kit::Pixels>,
        &mut gpui_kit::Window,
        &mut gpui_kit::App,
    ),
>;

/// The remotes badge text (`⇉N`) of a pill when it fits `cells` of the Ref column, as the terminal UI's
/// `ref_pill_spans` decides: the name keeps its room first, the badge is the first thing dropped.
pub fn remotes_badge(p: &Pill, overflow: usize, cells: usize) -> Option<String> {
    use gitpoulpi_app::multi_remote as mr;
    let width = crate::settings::layout::width_of;
    let targets = p.multi_remote.as_deref().filter(|t| !t.is_empty())?;
    let badge = mr::compact_form(targets);
    // A space, the check mark and its space, the name, a space, the icons and a space (the terminal's
    // `base_chrome`), then the `+n` chip's own cells.
    let icons = if p.combined_remote { 3 } else { 1 };
    let overflow_chrome = if overflow == 0 {
        0
    } else {
        width(&format!("+{overflow}")) + 3
    };
    let base = 1 + if p.checked_out { 2 } else { 0 } + 1 + icons + 1 + overflow_chrome;
    (base + width(&badge) + 3 + width(&p.name) <= cells).then_some(badge)
}

/// A pill; `chip` is the `+N` chip's row number, click and what a ref carried over it does (`None`: the chip
/// is only a label); `badge` the
/// remotes badge (`⇉N`) drawn after it, in the colour of the branch's remotes health.
pub fn pill_element(
    p: &Pill,
    overflow: usize,
    lane: Hsla,
    skin: &Skin,
    chip: Option<(usize, ChipClick, ChipDragOver)>,
    badge: Option<String>,
) -> impl IntoElement {
    use gitpoulpi_app::multi_remote as mr;
    let tint = p.multi_remote.as_deref().map(|t| match mr::health(t) {
        mr::Health::InSync => skin.success,
        mr::Health::Pending => skin.warning,
        mr::Health::Diverged => skin.danger,
    });
    let bg = skin.pill_bg(lane);
    let fg = skin.contrasting_fg(bg);
    // A Log row's pill (its chip is live): its body is named for tests (the expanded refs start there).
    let body = chip.as_ref().map(|(ix, _, _)| *ix);
    let main = with_label(
        h_flex()
            .when_some(body, |d, ix| {
                d.debug_selector(move || format!("log-pill-body-{ix}"))
            })
            // Shown in advance: italic and dimmed until the real refs confirm it (the terminal UI's style).
            .when(p.pending, |d| d.italic().opacity(0.6))
            .min_w_0()
            .h(zpx(PILL_HEIGHT))
            .px(zpx(6.0))
            .gap(zpx(5.0))
            .items_center()
            .rounded(zpx(PILL_RADIUS))
            .bg(bg)
            .text_color(fg)
            .text_xs(),
        p,
        fg,
    );
    h_flex()
        .min_w_0()
        .gap(zpx(4.0))
        .items_center()
        .child(main)
        .when_some(badge.zip(tint), |d, (text, tint)| {
            d.child(
                div()
                    .id("log-remotes-badge")
                    .debug_selector(|| "log-remotes-badge".to_string())
                    .flex_none()
                    .h(zpx(18.0))
                    .px(zpx(6.0))
                    .rounded(zpx(PILL_RADIUS))
                    .bg(tint)
                    .text_color(skin.contrasting_fg(tint))
                    .text_xs()
                    .flex()
                    .items_center()
                    .child(text),
            )
        })
        .when(overflow > 0, |d| {
            let chip_el = div()
                .flex_none()
                .h(zpx(18.0))
                .px(zpx(6.0))
                .rounded(zpx(PILL_RADIUS))
                .bg(bg)
                .text_color(fg)
                .text_xs()
                .flex()
                .items_center()
                .child(format!("+{overflow}"));
            match chip {
                // A click opens the popup of the other refs (and is not a click on the pill under it).
                Some((ix, click, over)) => d.child(
                    chip_el
                        .id(("log-chip", ix))
                        .debug_selector(move || format!("log-chip-{ix}"))
                        .point_hover()
                        // A ref carried over the chip opens the popup, so its rows can take the drop.
                        .on_drag_move::<crate::panels::refs::DraggedRef>(move |ev, window, cx| {
                            over(ev.bounds, ev.event.position, window, cx)
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            click(window, cx)
                        }),
                ),
                None => d.child(chip_el),
            }
        })
}

/// One row of a commit's expanded refs (the terminal UI's reveal popup rows, `popup_row_label_within`):
/// the pill's label on a band that fills the element it is in, in the pill's colour (`lit`: the
/// selection's, the keyboard's row, bold), with no frame and no `+N` chip. The row's own pill and every
/// row listed under it are drawn alike, its label where the pill has it.
pub fn band_element(p: &Pill, lane: Hsla, lit: bool, skin: &Skin) -> gpui_kit::Div {
    let bg = if lit {
        skin.selection
    } else {
        skin.pill_bg(lane)
    };
    let fg = skin.contrasting_fg(bg);
    with_label(
        h_flex()
            .when(p.pending, |d| d.italic().opacity(0.6))
            .size_full()
            .min_w_0()
            .overflow_hidden()
            // The pill's own padding: the label sits where the pill at rest has it.
            .px(zpx(6.0))
            .gap(zpx(5.0))
            .items_center()
            .bg(bg)
            .text_color(fg)
            .text_xs()
            .when(lit, |d| d.font_weight(FontWeight::BOLD)),
        p,
        fg,
    )
}

/// `main` with what a pill says, in its order: the checkout mark, the name and the type icon(s) (with a
/// tag's marker of where it lives), in `fg`. The column's pill and a row of the expanded list say it alike.
fn with_label(mut main: gpui_kit::Div, p: &Pill, fg: Hsla) -> gpui_kit::Div {
    let icon = |i: AssetIcon| Icon::new(i).size(zpx(12.0)).text_color(fg);
    if p.checked_out {
        main = main.child(
            div()
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .child("\u{2713}"),
        );
    }
    main = main.child(
        div()
            .min_w_0()
            .truncate()
            .when(p.checked_out, |d| d.font_weight(FontWeight::BOLD))
            .child(p.name.clone()),
    );
    main = match p.kind {
        PillKind::Local => main
            .child(icon(AssetIcon::Laptop))
            .when(p.combined_remote, |d| d.child(icon(AssetIcon::Globe))),
        PillKind::Remote => main.child(icon(AssetIcon::Globe)),
        PillKind::Tag => main
            .child(icon(AssetIcon::Tag))
            // The marker of where the tag lives (`tag_where_ui::glyph` in the terminal UI), in the pill's
            // own colour as there.
            .when_some(p.tag_where, |d, w| {
                d.child(div().flex_none().child(crate::panels::refs::tag_glyph(w)))
            }),
    };
    main
}
