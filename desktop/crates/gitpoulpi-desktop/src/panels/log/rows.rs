//! One Log row: Ref pill, graph cells, message, author, date, SHA.

use crate::zoom::zpx;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use gitpoulpi_core::domain::FileStatus;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, StatefulInteractiveElement as _, Styled as _, WeakEntity,
};

use super::avatar;
use super::data::LogData;
use super::order::LogColumn;
use super::pills::{pill_element, pills_for};
use super::tips::with_tip;
use super::LogPanel;
use crate::graph::{
    band_h, band_top, ch, CommitLook, Entry, MergeLook, NodeLook, Palette, RowGraphic,
};
use crate::prefs::ColumnLayout;
use crate::strings;
use crate::theme::Skin;

/// Everything the row closure of the list needs; owned, so the closure can outlive `render`.
pub(super) struct RowsContext {
    pub me: WeakEntity<LogPanel>,
    pub data: LogData,
    pub selected: usize,
    pub layout: ColumnLayout,
    /// The columns shown, left to right, and in the `scroll` layout the row's width and how far it is
    /// scrolled.
    pub order: Vec<LogColumn>,
    pub content: Option<(f32, f32)>,
    pub palette: Palette,
    /// The commit whose pill cursor is on, and which pill (see `LogPanel::pill_cursor`).
    pub pill_cursor: Option<(gitpoulpi_core::domain::Oid, usize)>,
    /// The Changes column's numbers, as far as the daemon has answered.
    pub stats: Arc<
        std::collections::HashMap<gitpoulpi_core::domain::Oid, gitpoulpi_core::domain::CommitStat>,
    >,
    pub marked: Arc<HashSet<usize>>,
    pub matches: Arc<HashSet<usize>>,
    pub query_active: bool,
    pub more: bool,
    pub total: usize,
    /// The Date column's pattern (`date_time_format`).
    pub dates: gitpoulpi_app::dates::DateSettings,
    /// `ui.log_wip_counts_in_message`: the WIP row's counts go in its message while the Changes column is
    /// hidden.
    pub wip_counts_in_message: bool,
    /// The commit form's summary: the WIP row shows it, else `// WIP` (dimmed, italic).
    pub wip_summary: String,
    /// The WIP row's field (the Log's own list only; the commit column draws the summary as text).
    pub wip: Option<super::wip_field::WipCell>,
    /// The share of the lane colour a row is tinted with (`graph_lane_background = row_tint`), or none.
    pub tint: Option<f32>,
    /// `ui.avatars` and `ui.avatar_fallback`: where author avatars are drawn, and what stands in for a picture.
    pub avatars: gitpoulpi_config::AvatarPlacement,
    pub avatar_fallback: gitpoulpi_config::AvatarFallback,
    /// `desktop.ui.log_node_style`: how the graph draws a merge commit.
    pub node_style: gitpoulpi_config::MergeNodeStyle,
    /// `desktop.ui.log_commit_style`: how the graph draws the other commits while they hold no picture.
    pub commit_style: gitpoulpi_config::CommitNodeStyle,
    /// `ui.author_tooltip_avatar`: the author's tooltip shows the avatar beside the name and address.
    pub author_tooltip_avatar: bool,
    /// Where the authors' pictures come from (shared by the window's Log and its commit column).
    pub pictures: Arc<super::pictures::Pictures>,
    /// The rows are the commit column's: their menu adds the column's rows.
    pub in_column: Option<gpui_kit::FocusHandle>,
    /// The inline name box (a new branch or tag), on its commit's row.
    pub inline: Option<super::inline_name::InlineCell>,
    /// `ui.ref_connector`, when the Ref column sits right before the Graph column: the line from a pill
    /// to its commit's node.
    pub connector: bool,
    /// `ui.graph_ghost_ref`: a commit with no ref shows, while the pointer is on its row, the ref it is
    /// deduced to belong to as a faded pill.
    pub ghost_ref: bool,
    /// The row a reveal is flashing (drawn in the hover colour, even when selected).
    pub flash: Option<usize>,
    /// The Log's row under the pointer (`LogPanel::hover_row`): the ghost pill shows on it.
    pub hovered: Option<usize>,
    /// Where each multi-ref commit's Ref cell and pill were drawn, with its lane colour: the `+N` popup
    /// starts there (`ref_popup.rs`). The Log's own rows only.
    pub ref_cells: Option<super::ref_popup::RefCells>,
    /// The commit whose refs are expanded (the `+N` popup is open on it) and the pill its row shows: the
    /// popup draws that pill as its first row over the cell, which shows neither the pill nor its chip.
    pub expanded: Option<(gitpoulpi_core::domain::Oid, usize)>,
    /// The Changes column's width as drawn (the Log's snapped one, `ColumnState::changes_width`).
    pub changes_w: f32,
}

/// The group the hover of a Log row is known by (the ghost pill shows on it).
const ROW_GROUP: &str = "log-row-hover";

/// The text colour of a row a search or the author filter leaves out: `ui.muted` halfway to the
/// background, the terminal UI's `theme::log_dimmed_fg`, so it reads dimmer than the muted Author, Date
/// and SHA of a lit row. Every text column of such a row takes it; the graph and the pills keep theirs.
pub fn dimmed_text(skin: &Skin) -> Hsla {
    let m: gpui_kit::Rgba = skin.muted.into();
    let (r, g, b) = skin.rgb_bg;
    let half = |a: f32, bg: u8| (a + f32::from(bg) / 255.0) / 2.0;
    gpui_kit::Rgba {
        r: half(m.r, r),
        g: half(m.g, g),
        b: half(m.b, b),
        a: 1.0,
    }
    .into()
}

/// How the graph draws the commits: `ui.avatars` alone decides whether the commits hold their
/// authors' pictures (`graph`), else they are the small nodes `desktop.ui.log_commit_style` names (ring,
/// filled dot or ringed dot); `desktop.ui.log_node_style` is the merge commits' look (ringed dot, filled
/// dot, or the avatar, which needs `ui.avatars = graph` too and is the filled dot otherwise).
pub fn node_look(
    style: gitpoulpi_config::MergeNodeStyle,
    commit: gitpoulpi_config::CommitNodeStyle,
    avatars: gitpoulpi_config::AvatarPlacement,
) -> NodeLook {
    use gitpoulpi_config::{AvatarPlacement, CommitNodeStyle, MergeNodeStyle};
    let merge = match style {
        MergeNodeStyle::Ringed => MergeLook::Ringed,
        MergeNodeStyle::Dot => MergeLook::Dot,
        MergeNodeStyle::Avatar => MergeLook::Avatar,
    };
    let commit = match commit {
        CommitNodeStyle::Ring => CommitLook::Ring,
        CommitNodeStyle::Dot => CommitLook::Dot,
        CommitNodeStyle::Ringed => CommitLook::Ringed,
    };
    NodeLook::new(avatars == AvatarPlacement::Graph, merge).with_commit(commit)
}

/// `color`, noted under the selector `sel` builds (debug builds only: `weight::note_color`), so a
/// window test can read the colour a cell's text was drawn in.
fn noted(sel: impl FnOnce() -> String, color: Hsla) -> Hsla {
    #[cfg(debug_assertions)]
    crate::weight::note_color(&sel(), color);
    #[cfg(not(debug_assertions))]
    let _ = sel;
    color
}

/// The cells of one row that differ by kind.
struct Cells {
    ref_cell: gpui_kit::Div,
    graphic: Option<(RowGraphic, bool)>,
    message: gpui_kit::Div,
    author: String,
    /// The commit author (name, email) for the avatar.
    who: Option<(String, String, String)>,
    date: String,
    sha: String,
    /// The commit the Changes cell describes (none on the WIP and stash rows).
    commit: Option<gitpoulpi_core::domain::Oid>,
    /// The WIP row's change counts, when they go in the Changes column.
    changes: Option<gpui_kit::Div>,
    /// What each cell says on hover (empty on the WIP and stash rows).
    tips: super::tips::CellTips,
}

/// Where the WIP row's change counts go (the terminal UI's `log_table::wip::WipCountsAt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WipCountsAt {
    Message,
    ChangesColumn,
    Nowhere,
}

/// The Changes column, when shown, owns the WIP counts; otherwise they ride in the message when
/// `ui.log_wip_counts_in_message` is on (`crates/gitpoulpi-tui/src/log_table/wip.rs`, `wip_counts_at`).
pub fn wip_counts_at(order: &[LogColumn], in_message_setting: bool) -> WipCountsAt {
    if order.contains(&LogColumn::Changes) {
        WipCountsAt::ChangesColumn
    } else if in_message_setting {
        WipCountsAt::Message
    } else {
        WipCountsAt::Nowhere
    }
}

/// The marker bar at the Graph column's right edge of a tinted row, at 100 % zoom (the terminal UI's
/// raster `ROW_BAR_PX`); thin in pixels like the lanes. A column edge's lit line is as wide and covers it
/// (`util::splitter::edge_lit_width`).
const ROW_BAR_PX: f32 = crate::util::splitter::EDGE_LIT_PX;
/// The bar's alpha (the raster's `ROW_BAR_ALPHA`): the strength never fades it.
const ROW_BAR_ALPHA: f32 = 0.9;

/// The `row_tint` band of one row, inside its Graph cell (the terminal UI's raster): from the centre of
/// the row's node to the column's right edge in the lane colour at the strength's share, and a thin bar
/// at that edge in the lane colour. The lanes left of the node keep the plain background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    /// Where the band starts, from the Graph cell's left edge.
    pub from_x: f32,
    pub band: gpui_kit::Hsla,
    pub bar: gpui_kit::Hsla,
    /// The bar's width.
    pub bar_w: f32,
}

/// The tint of a row (`graph_lane_background = row_tint`); `None` with the tints off, on a row without a
/// graph, on a row without a node (lanes only) or when the node is past the column's width (`graph_w`).
pub(super) fn band_of(
    tint: Option<f32>,
    graphic: Option<&RowGraphic>,
    palette: &Palette,
    graph_w: f32,
) -> Option<Tint> {
    let (k, g) = tint.zip(graphic)?;
    let from_x = g.node_x().filter(|x| *x < graph_w)?;
    let lane = g.lane_color(palette);
    Some(Tint {
        from_x,
        band: lane.opacity(k),
        bar: lane.opacity(ROW_BAR_ALPHA),
        bar_w: crate::zoom::scale(ROW_BAR_PX).round().max(1.0),
    })
}

/// One edge of a stretch of a row's selection and hover band: measured from the row's left edge, or,
/// past the Message column (whose width follows the window), from its right edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Edge {
    Left(f32),
    Right(f32),
}

/// One stretch of a row's selection and hover band; `at_node` for the one starting at the node's centre
/// in the Graph column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stretch {
    pub from: Edge,
    pub to: Edge,
    pub at_node: bool,
}

/// Where a row's selection and hover band goes, column by column in the shown `order`: never over the
/// Ref column, which keeps the plain background beside its pills, and in the Graph column only from the
/// row's node centre (`node_x`) rightwards, as the row tint does (the plain disc under the circle keeps
/// its inside plain; the terminal UI's raster: "the lanes to its left keep the plain background"). The
/// whole Graph column on a row without a node or with the node past the column. Every other column is
/// highlighted across its width; neighbouring highlighted columns make one stretch.
pub(super) fn highlight_stretches(
    order: &[LogColumn],
    l: &ColumnLayout,
    changes_w: f32,
    node_x: Option<f32>,
) -> Vec<Stretch> {
    // (width, None for the Message column; highlighted; the stretch from the node)
    let mut segs: Vec<(Option<f32>, bool, bool)> = Vec::new();
    for c in order {
        match c {
            LogColumn::Ref => segs.push((Some(l.ref_w), false, false)),
            LogColumn::Graph => match node_x.filter(|x| *x > 0.0 && *x < l.graph_w) {
                Some(x) => {
                    segs.push((Some(x), false, false));
                    segs.push((Some(l.graph_w - x), true, true));
                }
                None => segs.push((Some(l.graph_w), true, false)),
            },
            LogColumn::Message => segs.push((None, true, false)),
            LogColumn::Author => segs.push((Some(l.author_w), true, false)),
            LogColumn::Date => segs.push((Some(l.date_w), true, false)),
            LogColumn::Sha => segs.push((Some(l.sha_w), true, false)),
            LogColumn::Changes => segs.push((Some(changes_w), true, false)),
        }
    }
    // The edge before segment `i` (`segs.len()`: the row's right edge).
    let edge = |i: usize| -> Edge {
        let before = &segs[..i];
        if before.iter().all(|s| s.0.is_some()) && i < segs.len() {
            Edge::Left(before.iter().filter_map(|s| s.0).sum())
        } else if segs[i..].iter().all(|s| s.0.is_some()) {
            Edge::Right(segs[i..].iter().filter_map(|s| s.0).sum())
        } else {
            Edge::Left(before.iter().filter_map(|s| s.0).sum())
        }
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < segs.len() {
        if !segs[i].1 {
            i += 1;
            continue;
        }
        let start = i;
        while i < segs.len() && segs[i].1 {
            i += 1;
        }
        out.push(Stretch {
            from: edge(start),
            to: edge(i),
            at_node: segs[start].2,
        });
    }
    out
}

/// The faded pill naming the ref a commit with no ref of its own belongs to; its tooltip says which ref
/// and what kind (the terminal UI's `log_pills::ghost_pill_spans`: muted italic text on the lane's pill
/// colour faded towards the background, struck through for a branch only a merge subject still names).
/// The Log draws it only while `ghost_ref::ghost_shows` says so (`by_group`: false); the commit column's
/// rows, which keep no hover of their own, draw it hidden until their row is hovered. It takes no click
/// of its own: a press on it is the row's (selects the commit, right click its commit menu).
fn ghost_pill(
    g: &gitpoulpi_app::graph::ghost_ref::GhostRef,
    ci: usize,
    lane: gpui_kit::Hsla,
    skin: &Skin,
    by_group: bool,
) -> AnyElement {
    let deleted = g.deleted_in.is_some();
    let icon = if g.remote.is_some() {
        AssetIcon::Globe
    } else {
        AssetIcon::Laptop
    };
    let sel = format!("log-ghost-{ci}");
    let fill = crate::weight::note_color(&sel, skin.ghost_pill_bg(lane));
    let pill = h_flex()
        .id(("log-ghost", ci))
        .debug_selector(move || sel.clone())
        .min_w_0()
        .h(zpx(18.0))
        .px(zpx(6.0))
        .gap(zpx(5.0))
        .items_center()
        .rounded(zpx(3.0))
        .bg(fill)
        .text_color(skin.muted)
        .text_xs()
        .italic()
        // The terminal UI strikes the whole pill through.
        .when(deleted, |d| d.line_through())
        .when(by_group, |d| {
            d.opacity(0.0).group_hover(ROW_GROUP, |d| d.opacity(1.0))
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(deleted, |d| d.line_through())
                .child(g.name.clone()),
        )
        .child(Icon::new(icon).size(zpx(12.0)).text_color(skin.muted));
    with_tip(pill, g.tooltip()).into_any_element()
}

impl RowsContext {
    /// `el` with the author's tooltip: the name and address, and the avatar beside them when
    /// `ui.author_tooltip_avatar` is on.
    fn author_tip<E: gpui_kit::StatefulInteractiveElement + IntoElement>(
        &self,
        el: E,
        tip: String,
        name: &str,
        email: &str,
        sha: &str,
    ) -> AnyElement {
        let pic = self.author_tooltip_avatar.then(|| super::tips::AuthorPic {
            name: name.to_string(),
            email: email.to_string(),
            sha: sha.to_string(),
            fallback: self.avatar_fallback,
            pictures: self.pictures.clone(),
        });
        super::tips::with_author_tip(el, tip, pic).into_any_element()
    }

    pub fn render(&self, range: Range<usize>, cx: &mut App) -> Vec<AnyElement> {
        let below = self.total.saturating_sub(range.end);
        let visible = range.len();
        if self.more && below <= LogPanel::lookahead(visible) {
            let me = self.me.clone();
            cx.defer(move |cx| {
                let _ = me.update(cx, |this, cx| this.load_more(below, visible, cx));
            });
        }
        // The Changes column asks for the commits on screen only, and only while it is shown.
        if self.order.contains(&LogColumn::Changes) {
            let entries = self.data.layout.entries();
            let ids: Vec<_> = range
                .clone()
                .filter_map(|ix| match entries.get(ix) {
                    Some(Entry::Commit(ci)) => self.data.nodes.get(*ci).map(|n| n.id),
                    _ => None,
                })
                .collect();
            let me = self.me.clone();
            cx.defer(move |cx| {
                let _ = me.update(cx, |this, cx| this.request_stats(ids, cx));
            });
        }
        let skin = cx.global::<Skin>().clone();
        let family = super::cell_text::family(cx);
        let rows = range.map(|ix| self.row(ix, &skin, &family)).collect();
        self.pictures.flush(&self.me, cx);
        rows
    }

    fn row(&self, ix: usize, skin: &Skin, family: &gpui_kit::SharedString) -> AnyElement {
        let cursor = ix == self.selected;
        let selected = cursor || self.marked.contains(&ix);
        let dim = self.query_active && !self.matches.contains(&ix);
        let entries = self.data.layout.entries();
        let entry = entries[ix];
        let me = self.me.clone();
        let me_menu = self.me.clone();
        let in_column = self.in_column.clone();
        let in_column_menu = in_column.clone();
        let l = self.layout;
        let cells = match entry {
            Entry::Commit(ci) => self.commit_cells(entry, ci, ix, dim, skin),
            Entry::Wip => self.wip_cells(entry, skin),
            Entry::Stash(si) => self.stash_cells(entry, si, skin),
        };
        // A faint band of the row's own lane colour inside the Graph column only, from the node to the
        // column's right edge, with the edge bar (the terminal UI's raster); the lanes are drawn over it.
        let tint = band_of(
            self.tint,
            cells.graphic.as_ref().map(|(g, _)| g),
            &self.palette,
            l.graph_w,
        );
        let look = node_look(self.node_style, self.commit_style, self.avatars);
        // The node's centre and outer radius in the Graph cell: the plain disc under the circle; the
        // selection and hover bands start at the centre, as the tint does, and go around the circle.
        let node = cells.graphic.as_ref().and_then(|(g, _)| {
            g.node_x()
                .filter(|x| *x < l.graph_w)
                .zip(g.node_outer_r(look))
        });
        let stretches = highlight_stretches(&self.order, &l, self.changes_w, node.map(|(x, _)| x));
        let in_author = self.avatars == gitpoulpi_config::AvatarPlacement::Author;
        let graph_cell = {
            // The row's own box, in the clip box below that reaches `OVERLAP` past the row on each side
            // so the lanes can run into the neighbouring rows (`graph::OVERLAP`).
            let el = div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(crate::graph::OVERLAP))
                .h(px(ch()))
                .when_some(tint, |d, t| {
                    d.child(
                        div()
                            .debug_selector(move || format!("log-tint-{ix}"))
                            .absolute()
                            .top(px(band_top()))
                            .h(px(band_h()))
                            .left(px(t.from_x))
                            .right_0()
                            .bg(t.band),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("log-tint-bar-{ix}"))
                            .absolute()
                            .top(px(band_top()))
                            .h(px(band_h()))
                            .right_0()
                            .w(px(t.bar_w))
                            .bg(t.bar),
                    )
                })
                // Inside the circle is the plain background: a disc of it under the circle hides the tint
                // (and a highlight of the whole row) there, so a hollow ring stays hollow.
                .when_some(node, |d, (x, r)| {
                    let sel = move || format!("log-node-mask-{ix}");
                    d.child(
                        div()
                            .debug_selector(sel)
                            .absolute()
                            .left(px(x - r))
                            .top(px(ch() / 2.0 - r))
                            .size(px(2.0 * r))
                            .rounded_full()
                            .bg(noted(sel, skin.bg)),
                    )
                });
            let el = match cells.graphic {
                Some((graphic, connector)) => {
                    let palette = self.palette.clone();
                    // Avatars in the commit circles: the nodes grow and the picture sits inside.
                    let circle = graphic.avatar_circle(look);
                    let avatar =
                        circle
                            .zip(cells.who.as_ref())
                            .map(|((cx, cy, d), (n, e, sha))| {
                                // The author's name and address on hover, as the Author column's cell.
                                let dot = div()
                                    .id(("log-graph-avatar-tip", ix))
                                    .debug_selector(move || format!("log-avatar-graph-{ix}"))
                                    .absolute()
                                    .left(px(cx - d / 2.0))
                                    .top(px(cy - d / 2.0))
                                    .child(avatar::avatar(
                                        &avatar::Who {
                                            name: n,
                                            email: e,
                                            sha,
                                        },
                                        ix,
                                        self.avatar_fallback,
                                        d,
                                        skin,
                                        &self.pictures,
                                    ));
                                match cells.tips.author.clone() {
                                    Some(tip) => self.author_tip(dot, tip, n, e, sha),
                                    None => dot.into_any_element(),
                                }
                            });
                    el.child(
                        gpui_kit::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                graphic.paint(window, bounds, ix, connector, look, &palette)
                            },
                        )
                        .size_full(),
                    )
                    .children(avatar)
                }
                None => el,
            };
            div()
                .debug_selector(move || format!("log-graph-{ix}"))
                .w(px(l.graph_w))
                .flex_none()
                .h_full()
                .relative()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(-crate::graph::OVERLAP))
                        .bottom(px(-crate::graph::OVERLAP))
                        .overflow_hidden()
                        .child(el),
                )
        };
        // A left-out row draws every text column in the dimmed colour (the Message's is set in
        // `commit_cells`).
        // A selected row is brighter, never bolder: its Author, Date and SHA take the text colour.
        let text_fg = if dim {
            dimmed_text(skin)
        } else if selected {
            skin.text
        } else {
            skin.muted
        };
        let (cell_size, cell_weight) = (super::cell_text::size_now(), super::cell_text::weight());
        let who = cells.who.clone();
        let text_cell = |name: &'static str, text: String, width: f32, tip: Option<String>| {
            let cell = div()
                .id((name, ix))
                .debug_selector(move || format!("{name}-{ix}"))
                .w(px(width))
                .flex_none()
                .px_2()
                .truncate()
                .text_color(noted(|| format!("{name}-{ix}"), text_fg))
                // The explicit style the column fit measures with (`cell_text`).
                .font_family(family.clone())
                .text_size(cell_size)
                .font_weight(cell_weight)
                .children(
                    (cursor && name == "log-sha-tip")
                        .then(|| crate::weight::text_probe("log-sha-text"))
                        .flatten(),
                )
                .child(text);
            match (tip, who.as_ref().filter(|_| name == "log-author-tip")) {
                (Some(tip), Some((n, e, sha))) => self.author_tip(cell, tip, n, e, sha),
                (Some(tip), None) => with_tip(cell, tip).into_any_element(),
                (None, _) => cell.into_any_element(),
            }
        };
        let (selection, hover) = (skin.selection, skin.hover);
        // Each column's cell, laid out in the order the user chose (a hidden column has none).
        let changes_cell = match (cells.commit, cells.changes) {
            (Some(oid), _) => super::stats::cell(
                self.stats.get(&oid),
                self.changes_w,
                skin,
                dim.then(|| noted(|| format!("log-changes-text-{ix}"), text_fg)),
            ),
            (None, Some(counts)) => div()
                .w(px(self.changes_w))
                .flex_none()
                .px_2()
                .flex()
                .items_center()
                .child(counts.debug_selector(|| "log-wip-counts-changes".into())),
            (None, None) => div().w(px(self.changes_w)).flex_none(),
        };
        let changes_cell = {
            let cell = changes_cell.id(("log-changes-tip", ix));
            match cells.tips.changes.clone() {
                Some(tip) => with_tip(cell, tip).into_any_element(),
                None => cell.into_any_element(),
            }
        };
        // The selected row's text style, for the window tests (debug builds only).
        let message = cells.message.children(
            cursor
                .then(|| crate::weight::text_probe("log-message-text"))
                .flatten(),
        );
        let message_cell = match cells.tips.message.clone() {
            Some(tip) => with_tip(
                div()
                    .id(("log-message-tip", ix))
                    .debug_selector(move || format!("log-message-tip-{ix}"))
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(message),
                tip,
            )
            .into_any_element(),
            None => message.into_any_element(),
        };
        // The inline name box takes the Ref cell of its row (over the pills), and its refusal the message.
        let inline = self
            .inline
            .as_ref()
            .filter(|c| c.row == ix && self.in_column.is_none());
        // The refusal is said from the Message column to the row's end (`inline_error_rect`).
        let refusal = inline.and_then(|c| c.error.clone()).map(|why| {
            let before: f32 = self
                .order
                .iter()
                .take_while(|c| **c != LogColumn::Message)
                .map(|c| match c {
                    LogColumn::Ref => l.ref_w,
                    LogColumn::Graph => l.graph_w,
                    LogColumn::Author => l.author_w,
                    LogColumn::Date => l.date_w,
                    LogColumn::Sha => l.sha_w,
                    LogColumn::Changes => self.changes_w,
                    LogColumn::Message => 0.0,
                })
                .sum();
            div()
                .debug_selector(move || format!("log-inline-error-{ix}"))
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(before))
                .right_0()
                .px_2()
                .flex()
                .items_center()
                .bg(skin.bg)
                .text_color(skin.danger)
                .truncate()
                .child(why)
        });
        let ref_cell = match inline {
            Some(c) => {
                use gpui_kit::component::input::Input;
                use gpui_kit::component::Sizable as _;
                let (me_ok, me_esc) = (self.me.clone(), self.me.clone());
                h_flex()
                    .id(("log-inline-name", ix))
                    .debug_selector(|| "log-inline-name".into())
                    .key_context(super::inline_name::CONTEXT)
                    .w(px(l.ref_w))
                    .flex_none()
                    .h_full()
                    .px(zpx(2.0))
                    .items_center()
                    .on_action(move |_: &super::inline_name::InlineConfirm, _, cx| {
                        let _ = me_ok.update(cx, |this, cx| this.confirm_inline_name(cx));
                    })
                    .on_action(move |_: &super::inline_name::InlineCancel, window, cx| {
                        let _ = me_esc.update(cx, |this, cx| this.end_inline_name(window, cx));
                    })
                    // A click in the box is the field's, not the row's.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(zpx(20.0))
                            .flex()
                            .items_center()
                            .bg(skin.input_bg)
                            .border_1()
                            .border_color(if c.error.is_some() {
                                skin.danger
                            } else {
                                skin.border_focused
                            })
                            .child(
                                Input::new(&c.input)
                                    .xsmall()
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    )
                    .child({
                        // After the box painted (so it has a layout): the caret after the typed name.
                        let (input, pending) = (c.input.clone(), c.caret_end.clone());
                        gpui_kit::canvas(
                            |_, _, _| {},
                            move |_, _, window, cx| {
                                if !pending.get() || input.read(cx).text_bounds().is_none() {
                                    return;
                                }
                                pending.set(false);
                                input.update(cx, |s, cx| {
                                    s.set_cursor_position(
                                        gpui_kit::component::input::Position::new(0, u32::MAX),
                                        window,
                                        cx,
                                    )
                                });
                                window.refresh();
                            },
                        )
                        .absolute()
                        .size_0()
                    })
                    .into_any_element()
            }
            None => cells
                .ref_cell
                .debug_selector(move || format!("log-ref-cell-{ix}"))
                .w(px(l.ref_w))
                .flex_none()
                .h_full()
                .into_any_element(),
        };
        let mut parts: [Option<gpui_kit::AnyElement>; 7] = [
            Some(ref_cell),
            Some(graph_cell.into_any_element()),
            Some(message_cell),
            Some(match cells.who.as_ref().filter(|_| in_author) {
                // A round picture at the start of the Author column.
                Some((n, e, sha)) => {
                    let cell = h_flex()
                        .id(("log-author-tip", ix))
                        .debug_selector(move || format!("log-author-tip-{ix}"))
                        .w(px(l.author_w))
                        .flex_none()
                        .px_2()
                        .gap_1p5()
                        .items_center()
                        .overflow_hidden()
                        .text_color(noted(|| format!("log-author-tip-{ix}"), text_fg))
                        .font_family(family.clone())
                        .text_size(cell_size)
                        .font_weight(cell_weight)
                        .child(
                            div()
                                .debug_selector(move || format!("log-avatar-author-{ix}"))
                                // The picture fades with the row's text, as the terminal UI's.
                                .when(dim, |d| d.opacity(0.5))
                                .child(avatar::avatar(
                                    &avatar::Who {
                                        name: n,
                                        email: e,
                                        sha,
                                    },
                                    ix,
                                    self.avatar_fallback,
                                    crate::zoom::scale(16.0),
                                    skin,
                                    &self.pictures,
                                )),
                        )
                        .child(div().flex_1().min_w_0().truncate().child(cells.author));
                    match cells.tips.author.clone() {
                        Some(tip) => self.author_tip(cell, tip, n, e, sha),
                        None => cell.into_any_element(),
                    }
                }
                None => text_cell(
                    "log-author-tip",
                    cells.author,
                    l.author_w,
                    cells.tips.author.clone(),
                ),
            }),
            Some(text_cell(
                "log-date-tip",
                cells.date,
                l.date_w,
                cells.tips.date.clone(),
            )),
            Some(text_cell(
                "log-sha-tip",
                cells.sha,
                l.sha_w,
                cells.tips.sha.clone(),
            )),
            Some(
                div()
                    .debug_selector(move || format!("log-changes-{ix}"))
                    .child(changes_cell)
                    .into_any_element(),
            ),
        ];
        let ordered: Vec<gpui_kit::AnyElement> = self
            .order
            .iter()
            .filter_map(|c| {
                let slot = match c {
                    LogColumn::Ref => 0,
                    LogColumn::Graph => 1,
                    LogColumn::Message => 2,
                    LogColumn::Author => 3,
                    LogColumn::Date => 4,
                    LogColumn::Sha => 5,
                    LogColumn::Changes => 6,
                };
                parts[slot].take()
            })
            .collect();
        // The Log's own rows tell it where the pointer is: the ghost pill of the row under it, and the `+N`
        // popup of a multi-ref Ref cell under it (`LogPanel::pointer_on_row`).
        let tracked = self.in_column.is_none().then(|| {
            let commit = match entry {
                Entry::Commit(ci) => self.data.nodes.get(ci).map(|n| n.id),
                _ => None,
            };
            (self.me.clone(), self.me.clone(), commit)
        });
        h_flex()
            .id(("row", ix))
            .group(ROW_GROUP)
            .when_some(tracked, |d, (me_move, me_leave, commit)| {
                d.on_mouse_move(move |ev: &gpui_kit::MouseMoveEvent, _, cx| {
                    let (at, held) = (ev.position, ev.pressed_button.is_some());
                    let _ = me_move.update(cx, |l, cx| l.pointer_on_row(ix, commit, at, held, cx));
                })
                .on_hover(move |hovered, window, cx| {
                    if *hovered {
                        return;
                    }
                    let at = window.mouse_position();
                    let _ = me_leave.update(cx, |l, cx| l.pointer_left_row(ix, at, cx));
                })
            })
            .debug_selector(move || format!("log-row-{ix}"))
            .w_full()
            .when_some(self.content, |d, (w, x)| d.w(px(w)).ml(px(-x)))
            .h(px(ch()))
            .flex_none()
            .items_center()
            // The selection and hover bands, under the cells, as tall as a compact row and centred on it,
            // leaving out the Ref column and the lanes left of the node (`highlight_stretches`).
            .relative()
            .children(stretches.into_iter().enumerate().map(|(k, st)| {
                let piece = div()
                    .absolute()
                    .top(px(band_top()))
                    .h(px(band_h()))
                    .when(selected, |d| d.bg(selection))
                    .when(!selected, |d| d.group_hover(ROW_GROUP, |d| d.bg(hover)));
                let piece = match (st.from, st.to) {
                    (Edge::Left(a), Edge::Left(b)) => piece.left(px(a)).w(px(b - a)),
                    (Edge::Left(a), Edge::Right(b)) => piece.left(px(a)).right(px(b)),
                    (Edge::Right(a), Edge::Right(b)) => piece.right(px(b)).w(px(a - b)),
                    (Edge::Right(_), Edge::Left(_)) => piece,
                };
                if st.at_node {
                    piece.debug_selector(move || format!("log-band-{ix}"))
                } else {
                    piece.debug_selector(move || format!("log-band-{ix}-{k}"))
                }
            }))
            // A revealed row flashes in the hover colour even when selected (the terminal UI's rule:
            // revealing the selected HEAD would show nothing otherwise).
            .when(self.flash == Some(ix), |d| {
                d.relative().bg(hover).child(
                    div()
                        .absolute()
                        .debug_selector(move || format!("log-flash-{ix}")),
                )
            })
            .on_click({
                let me = me.clone();
                move |ev: &ClickEvent, window, cx| {
                    let mods = ev.modifiers();
                    let _ = me.update(cx, |this, cx| {
                        this.click_row_in(ix, mods, in_column.clone(), window, cx)
                    });
                }
            })
            .on_mouse_down(
                MouseButton::Right,
                move |ev: &MouseDownEvent, window, cx| {
                    let at = ev.position;
                    // Asked before the Log is updated: the window state reads the Log too.
                    let palette =
                        crate::commands::context::window_state(window, cx).palette_context();
                    let _ = me_menu.update(cx, |this, cx| {
                        this.open_menu_on_in(ix, at, palette, in_column_menu.clone(), window, cx)
                    });
                },
            )
            .children(ordered)
            .when_some(refusal, |d, r| d.relative().child(r))
            .into_any_element()
    }

    /// `ix` is the row: the Message's colour is noted under it, as the other cells' are.
    fn commit_cells(&self, entry: Entry, ci: usize, ix: usize, dim: bool, skin: &Skin) -> Cells {
        let node = &self.data.nodes[ci];
        let graphic = self.data.layout.graphic(entry);
        let lane = graphic
            .as_ref()
            .map(|g| g.lane_color(&self.palette))
            .unwrap_or(skin.muted);
        let pills = self
            .data
            .refs_by_commit
            .get(&node.id)
            .map(|i| pills_for(&self.data.refs, i))
            .unwrap_or_default();
        let has_pill = !pills.is_empty();
        // The pill cursor on this commit shows its pill in the Ref column (else the first one).
        let cursor = self
            .pill_cursor
            .filter(|(oid, _)| *oid == node.id)
            .map(|(_, i)| i)
            .filter(|i| *i < pills.len());
        let shown = (!pills.is_empty()).then(|| cursor.unwrap_or(0));
        let connector = self.connector;
        // `ui.graph_ghost_ref`: the deduced ref, faded, shown while the pointer is on the row, a reveal
        // flashes it or the row is the selected one, never while an inline name box is open (the shared
        // `ghost_shows`, the selected row counting as hovered: on the desktop the selection shows it too).
        // The commit column's rows keep no hover of their own: there it stays hidden until the row is
        // hovered.
        let by_group = self.in_column.is_some();
        let row_hovered =
            by_group || self.hovered == Some(ix) || self.flash == Some(ix) || ix == self.selected;
        let ghost = gitpoulpi_app::graph::ghost_ref::ghost_shows(
            self.ghost_ref,
            row_hovered,
            self.inline.is_some(),
            has_pill,
        )
        .then(|| self.data.ghost_for(ci))
        .flatten()
        .map(|g| ghost_pill(g, ci, lane, skin, by_group));
        // Where a multi-ref commit's Ref cell (`pill`: its pill, inside the cursor frame) is drawn: its
        // `+N` popup starts there.
        let probe = |pill: bool| {
            self.ref_cells
                .clone()
                .filter(|_| pills.len() > 1)
                .map(|cells| {
                    let commit = node.id;
                    gpui_kit::canvas(
                        move |bounds, _, _| {
                            let mut cells = cells.borrow_mut();
                            let at = cells.entry(commit).or_insert(super::ref_popup::RefCellAt {
                                cell: bounds,
                                pill: None,
                                lane,
                                ci,
                            });
                            if pill {
                                at.pill = Some(bounds.origin);
                            } else {
                                at.cell = bounds;
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                })
        };
        let cell_probe = probe(false);
        // The refs a drop on the row's pill can mean (the drop asks which when several can take it).
        let row_targets: Vec<crate::ref_target::RefTarget> =
            pills.iter().map(super::ref_menu::target_of).collect();
        // The commit's refs are expanded: the list (`ref_popup.rs`) draws the row's own pill as its first
        // row, over the place the pill had. The cell keeps the pill in place but paints none of it (nor its
        // chip, nor the connector): where the chip was, a click still pins the list or closes it, as the
        // chip's does, when the list is narrower than the pill and its chip.
        let expanded = self
            .expanded
            .is_some_and(|(c, s)| c == node.id && s < pills.len() && pills.len() > 1);
        let ref_cell = h_flex()
            .items_center()
            .pl(zpx(4.0))
            .overflow_hidden()
            .when_some(shown.map(|i| (i, &pills[i])), |d, (i, p)| {
                let on_cursor = cursor == Some(i);
                let badge = super::pills::remotes_badge(
                    p,
                    pills.len() - 1,
                    crate::settings::layout::cells_in(self.layout.ref_w),
                );
                // The pill as it looks (its frame, `+N` chip and remotes badge), without its gestures.
                let look = {
                    let (pill, overflow, skin, badge) =
                        (p.clone(), pills.len() - 1, skin.clone(), badge.clone());
                    crate::util::drag_copy::look(move |_, _| {
                        div()
                            .rounded(zpx(4.0))
                            .border_1()
                            .border_color(if on_cursor {
                                skin.accent
                            } else {
                                gpui_kit::transparent_black()
                            })
                            .child(pill_element(
                                &pill,
                                overflow,
                                lane,
                                &skin,
                                None,
                                badge.clone(),
                            ))
                            .into_any_element()
                    })
                };
                d.child(super::ref_menu::interactive(
                    ci,
                    node.id,
                    p,
                    pills.iter().map(|p| p.full.clone()).collect(),
                    true,
                    false,
                    (&row_targets, skin.accent),
                    div()
                        .rounded(zpx(4.0))
                        .border_1()
                        .border_color(if on_cursor {
                            skin.accent
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .when(expanded, |d| d.opacity(0.0))
                        .when_some(probe(true), |d, probe| d.relative().child(probe))
                        .child(pill_element(
                            p,
                            pills.len() - 1,
                            lane,
                            skin,
                            Some((
                                ci,
                                {
                                    let (me, commit) = (self.me.clone(), node.id);
                                    std::rc::Rc::new(
                                        move |window: &mut gpui_kit::Window, cx: &mut App| {
                                            let pressed = window.mouse_position();
                                            let at = pressed + gpui_kit::point(px(0.0), px(14.0));
                                            let _ = me.update(cx, |l, cx| {
                                                l.toggle_ref_popup(commit, pressed, at, lane, cx)
                                            });
                                        },
                                    )
                                },
                                {
                                    let (me, commit) = (self.me.clone(), node.id);
                                    std::rc::Rc::new(
                                        move |chip, at, _: &mut gpui_kit::Window, cx: &mut App| {
                                            let _ = me.update(cx, |l, cx| {
                                                l.drag_over_chip(commit, chip, at, lane, cx)
                                            });
                                        },
                                    )
                                },
                            )),
                            // The remotes badge of a branch with extra push targets, when the column has the room.
                            badge,
                        )),
                    look,
                ))
                .when(connector && !expanded, |d| {
                    d.child(
                        div()
                            .debug_selector(move || format!("log-ref-link-{ci}"))
                            .flex()
                            .flex_1()
                            .min_w(zpx(4.0))
                            // Touching the pill: no gap, and over the 1 px frame the pill keeps for the
                            // pill cursor (transparent off the cursor), whose width the toolkit rounds as
                            // it rounds this margin, so the line meets the pill's fill at every scale.
                            .ml(px(-1.0))
                            .self_stretch()
                            .child(
                                // Stroked by the graph painter, as the Graph column's half: one line,
                                // one width.
                                gpui_kit::canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        crate::graph::paint_ref_link(window, bounds, lane)
                                    },
                                )
                                .size_full(),
                            ),
                    )
                })
            })
            .when_some(ghost, |d, g| d.child(g))
            .when_some(cell_probe, |d, probe| d.relative().child(probe));
        // The Message cell in the Log font (regular by default: the terminal UI's bold read heavy in a
        // window), in the dimmed colour and never heavier than regular when the row is left out by a
        // search or the author filter.
        let fg = if dim { dimmed_text(skin) } else { skin.text };
        let weight = super::cell_text::weight();
        let message = crate::weight::set_weight(
            div()
                .flex_1()
                .min_w_0()
                .px_2()
                .truncate()
                .font_family(super::cell_text::family_now())
                .text_size(super::cell_text::size_now()),
            format!("log-message-{ix}"),
            if dim {
                gpui_kit::FontWeight(weight.0.min(gpui_kit::FontWeight::NORMAL.0))
            } else {
                weight
            },
        )
        .text_color(noted(|| format!("log-message-{ix}"), fg))
        .child(node.summary.clone());
        Cells {
            ref_cell,
            graphic: graphic.map(|g| (g, has_pill && self.connector)),
            message,
            author: node.author_name.clone(),
            who: Some((
                node.author_name.clone(),
                node.author_email.clone(),
                node.id.to_hex(),
            )),
            date: if self.in_column.is_some() {
                short_column_date(&self.dates.format_short(node.timestamp))
            } else {
                self.dates.format_time(node.timestamp)
            },
            sha: node.id.to_hex()[..7].to_string(),
            commit: Some(node.id),
            changes: None,
            tips: super::tips::for_commit(node, &self.dates, self.stats.get(&node.id)),
        }
    }

    fn wip_cells(&self, entry: Entry, skin: &Skin) -> Cells {
        let (mut added, mut modified) = (0, 0);
        for e in self.data.status.iter() {
            if e.index == Some(FileStatus::Added)
                || e.worktree == Some(FileStatus::Untracked)
                || e.worktree == Some(FileStatus::Added)
            {
                added += 1;
            } else {
                modified += 1;
            }
        }
        let counts = h_flex()
            .gap_3()
            .text_xs()
            .child(
                h_flex()
                    .gap_1()
                    .text_color(skin.warning)
                    .child(Icon::new(AssetIcon::Pencil).size(zpx(11.0)))
                    .child(format!("{modified}")),
            )
            .child(
                h_flex()
                    .gap_1()
                    .text_color(skin.success)
                    .child("+")
                    .child(format!("{added}")),
            );
        // The terminal UI's rule (`log_table::wip_counts_at`): the Changes column, when shown, owns the
        // counts; else they ride in the message while `ui.log_wip_counts_in_message` is on.
        let at = wip_counts_at(&self.order, self.wip_counts_in_message);
        let (in_message, wip_changes) = match at {
            WipCountsAt::Message => (Some(counts), None),
            WipCountsAt::ChangesColumn => (None, Some(counts)),
            WipCountsAt::Nowhere => (None, None),
        };
        let message = h_flex()
            .debug_selector(|| "log-wip-message-cell".into())
            .flex_1()
            .min_w_0()
            .px_2()
            .items_center()
            // The terminal UI's `wip_message_line`: the summary as typed in the commit form, bold in the
            // text colour; while it is empty, `// WIP` dimmed and italic. In the Log's own list it is the
            // framed field a click types into (`wip_field.rs`).
            .when(self.in_column.is_none(), |d| {
                d.child(super::wip_field::cell(
                    self.wip.as_ref(),
                    &self.wip_summary,
                    self.me.clone(),
                    skin,
                ))
            })
            .when(self.in_column.is_some(), |d| {
                d.child(if self.wip_summary.is_empty() {
                    crate::weight::set(div(), "log-wip-message", false)
                        .italic()
                        .text_color(crate::weight::note_color("log-wip-message", skin.muted))
                        .child(strings::WIP_PLACEHOLDER)
                } else {
                    crate::weight::set(div(), "log-wip-message", true)
                        .min_w_0()
                        .truncate()
                        .text_color(crate::weight::note_color("log-wip-message", skin.text))
                        .child(self.wip_summary.clone())
                })
            })
            .when(self.in_column.is_some(), |d| d.child(div().flex_1()))
            .when_some(in_message, |d, counts| {
                d.child(
                    counts
                        .ml_2()
                        // Beside the WIP field they shrink, then vanish, before the field narrows.
                        .when(self.in_column.is_none(), |c| {
                            c.flex_shrink(1.0).min_w_0().overflow_hidden()
                        })
                        .debug_selector(|| "log-wip-counts-message".into()),
                )
            });
        Cells {
            ref_cell: h_flex(),
            graphic: self.data.layout.graphic(entry).map(|g| (g, false)),
            message,
            author: String::new(),
            who: None,
            date: String::new(),
            sha: String::new(),
            commit: None,
            changes: wip_changes,
            tips: Default::default(),
        }
    }

    fn stash_cells(&self, entry: Entry, si: usize, skin: &Skin) -> Cells {
        let (text, id, date, sha) = match self.data.stashes.get(si) {
            Some(st) => (
                st.message.clone(),
                strings::stash_name(st.id.0),
                self.dates.format_time(st.timestamp),
                st.commit
                    .map(|c| c.to_hex()[..7].to_string())
                    .unwrap_or_default(),
            ),
            None => Default::default(),
        };
        let message = div()
            .flex_1()
            .min_w_0()
            .px_2()
            .truncate()
            .italic()
            .text_color(skin.muted)
            .child(text);
        Cells {
            ref_cell: h_flex(),
            graphic: self.data.layout.graphic(entry).map(|g| (g, false)),
            message,
            author: id,
            who: None,
            date,
            sha,
            commit: None,
            changes: None,
            tips: Default::default(),
        }
    }
}

/// The date as the commit column beside a diff shows it, as the terminal UI's does: `ui.date_format` with a
/// leading year cut (`2026-09-10` -> `09-10`), whatever the pattern the user chose.
fn short_column_date(full: &str) -> String {
    let digits = full.chars().take_while(char::is_ascii_digit).count();
    let year_first = digits == 4
        && full
            .chars()
            .nth(4)
            .is_some_and(|c| matches!(c, '-' | '/' | '.'));
    if year_first {
        full[5..].to_string()
    } else {
        full.to_string()
    }
}

#[cfg(test)]
mod tint_tests {
    use super::*;
    use crate::graph::test_row;

    fn palette() -> Palette {
        let c = gpui_kit::hsla(0.6, 0.7, 0.5, 1.0);
        Palette {
            lanes: Arc::new(vec![c]),
            wip: c,
            stash: c,
        }
    }

    /// The selection and hover leave out the Ref column and the lanes left of the node; every other column
    /// is highlighted, edges past the Message column measured from the row's right edge.
    #[test]
    fn the_highlight_leaves_out_the_ref_column_and_the_lanes_left_of_the_node() {
        let l = ColumnLayout {
            ref_w: 100.0,
            graph_w: 80.0,
            author_w: 50.0,
            date_w: 40.0,
            sha_w: 30.0,
            message_w: 300.0,
        };
        use Edge::*;
        use LogColumn::*;
        let st = |from, to, at_node| Stretch { from, to, at_node };
        assert_eq!(
            highlight_stretches(
                &[Ref, Graph, Message, Author, Date, Sha],
                &l,
                150.0,
                Some(11.5)
            ),
            vec![st(Left(111.5), Right(0.0), true)],
            "the default order"
        );
        assert_eq!(
            highlight_stretches(&[Ref, Graph, Message], &l, 150.0, None),
            vec![st(Left(100.0), Right(0.0), false)],
            "no node: the whole Graph column"
        );
        assert_eq!(
            highlight_stretches(&[Ref, Graph], &l, 150.0, Some(90.0)),
            vec![st(Left(100.0), Right(0.0), false)],
            "the node past the column"
        );
        assert_eq!(
            highlight_stretches(&[Author, Date, Graph, Ref, Message], &l, 150.0, Some(20.0)),
            vec![
                st(Left(0.0), Left(90.0), false),
                st(Left(110.0), Left(170.0), true),
                st(Left(270.0), Right(0.0), false),
            ],
            "the Ref column between others"
        );
        assert_eq!(
            highlight_stretches(&[Message, Graph, Ref, Sha], &l, 150.0, Some(5.0)),
            vec![
                st(Left(0.0), Right(210.0), false),
                st(Right(205.0), Right(130.0), true),
                st(Right(30.0), Right(0.0), false),
            ],
            "after the Message, from the right edge"
        );
        assert_eq!(
            highlight_stretches(&[Ref], &l, 150.0, None),
            vec![],
            "only the Ref column"
        );
    }

    /// The terminal UI's raster rule: a band only from a node, faded by the strength, the edge bar not;
    /// nothing on a lanes-only row, with the tints off, or when the node is past the column.
    #[test]
    fn a_row_is_tinted_from_its_node_and_only_when_it_has_one() {
        let p = palette();
        let with_node = test_row(6, Some(2));
        let t = band_of(Some(0.14), Some(&with_node), &p, 200.0).expect("tinted");
        assert_eq!(Some(t.from_x), with_node.node_x());
        assert!((t.band.a - 0.14).abs() < 1e-6, "{t:?}");
        assert!((t.bar.a - ROW_BAR_ALPHA).abs() < 1e-6, "{t:?}");
        let subtle = band_of(Some(0.09), Some(&with_node), &p, 200.0).unwrap();
        assert_eq!(
            subtle.bar, t.bar,
            "the strength fades the band, not the bar"
        );
        assert_eq!(
            band_of(Some(0.14), Some(&test_row(6, None)), &p, 200.0),
            None
        );
        assert_eq!(band_of(None, Some(&with_node), &p, 200.0), None);
        assert_eq!(band_of(Some(0.14), Some(&with_node), &p, 1.0), None);
    }
}

#[cfg(test)]
mod short_date_tests {
    use super::short_column_date;

    #[test]
    fn the_year_goes_and_other_patterns_stay() {
        assert_eq!(short_column_date("2026-09-10"), "09-10");
        assert_eq!(short_column_date("2026/09/10"), "09/10");
        assert_eq!(short_column_date("10/09/2026"), "10/09/2026");
    }
}
