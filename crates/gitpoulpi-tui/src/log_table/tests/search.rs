//! Search dimming in the Log table and the match counter.

use super::sample_commit;
use super::*;
use crate::graph::LANE_PALETTE;

/// Counter and dimming are driven off the SAME match list, so a hit
/// count of N must mean exactly N undimmed rows. This pins the two
/// together at the logic level; the render-level equivalent is
/// `a_closed_search_bar_leaves_the_log_untouched` below.
#[test]
fn the_counter_agrees_with_the_number_of_matching_rows() {
    let nodes = vec![
        sample_commit(1, "Merge branch 'a'"),
        sample_commit(2, "fix: guard"),
        sample_commit(3, "Merge branch 'b'"),
    ];
    let refs: Vec<gitpoulpi_core::domain::Ref> = Vec::new();
    let hits = log_search::find_matches(&nodes, &refs, "merge");
    assert_eq!(hits.len(), 2);
    assert_eq!(log_search::counter_text(0, hits.len()), "1 of 2");
    let dimmed = nodes
        .iter()
        .enumerate()
        .filter(|(i, _)| !hits.contains(i))
        .count();
    assert_eq!(dimmed, 1, "exactly the non-matching rows should dim");
}

/// Renders one commit row twice - `is_dimmed: false` (what every row
/// gets while no search is open) and `is_dimmed: true` - into real
/// buffers.
fn render_commit_row(is_dimmed: bool) -> ratatui::buffer::Buffer {
    use ratatui::buffer::Buffer;
    use ratatui::widgets::Widget;

    let commit = sample_commit(7, "Merge branch 'feature'");
    let refs: Vec<gitpoulpi_core::domain::Ref> = Vec::new();
    let order = [LogColumn::Graph, LogColumn::Message, LogColumn::Sha];
    let width = 60u16;
    let widths = LogColumnWidths::for_area_width(width, &Default::default(), &Default::default());
    let row = commit_row(
        &commit,
        &refs,
        Line::from(vec![Span::raw("\u{25CE}")]),
        LANE_PALETTE[0],
        &widths,
        &order,
        false,
        false,
        None,
        is_dimmed,
        avatar::LogAvatarMode::Off,
        gitpoulpi_config::AvatarFallback::Initials,
        None,
    );
    let area = Rect::new(0, 0, width, 1);
    let mut buf = Buffer::empty(area);
    // `Table` implements both `Widget` and `StatefulWidget`; name the
    // one we mean rather than relying on inference.
    Widget::render(
        Table::new(
            vec![row],
            order
                .iter()
                .map(|&c| Constraint::Length(widths.width_of(c)))
                .collect::<Vec<_>>(),
        ),
        area,
        &mut buf,
    );
    buf
}

/// THE regression test for this feature: with the find bar closed,
/// every row renders exactly as it did before search existed. A
/// search that quietly dims or restyles the table when it isn't even
/// open would be far worse than no search at all.
#[test]
fn a_closed_search_bar_leaves_the_log_untouched() {
    let undimmed = render_commit_row(false);
    for cell in undimmed.content.iter() {
        assert!(
            !cell.modifier.contains(Modifier::DIM),
            "a row rendered with no search open must carry no DIM modifier"
        );
    }
}

/// ...and the dimming must actually reach the cells when a search IS
/// running - otherwise the test above passes vacuously forever.
#[test]
fn a_non_matching_row_is_dimmed_but_still_rendered() {
    let dimmed = render_commit_row(true);
    let undimmed = render_commit_row(false);

    assert_ne!(dimmed, undimmed, "a non-matching row must be dimmed");
    // Dimmed, NOT hidden: the text is identical, only the style
    // differs. This is what separates search from the solo filter.
    let text_of =
        |b: &ratatui::buffer::Buffer| -> String { b.content.iter().map(|c| c.symbol()).collect() };
    assert_eq!(
        text_of(&dimmed),
        text_of(&undimmed),
        "dimming must not change which characters are painted"
    );
}

/// Every column of a commit row, a pill on the Ref column, the badge
/// before the author and numbers in Changes, rendered once.
struct FullRow {
    buf: ratatui::buffer::Buffer,
    /// Each visible column with its x range.
    spans: Vec<(LogColumn, std::ops::Range<u16>)>,
}

const FULL_ORDER: [LogColumn; 7] = [
    LogColumn::Ref,
    LogColumn::Graph,
    LogColumn::Message,
    LogColumn::Author,
    LogColumn::Date,
    LogColumn::Changes,
    LogColumn::Sha,
];

fn render_full_row(is_dimmed: bool) -> FullRow {
    use ratatui::buffer::Buffer;
    use ratatui::widgets::Widget;

    let commit = sample_commit(7, "Merge branch 'feature'");
    let refs = vec![crate::test_support::local_branch_at("main", commit.id)];
    let widths = LogColumnWidths {
        ref_w: 10,
        graph_w: 4,
        message_w: 26,
        author_w: 12,
        date_w: 18,
        changes_w: 16,
        sha_w: 8,
    };
    let stat = gitpoulpi_core::domain::CommitStat {
        id: commit.id,
        files: 2,
        insertions: 5,
        deletions: 3,
    };
    let row = commit_row_with_changes(RowCtx {
        commit: &commit,
        pills: &ref_pills_for_commit(commit.id, &refs),
        graph: Line::from(vec![
            Span::styled("\u{25CF}", Style::default().fg(LANE_PALETTE[0])),
            Span::styled("\u{2500}", Style::default().fg(LANE_PALETTE[1])),
        ]),
        graph_node: None,
        lane_color: LANE_PALETTE[0],
        widths: &widths,
        visible_order: &FULL_ORDER,
        is_selected: false,
        is_hovered: false,
        popup_fill_width: None,
        is_dimmed,
        avatar_mode: avatar::LogAvatarMode::Glyph,
        avatar_fallback: gitpoulpi_config::AvatarFallback::Initials,
        ref_connector: None,
        changes: Some(&stat),
        ghost: None,
    });
    let mut x = 0u16;
    let spans: Vec<_> = FULL_ORDER
        .iter()
        .map(|&c| {
            let w = widths.width_of(c);
            let r = x..x + w;
            x += w;
            (c, r)
        })
        .collect();
    let area = Rect::new(0, 0, x, 1);
    let mut buf = Buffer::empty(area);
    Widget::render(
        Table::new(
            vec![row],
            FULL_ORDER
                .iter()
                .map(|&c| Constraint::Length(widths.width_of(c)))
                .collect::<Vec<_>>(),
        )
        .column_spacing(0),
        area,
        &mut buf,
    );
    FullRow { buf, spans }
}

/// The rule for a row a search or the author filter leaves out: EVERY text
/// column (Message, Author with its badge, Date, Changes with its green/red
/// counts, SHA) is drawn in the one dimmed color and not bold, so it differs
/// from the muted Author/Date/SHA of a lit row even where the terminal
/// ignores `DIM`; the graph and the ref pill keep exactly their cells.
#[test]
fn a_left_out_row_dims_every_text_column_and_leaves_the_graph_and_pills() {
    let dimmed = render_full_row(true);
    let lit = render_full_row(false);
    let dim_fg = crate::theme::log_dimmed_fg();
    for (col, range) in &dimmed.spans {
        let drawn: Vec<u16> = range
            .clone()
            .filter(|&x| lit.buf[(x, 0)].symbol().trim() != "")
            .collect();
        assert!(!drawn.is_empty(), "{col:?} draws something");
        for x in drawn {
            let (d, l) = (&dimmed.buf[(x, 0)], &lit.buf[(x, 0)]);
            match col {
                LogColumn::Ref | LogColumn::Graph => {
                    assert_eq!(d, l, "{col:?} at x={x} is left as it is");
                }
                _ => {
                    assert_eq!(d.fg, dim_fg, "{col:?} at x={x} ({:?}) dimmed", d.symbol());
                    assert!(
                        !d.modifier.contains(Modifier::BOLD),
                        "{col:?} at x={x} not bold"
                    );
                    assert_ne!(l.fg, dim_fg, "{col:?} at x={x}: a lit row is not dimmed");
                }
            }
        }
    }
}
