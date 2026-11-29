//! The patch-set and "compare with" choices of a Gerrit review,
//! frontend-neutral: the options a picker lists (newest first, the newest
//! marked), the value selected, which patch set the code side should show,
//! and what picking one changes in the [`ReviewTarget`].
//!
//! The terminal's comboboxes only paint and route keys; a desktop picker
//! reads the same choices. A [`Choice`]'s `value` is the patch-set number as
//! text; the compare list's `"0"` means the target branch.

use gitpoulpi_hosting::review::{patch_set_of_ref, PatchSet};
use gitpoulpi_i18n::msg::review_view as msg;

use crate::review_model::ReviewTarget;

/// One entry of a picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub value: String,
}

impl Choice {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// A picker: its entries and the value shown as selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub options: Vec<Choice>,
    pub selected: Option<String>,
}

/// The patch-set list (`None`: the change has no patch sets, no picker).
pub fn patch_set_choices(sets: &[PatchSet], shown: Option<u32>) -> Option<Choices> {
    if sets.is_empty() {
        return None;
    }
    let latest = sets.iter().map(|p| p.number).max();
    Some(Choices {
        options: sets
            .iter()
            .rev()
            .map(|p| {
                let label = if Some(p.number) == latest {
                    msg::patch_set_latest(u64::from(p.number))
                } else {
                    msg::patch_set_item(u64::from(p.number))
                };
                Choice::new(label, p.number.to_string())
            })
            .collect(),
        selected: shown.map(|n| n.to_string()),
    })
}

/// The "compare with" list: the base, or a patch set older than the one
/// `shown`; `compare` is the one chosen now.
pub fn compare_choices(sets: &[PatchSet], shown: Option<u32>, compare: Option<u32>) -> Choices {
    let mut options = vec![Choice::new(msg::COMPARE_BASE.get(), "0")];
    for p in sets.iter().rev() {
        if Some(p.number) < shown {
            options.push(Choice::new(
                msg::compare_item(u64::from(p.number)),
                p.number.to_string(),
            ));
        }
    }
    Choices {
        options,
        selected: Some(compare.map_or_else(|| "0".to_string(), |k| k.to_string())),
    }
}

/// The patch set the git side should show: the one picked, else the one the
/// list named (a Gerrit change ref), else what the host reports.
pub fn wanted_patch_set(target: &ReviewTarget) -> Option<u32> {
    target
        .patch_set
        .or_else(|| patch_set_of_ref(&target.source_branch))
}

/// Picks patch set `number` while `shown` is on screen. Returns the status
/// text when the review must be read again (`None`: already shown).
pub fn pick_patch_set(
    target: &mut ReviewTarget,
    shown: Option<u32>,
    number: u32,
) -> Option<String> {
    if shown == Some(number) {
        return None;
    }
    target.patch_set = Some(number);
    // The old side must stay older than the new one.
    if target.compare_patch_set.is_some_and(|k| k >= number) {
        target.compare_patch_set = None;
    }
    Some(msg::loading_patch_set(u64::from(number)))
}

/// Compares from patch set `from` (`None`: the target branch). Returns the
/// status text when the review must be read again.
pub fn pick_compare(target: &mut ReviewTarget, from: Option<u32>) -> Option<String> {
    if target.compare_patch_set == from {
        return None;
    }
    target.compare_patch_set = from;
    Some(match from {
        Some(k) => msg::loading_compare(u64::from(k)),
        None => msg::REFRESHING.get().to_string(),
    })
}

/// The value a picker answered, as a patch-set number.
pub fn parse_pick(value: &str) -> Option<u32> {
    value.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(numbers: &[u32]) -> Vec<PatchSet> {
        numbers
            .iter()
            .map(|&number| PatchSet {
                number,
                sha: String::new(),
                created_at: String::new(),
            })
            .collect()
    }

    fn values(c: &Choices) -> Vec<&str> {
        c.options.iter().map(|o| o.value.as_str()).collect()
    }

    #[test]
    fn the_list_is_newest_first_with_the_newest_marked() {
        assert!(patch_set_choices(&[], None).is_none());
        let c = patch_set_choices(&sets(&[1, 2, 3]), Some(2)).unwrap();
        assert_eq!(values(&c), ["3", "2", "1"]);
        assert_eq!(c.options[0].label, msg::patch_set_latest(3));
        assert_eq!(c.options[1].label, msg::patch_set_item(2));
        assert_eq!(c.selected.as_deref(), Some("2"));
    }

    #[test]
    fn compare_offers_the_base_and_older_sets_only() {
        let c = compare_choices(&sets(&[1, 2, 3]), Some(3), None);
        assert_eq!(values(&c), ["0", "2", "1"]);
        assert_eq!(c.selected.as_deref(), Some("0"));
        let c = compare_choices(&sets(&[1, 2, 3]), Some(3), Some(1));
        assert_eq!(c.selected.as_deref(), Some("1"));
    }
}
