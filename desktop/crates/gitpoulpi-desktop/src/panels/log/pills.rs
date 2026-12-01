//! Ref pills in the Log's Ref column (the terminal UI's `ref_pills_for_commit` and its drawing).

use crate::zoom::zpx;
use gitpoulpi_core::domain::{Ref, RefKind};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use crate::theme::Skin;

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
    /// A tag that also exists on the remote.
    pub tag_remote: bool,
    /// How the remotes of a branch with extra push targets stand (the `⇉3` chip, `multi_remote`).
    pub multi_remote: Option<Vec<gitpoulpi_core::domain::RemoteTargetState>>,
}

/// Port of `ref_pills_for_commit`: the pills of the refs at `idxs`, most important first.
pub fn pills_for(refs: &[Ref], idxs: &[usize]) -> Vec<Pill> {
    let mut locals: Vec<(
        String,
        bool,
        Option<Vec<gitpoulpi_core::domain::RemoteTargetState>>,
    )> = Vec::new();
    let mut remotes: Vec<(String, String)> = Vec::new();
    let mut tags: Vec<(String, bool)> = Vec::new();
    for &i in idxs {
        let r = &refs[i];
        match &r.kind {
            RefKind::LocalBranch { name } => {
                locals.push((name.clone(), r.is_head, r.multi_remote.clone()))
            }
            RefKind::RemoteBranch { remote, name } => remotes.push((remote.clone(), name.clone())),
            RefKind::Tag { name } => tags.push((name.clone(), r.tag_where().is_some())),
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
            full: name.clone(),
            name,
            kind: PillKind::Local,
            checked_out: head,
            combined_remote: combined,
            tag_remote: false,
            multi_remote: multi_remote.filter(|t| !t.is_empty()),
        });
    }
    for (remote, name) in remotes {
        out.push(Pill {
            full: format!("{remote}/{name}"),
            name,
            kind: PillKind::Remote,
            checked_out: false,
            combined_remote: false,
            tag_remote: false,
            multi_remote: None,
        });
    }
    for (name, on_remote) in tags {
        out.push(Pill {
            full: name.clone(),
            name,
            kind: PillKind::Tag,
            checked_out: false,
            combined_remote: false,
            tag_remote: on_remote,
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
    if p.combined_remote {
        42.0
    } else {
        24.0
    }
}

/// What a click on the `+N` chip does.
pub type ChipClick = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;

/// A pill; `chip` is the `+N` chip's row number and click (`None`: the chip is only a label).
pub fn pill_element(
    p: &Pill,
    overflow: usize,
    lane: Hsla,
    skin: &Skin,
    chip: Option<(usize, ChipClick)>,
) -> impl IntoElement {
    let bg = skin.pill_bg(lane);
    let fg = skin.contrasting_fg(bg);
    let icon = |i: AssetIcon| Icon::new(i).size(zpx(12.0)).text_color(fg);
    let mut main = h_flex()
        .min_w_0()
        .h(zpx(18.0))
        .px(zpx(6.0))
        .gap(zpx(5.0))
        .items_center()
        .rounded(zpx(3.0))
        .bg(bg)
        .text_color(fg)
        .text_xs();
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
            .when(p.tag_remote, |d| d.child(icon(AssetIcon::ArrowUp))),
    };
    h_flex()
        .min_w_0()
        .gap(zpx(4.0))
        .items_center()
        .child(main)
        .when_some(p.multi_remote.as_ref(), |d, targets| {
            // The remotes badge: its own chip before `+n`, tinted by how the remotes stand.
            use gitpoulpi_app::multi_remote::{compact_form, health, Health};
            let tint = match health(targets) {
                Health::InSync => skin.success,
                Health::Pending => skin.warning,
                Health::Diverged => skin.danger,
            };
            d.child(
                div()
                    .debug_selector(|| "log-remotes-badge".to_string())
                    .flex_none()
                    .h(zpx(18.0))
                    .px(zpx(6.0))
                    .rounded(zpx(3.0))
                    .bg(tint)
                    .text_color(skin.contrasting_fg(tint))
                    .text_xs()
                    .flex()
                    .items_center()
                    .child(compact_form(targets)),
            )
        })
        .when(overflow > 0, |d| {
            let chip_el = div()
                .flex_none()
                .h(zpx(18.0))
                .px(zpx(6.0))
                .rounded(zpx(3.0))
                .bg(bg)
                .text_color(fg)
                .text_xs()
                .flex()
                .items_center()
                .child(format!("+{overflow}"));
            match chip {
                // A click opens the popup of the other refs (and is not a click on the pill under it).
                Some((ix, click)) => d.child(
                    chip_el
                        .id(("log-chip", ix))
                        .debug_selector(move || format!("log-chip-{ix}"))
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            click(window, cx)
                        }),
                ),
                None => d.child(chip_el),
            }
        })
}
