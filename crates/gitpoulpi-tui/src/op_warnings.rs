//! The status line's wording of what an operation completed without doing
//! (`Response::warnings`, queued by `gitpoulpi_link::op_warnings`).

use std::path::Path;

use gitpoulpi_core::warnings::OpWarning;

/// The localized text of one warning.
pub(crate) fn text(warning: &OpWarning) -> String {
    match warning {
        OpWarning::FolderLeftInPlace { path } => {
            gitpoulpi_i18n::msg::window::folder_left_in_place(path)
        }
    }
}

/// The queued warnings of the repository at `root`, as status-line texts.
pub(crate) fn texts(root: &Path) -> Vec<String> {
    gitpoulpi_link::op_warnings::take(root)
        .iter()
        .map(text)
        .collect()
}

/// `message` followed by the warnings' texts.
pub(crate) fn appended(message: String, warned: Vec<String>) -> String {
    if warned.is_empty() {
        message
    } else {
        format!("{message} - {}", warned.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_left_in_place_reads_like_the_english_sentence() {
        let w = OpWarning::FolderLeftInPlace {
            path: "legacy".into(),
        };
        assert_eq!(
            text(&w),
            "Folder legacy left in place: in use by another program"
        );
        assert_eq!(
            appended("Checked out next".into(), vec![text(&w)]),
            "Checked out next - Folder legacy left in place: in use by another program"
        );
        assert_eq!(appended("Done".into(), vec![]), "Done");
    }
}
