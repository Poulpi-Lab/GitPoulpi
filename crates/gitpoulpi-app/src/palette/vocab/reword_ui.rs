//! What an amend rewrites.
//!
//! Pure vocabulary: it names no terminal type, so a frontend other than the
//! terminal can share it. The module that owns the feature re-exports it.

/// Which entry point opened the popup. `Message` is the Edit commit
/// message popup (summary + description only); every other scope opens the
/// complete Amend dialog (`GitBackend::amend_commit`, every field shown) and
/// only decides which field the caret starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AmendScope {
    /// The Amend dialog, caret in the summary.
    All,
    /// Summary and description only: the message popup.
    Message,
    /// The Amend dialog, caret in the summary.
    Summary,
    /// The Amend dialog, caret in the description.
    Description,
    /// The Amend dialog, caret in the author's name.
    Author,
    /// The Amend dialog, caret in the author's date.
    Date,
}

/// One field of the Amend dialog (the buttons and chrome are the frontend's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AmendField {
    Summary,
    Description,
    AuthorName,
    AuthorEmail,
    AuthorDate,
}

impl AmendScope {
    /// The fields the dialog shows, in Tab order: the message popup shows the
    /// message fields only, every other scope the whole dialog.
    pub fn field_list(self) -> &'static [AmendField] {
        use AmendField as F;
        match self {
            AmendScope::Message => &[F::Summary, F::Description],
            _ => &[
                F::Summary,
                F::Description,
                F::AuthorName,
                F::AuthorEmail,
                F::AuthorDate,
            ],
        }
    }

    /// The field the caret starts in.
    pub fn start_field(self) -> AmendField {
        match self {
            AmendScope::Description => AmendField::Description,
            AmendScope::Author => AmendField::AuthorName,
            AmendScope::Date => AmendField::AuthorDate,
            _ => AmendField::Summary,
        }
    }

    /// Whether `field` is shown.
    pub fn shows_field(self, field: AmendField) -> bool {
        self.field_list().contains(&field)
    }

    /// Whether the message fields are shown.
    pub fn has_message(self) -> bool {
        self.shows_field(AmendField::Summary) || self.shows_field(AmendField::Description)
    }

    /// Whether the author fields are shown.
    pub fn has_author(self) -> bool {
        self.shows_field(AmendField::AuthorName)
    }

    /// The dialog's title.
    pub fn title(self) -> &'static str {
        match self {
            AmendScope::Message => gitpoulpi_i18n::msg::reword_ui::TITLE.get(),
            _ => gitpoulpi_i18n::msg::reword_ui::TITLE_AMEND.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_scope_hides_the_author_and_each_scope_starts_in_its_own_field() {
        assert_eq!(AmendScope::Message.field_list().len(), 2);
        assert!(!AmendScope::Message.has_author());
        assert!(AmendScope::All.has_author() && AmendScope::All.has_message());
        assert_eq!(AmendScope::Author.start_field(), AmendField::AuthorName);
        assert_eq!(AmendScope::Date.start_field(), AmendField::AuthorDate);
        assert_eq!(
            AmendScope::Description.start_field(),
            AmendField::Description
        );
        assert_eq!(AmendScope::Summary.start_field(), AmendField::Summary);
    }
}
