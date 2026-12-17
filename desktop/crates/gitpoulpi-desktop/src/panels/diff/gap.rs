//! The whole-file layout: the unchanged stretches between hunks (and before the first, after the last),
//! read from the file's new side and drawn as context rows numbered on both sides.
//!
//! The hunks stay exactly what staging expects (the daemon resolves hunk ids against its own diff with
//! git's default context), so the gaps are filled from the file itself: an unchanged line is the same on
//! both sides. Gap rows belong to no hunk (`DiffRow::default()`), so a stage on one answers "no hunk under
//! the cursor".

use gitpoulpi_app::diff::{styled, DiffRow};
use gitpoulpi_core::domain::LineOrigin;

use super::rows::{expand_tabs_at, Line, Opts, Rows};

/// The first line a hunk covers on one side (1-based): an empty side points at the line after `start`.
pub(super) fn first_line(start: u32, count: u32) -> u32 {
    if count == 0 {
        start + 1
    } else {
        start.max(1)
    }
}

/// Appends the unchanged lines from `new_from` (1-based, `old_from` on the old side) up to `to_new`
/// (exclusive) of `content`. Clamped to the content: a file that changed between the diff and the read
/// renders short for one refresh.
pub(super) fn emit(
    rows: &mut Rows,
    streams: &mut [Vec<String>; 2],
    content: &[String],
    (old_from, new_from): (u32, u32),
    to_new: u32,
    opts: Opts,
) {
    let end = (to_new as usize).saturating_sub(1).min(content.len());
    let start = (new_from as usize).saturating_sub(1).min(end);
    for (k, line) in content[start..end].iter().enumerate() {
        let (text, tabs) = expand_tabs_at(line.trim_end_matches(['\n', '\r']));
        let (old, new) = (old_from + k as u32, new_from + k as u32);
        rows.max_chars = rows.max_chars.max(text.chars().count());
        // An unchanged line is part of both sides' text, so the colours of the code around it stay right.
        streams[0].push(text.clone());
        streams[1].push(text.clone());
        let (o_ix, n_ix) = (streams[0].len() - 1, streams[1].len() - 1);
        if !tabs.is_empty() {
            rows.tabs.insert((0, o_ix), tabs.clone());
            rows.tabs.insert((1, n_ix), tabs);
        }
        let meta = DiffRow {
            numbers: [Some(old), Some(new)],
            ..DiffRow::default()
        };
        if opts.split {
            let half =
                |n| styled::split_side_line(&LineOrigin::Context, &text, n, &[], opts.line_numbers);
            rows.lines
                .push(Line::Split(Some(half(old)), Some(half(new))));
            rows.src.push([Some((0, o_ix)), Some((1, n_ix))]);
        } else {
            rows.lines.push(Line::Full(styled::unified_line(
                &LineOrigin::Context,
                &text,
                (Some(old), Some(new)),
                &[],
                opts.line_numbers,
            )));
            rows.src.push([Some((1, n_ix)), None]);
        }
        rows.meta.push(meta);
    }
}
