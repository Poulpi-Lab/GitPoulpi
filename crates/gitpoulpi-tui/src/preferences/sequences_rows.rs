//! The detail rows of the Sequences page: the selected sequence's, and the
//! selected step's on the steps face (`sequences_page` holds the state and
//! the writes).

use super::*;

impl PreferencesState {
    pub(super) fn sequences_fields(&self) -> Vec<Field> {
        self.seq_with_ctx(|cx| {
            gitpoulpi_app::settings::sequences::detail_rows(cx)
                .into_iter()
                .map(Field::from)
                .collect()
        })
    }
}
