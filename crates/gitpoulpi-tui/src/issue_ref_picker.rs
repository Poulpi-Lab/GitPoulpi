//! The composer's "Insert issue reference" picker (plan D8): the rows and
//! the inserted text are `gitpoulpi_link::issue_ref_picker`; this adapts the
//! rows to the combobox.

use crate::combo::ComboOption;
use gitpoulpi_hosting::refs::RefContext;
use gitpoulpi_hosting::IssueSummary;

#[cfg_attr(not(feature = "hosting"), allow(unused_imports))]
pub(crate) use gitpoulpi_link::issue_ref_picker::{choices, insertion};

/// The picker's rows as combobox options (value: the reference to insert).
pub(crate) fn options(
    branch: Option<&str>,
    ctx: &RefContext,
    issues: &[IssueSummary],
) -> Vec<ComboOption> {
    gitpoulpi_link::issue_ref_picker::options(branch, ctx, issues)
        .into_iter()
        .map(|o| ComboOption::new(o.label, o.value))
        .collect()
}
