//! What the dialog says for each kind of change, and which answers it offers:
//! the words are `gitpoulpi_link::trust_review`'s; this measures them in
//! terminal cells.

use gitpoulpi_hosting::TrustProblem;
use gitpoulpi_link::trust_review::Metrics;

pub(crate) use gitpoulpi_link::trust_review::{choices, label, Line, Tone};

/// The body for `problem`, wrapped to `width` columns.
pub(crate) fn lines(problem: &TrustProblem, width: usize) -> Vec<Line> {
    gitpoulpi_link::trust_review::lines(
        problem,
        width,
        &Metrics {
            wrap: &crate::wrap_words,
            width: &crate::display_width,
        },
    )
}
