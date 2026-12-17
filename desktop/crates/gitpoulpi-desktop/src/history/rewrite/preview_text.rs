//! The words of the preview pane, as the terminal UI writes them (`crates/gitpoulpi-tui/src/rewrite_view/
//! preview.rs`): one line per commit of the Commits tab, one per branch or tag of the Branches and tags tab,
//! and the warnings of the Summary and Impact tabs.

use gitpoulpi_core::domain::rewrite::trailers;
use gitpoulpi_core::domain::rewrite::{
    CommitChange, PathChange, PushState, RefChange, RewriteField, RewriteWarning,
};
use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_link::rewrite_script::field_label;

/// Seven hex digits of an id.
pub fn short(oid: &Oid) -> String {
    let hex = oid.to_hex();
    hex[..hex.len().min(7)].to_string()
}

/// A branch or tag without its `refs/heads/` or `refs/tags/`.
pub fn ref_short(name: &str) -> &str {
    name.strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("refs/tags/"))
        .unwrap_or(name)
}

fn one_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

/// What changed in a message whose subject did not: the trailers added (`+Key: value`) and removed
/// (`-Key: value`), else the first line that differs. `None` when the subject itself changed.
fn message_delta(old: &str, new: &str) -> Option<String> {
    if one_line(old) != one_line(new) {
        return None;
    }
    let list = |m: &str| -> Vec<String> {
        trailers::parse(m)
            .into_iter()
            .map(|t| format!("{}: {}", t.key, t.value))
            .collect()
    };
    let (before, after) = (list(old), list(new));
    let mut parts: Vec<String> = Vec::new();
    let mut left = before.clone();
    for t in &after {
        match left.iter().position(|b| b == t) {
            Some(i) => {
                left.remove(i);
            }
            None => parts.push(format!("+{t}")),
        }
    }
    parts.extend(left.iter().map(|t| format!("-{t}")));
    if !parts.is_empty() {
        return Some(parts.join(" "));
    }
    let (mut a, mut b) = (old.lines(), new.lines());
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => return Some(format!("{} \u{2192} {}", x.trim(), y.trim())),
            (Some(x), None) => return Some(format!("-{}", x.trim())),
            (None, Some(y)) => return Some(format!("+{}", y.trim())),
            (None, None) => return None,
        }
    }
}

/// One commit row: the ids, then what changed in it.
pub fn row_text(row: &CommitChange) -> String {
    let new = match &row.new {
        Some(id) => short(id),
        None => t::ROW_DROPPED.get().to_string(),
    };
    let mut out = format!("{} \u{2192} {}", short(&row.old), new);
    let mut parts: Vec<String> = row
        .fields
        .iter()
        // A tree id says nothing: the files that changed are listed below.
        .filter(|f| f.field != RewriteField::Tree || row.paths.is_empty())
        .map(|f| {
            if f.field == RewriteField::Tree {
                return field_label(&f.field).get().to_string();
            }
            if f.field == RewriteField::Message {
                if let Some(delta) = message_delta(&f.old, &f.new) {
                    return format!("{}: {delta}", field_label(&f.field).get());
                }
            }
            format!(
                "{}: {} \u{2192} {}",
                field_label(&f.field).get(),
                one_line(&f.old),
                one_line(&f.new)
            )
        })
        .collect();
    for path in &row.paths {
        parts.push(match path {
            PathChange::Removed { path } => t::path_removed(path),
            PathChange::Renamed { from, to } => t::path_renamed(from, to),
            PathChange::Modified { path } => t::path_modified(path),
            PathChange::LfsImported { path } => t::path_lfs_in(path),
            PathChange::LfsExported { path } => t::path_lfs_out(path),
        });
    }
    if !parts.is_empty() {
        out.push_str("  ");
        out.push_str(&parts.join("; "));
    }
    out
}

/// One branch or tag that moves: `name  old → new`, where it is pushed, where it is checked out.
pub fn ref_line(change: &RefChange) -> String {
    let new = match &change.new {
        Some(id) => short(id),
        None => t::REF_DELETED.get().to_string(),
    };
    let mut out = format!(
        "{}  {} \u{2192} {}",
        ref_short(&change.name),
        short(&change.old),
        new
    );
    if let PushState::OnRemote { remote, .. } = &change.pushed {
        out.push_str("  ");
        out.push_str(&t::ref_on_remote(remote));
    }
    if let Some(path) = &change.checked_out_in {
        out.push_str("  ");
        out.push_str(&t::ref_checked_out(path.display()));
    }
    out
}

/// A warning of the plan, as the Summary and Impact tabs word it.
pub fn warning_text(warning: &RewriteWarning) -> String {
    match warning {
        RewriteWarning::SignaturesAffected { count } => t::w_signatures(*count),
        RewriteWarning::PushedRefs { count } => t::w_pushed_refs(u64::from(*count)),
        RewriteWarning::SignedTagsDropped { count } => t::w_signed_tags(u64::from(*count)),
        RewriteWarning::ProtectedExcluded { refs } => {
            let names: Vec<&str> = refs.iter().map(|r| ref_short(r)).collect();
            t::w_protected(names.join(", "))
        }
        RewriteWarning::OtherBranchesKeepOldHistory { refs } => {
            let names: Vec<&str> = refs.iter().map(|r| ref_short(r)).collect();
            t::w_other_branches(names.join(", "))
        }
        RewriteWarning::StashesKeepOldHistory { count } => t::w_stashes(u64::from(*count)),
    }
}

/// `850 ms`, `12.5 s`, `3 min 20 s` (the terminal UI's `signing::time_text`): the unit is the same in every
/// language.
pub fn time_text(millis: u64) -> String {
    if millis < 1_000 {
        format!("{millis} ms")
    } else if millis < 60_000 {
        format!("{}.{} s", millis / 1_000, (millis % 1_000) / 100)
    } else {
        format!("{} min {} s", millis / 60_000, (millis % 60_000) / 1_000) // i18n-english: unit symbols
    }
}
