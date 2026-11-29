//! The diff between a sequence and its proposed replacement (the AI draft
//! dialog of the Sequences page): which fields changed and what happened to
//! each step. Pure data over `SequenceDef`, shared by every frontend that shows
//! a draft.

use gitpoulpi_config::sequences::SequenceDef;

/// What happened to one step of the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDiff {
    /// Kept as it is: (old index, new index).
    Same(usize, usize),
    /// The same command with another pause or other options.
    Changed(usize, usize),
    Added(usize),
    Removed(usize),
}

/// A text field of the sequence that changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Name,
    Description,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDiff {
    pub kind: FieldKind,
    pub old: String,
    pub new: String,
}

/// The difference between a sequence and its proposed replacement.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeqDiff {
    pub fields: Vec<FieldDiff>,
    /// Every step of old and new, in the order to show them.
    pub steps: Vec<StepDiff>,
}

impl SeqDiff {
    /// Nothing differs.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.steps.iter().all(|s| matches!(s, StepDiff::Same(_, _)))
    }
}

/// Steps are matched by their command (a longest common subsequence), so an
/// inserted step does not make every later one look changed; a matched pair
/// is `Same` or `Changed` by its pause and options.
pub fn diff(old: &SequenceDef, new: &SequenceDef) -> SeqDiff {
    let mut out = SeqDiff::default();
    if old.name != new.name {
        out.fields.push(FieldDiff {
            kind: FieldKind::Name,
            old: old.name.clone(),
            new: new.name.clone(),
        });
    }
    let text = |d: &SequenceDef| d.description.clone().unwrap_or_default();
    if text(old) != text(new) {
        out.fields.push(FieldDiff {
            kind: FieldKind::Description,
            old: text(old),
            new: text(new),
        });
    }
    let (a, b) = (&old.steps, &new.steps);
    let (n, m) = (a.len(), b.len());
    // lcs[i][j]: the longest common subsequence of a[i..] and b[j..].
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i].run == b[j].run {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i].run == b[j].run && lcs[i][j] == lcs[i + 1][j + 1] + 1 {
            out.steps.push(if a[i] == b[j] {
                StepDiff::Same(i, j)
            } else {
                StepDiff::Changed(i, j)
            });
            i += 1;
            j += 1;
        } else if i < n && (j >= m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.steps.push(StepDiff::Removed(i));
            i += 1;
        } else {
            out.steps.push(StepDiff::Added(j));
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::sequences::{PauseMode, StepSpec};

    fn def(id: &str, name: &str, runs: &[&str]) -> SequenceDef {
        SequenceDef {
            id: id.into(),
            name: name.into(),
            steps: runs.iter().map(|r| StepSpec::new(r)).collect(),
            ..SequenceDef::default()
        }
    }

    #[test]
    fn an_added_step_is_marked_added_and_the_others_stay_the_same() {
        let old = def("a", "A", &["stage_all", "commit"]);
        let new = def("a", "A", &["stage_all", "fetch", "commit"]);
        let d = diff(&old, &new);
        assert_eq!(
            d.steps,
            [
                StepDiff::Same(0, 0),
                StepDiff::Added(1),
                StepDiff::Same(1, 2)
            ]
        );
        assert!(d.fields.is_empty());
        assert!(!d.is_empty());
    }

    #[test]
    fn a_removed_step_is_marked_removed() {
        let old = def("a", "A", &["stage_all", "commit", "push"]);
        let new = def("a", "A", &["stage_all", "push"]);
        assert_eq!(
            diff(&old, &new).steps,
            [
                StepDiff::Same(0, 0),
                StepDiff::Removed(1),
                StepDiff::Same(2, 1)
            ]
        );
    }

    #[test]
    fn a_step_with_another_pause_or_option_is_changed_not_replaced() {
        let old = def("a", "A", &["stage_all", "commit"]);
        let mut new = old.clone();
        new.steps[1] = StepSpec::new("commit").with_pause(PauseMode::Always);
        let d = diff(&old, &new);
        assert_eq!(d.steps, [StepDiff::Same(0, 0), StepDiff::Changed(1, 1)]);
        let mut other = old.clone();
        other.steps[0] = StepSpec::new("stage_all").with_option("message", "x");
        assert_eq!(
            diff(&old, &other).steps,
            [StepDiff::Changed(0, 0), StepDiff::Same(1, 1)]
        );
    }

    #[test]
    fn a_replaced_command_is_one_removal_and_one_addition() {
        let old = def("a", "A", &["stage_all", "commit"]);
        let new = def("a", "A", &["stage_all", "stash_push"]);
        let d = diff(&old, &new);
        assert_eq!(
            d.steps
                .iter()
                .filter(|s| matches!(s, StepDiff::Removed(1)))
                .count(),
            1
        );
        assert_eq!(
            d.steps
                .iter()
                .filter(|s| matches!(s, StepDiff::Added(1)))
                .count(),
            1
        );
    }

    #[test]
    fn changed_name_and_description_are_field_changes() {
        let old = def("a", "A", &["commit"]);
        let mut new = old.clone();
        new.name = "B".into();
        new.description = Some("why".into());
        let d = diff(&old, &new);
        assert_eq!(d.fields.len(), 2);
        assert_eq!(d.fields[0].kind, FieldKind::Name);
        assert_eq!(
            (d.fields[0].old.as_str(), d.fields[0].new.as_str()),
            ("A", "B")
        );
        assert_eq!(d.fields[1].kind, FieldKind::Description);
        assert_eq!(d.fields[1].old, "");
    }

    #[test]
    fn identical_sequences_have_an_empty_diff() {
        let old = def("a", "A", &["stage_all", "commit"]);
        assert!(diff(&old, &old.clone()).is_empty());
    }
}
