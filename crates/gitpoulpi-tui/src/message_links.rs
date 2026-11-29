//! The commit message's web addresses as `Link`s of the Commit Details pane:
//! the scan itself is `gitpoulpi_app::message_links`.

use crate::issue_tokens::Link;
use gitpoulpi_app::message_links::row_pieces;
pub(crate) use gitpoulpi_app::message_links::{all_urls, is_web_url};

/// The addresses of every display row, as links per row.
pub(crate) fn row_links(rows: &[(&str, bool)]) -> Vec<Vec<Link>> {
    row_pieces(rows)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|p| Link {
                    start: p.start,
                    end: p.end,
                    reference: p.url.clone(),
                    url: p.url,
                    confirm: true,
                })
                .collect()
        })
        .collect()
}

/// `refs` (issue references of one row) without those that overlap an
/// address of the same row, then both merged in column order.
pub(crate) fn merge(refs: Vec<Link>, urls: &[Link]) -> Vec<Link> {
    let mut all: Vec<Link> = refs
        .into_iter()
        .filter(|r| !urls.iter().any(|u| r.start < u.end && u.start < r.end))
        .collect();
    all.extend(urls.iter().cloned());
    all.sort_by_key(|l| l.start);
    all
}
