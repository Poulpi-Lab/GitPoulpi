//! The cards of the merge view: what shows instead of three text panes when the conflict is not text -- a
//! binary or LFS or too large file, a delete / modify, a rename leftover, a symlink, a mode-only change, a
//! submodule. [`Card::detect`] is pure (a `MergeDocument` in, a description and the choices out). Each
//! choice is one whole-file resolution (`TakeSide` or `Delete`), staged at once, and has a key (the
//! `merge_card` keymap context), a button and a palette command, all running the same `MergeCmd`.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::merge_view::MergeCmd;
use gitpoulpi_core::domain::{human_size, BlobContent, ConflictKind, ConflictSide, MergeDocument};
use gitpoulpi_i18n::msg::merge as tr;

/// Which kind of non-text conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Binary,
    LfsPointer,
    TooLarge,
    /// One side deleted the file, the other changed it.
    DeleteModify,
    /// Rename leftovers: the path exists on one side only (or none).
    Rename,
    Symlink,
    /// The content is the same, the file mode differs (the exec bit).
    ModeOnly,
    /// The mode and the content both differ.
    ModeAndContent,
    Submodule,
}

/// What a choice does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    /// The whole file of one stage, as git has it (a stage with no file
    /// removes the path).
    Side(ConflictSide),
    /// `git rm`.
    Delete,
    /// The configured external merge tool.
    External,
}

impl CardAction {
    pub fn cmd(self) -> MergeCmd {
        match self {
            CardAction::Side(ConflictSide::Ours) => MergeCmd::UseFileA,
            CardAction::Side(ConflictSide::Theirs) => MergeCmd::UseFileB,
            CardAction::Side(ConflictSide::Base) => MergeCmd::UseFileBase,
            CardAction::Delete => MergeCmd::Delete,
            CardAction::External => MergeCmd::ExternalTool,
        }
    }
}

/// One button of the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardChoice {
    pub label: String,
    pub action: CardAction,
    /// The keymap action whose key the button shows.
    pub key: Action,
}

/// What one side of the conflict holds, in a few lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSide {
    pub side: ConflictSide,
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub kind: CardKind,
    /// The sentence naming the conflict.
    pub headline: String,
    pub sides: Vec<CardSide>,
    pub choices: Vec<CardChoice>,
    /// The stage `Keep` stands for (delete / modify, rename leftovers).
    pub keep: Option<ConflictSide>,
}

fn short_oid(oid: gitpoulpi_core::domain::Oid) -> String {
    oid.to_hex()[..7].to_string()
}

fn mode_text(mode: u32) -> String {
    format!("{mode:06o}")
}

impl Card {
    /// The card for `doc`, or `None` when the conflict is text and the
    /// three-pane editor shows it.
    pub fn detect(doc: &MergeDocument) -> Option<Card> {
        let e = &doc.entry;
        let content_conflict =
            matches!(e.kind, ConflictKind::BothModified | ConflictKind::BothAdded);
        let kind = if e.is_submodule() {
            CardKind::Submodule
        } else if e.is_symlink() {
            CardKind::Symlink
        } else if matches!(
            e.kind,
            ConflictKind::DeletedByUs | ConflictKind::DeletedByThem
        ) {
            CardKind::DeleteModify
        } else if !content_conflict {
            CardKind::Rename
        } else if e.mode_changed() {
            match (e.ours, e.theirs) {
                (Some(o), Some(t)) if o.oid == t.oid => CardKind::ModeOnly,
                _ => CardKind::ModeAndContent,
            }
        } else {
            let blobs = [&doc.base, &doc.ours, &doc.theirs];
            let any = |f: fn(&BlobContent) -> bool| {
                blobs
                    .iter()
                    .any(|b| b.as_ref().is_some_and(|b| f(&b.content)))
            };
            if any(|c| matches!(c, BlobContent::LfsPointer(_))) {
                CardKind::LfsPointer
            } else if any(|c| matches!(c, BlobContent::TooLarge)) {
                CardKind::TooLarge
            } else if any(|c| matches!(c, BlobContent::Binary)) {
                CardKind::Binary
            } else {
                return None;
            }
        };
        let sides = [ConflictSide::Ours, ConflictSide::Theirs, ConflictSide::Base]
            .into_iter()
            .filter(|s| *s != ConflictSide::Base || e.base.is_some())
            .map(|s| side_of(doc, kind, s))
            .collect();
        let (headline, choices, keep) = choices_for(doc, kind);
        Some(Card {
            kind,
            headline,
            sides,
            choices,
            keep,
        })
    }

    /// The choice bound to `action`, if the card has it.
    #[cfg(test)]
    pub fn has(&self, action: CardAction) -> bool {
        self.choices.iter().any(|c| c.action == action)
    }
}

fn side_of(doc: &MergeDocument, kind: CardKind, side: ConflictSide) -> CardSide {
    let l = &doc.labels;
    let (letter, label) = match side {
        ConflictSide::Ours => ("A", &l.current),
        ConflictSide::Theirs => ("B", &l.incoming),
        ConflictSide::Base => ("O", &l.base),
    };
    let label = super::labels::side(label, side);
    let title = format!("{letter} \u{b7} {label}");
    let (stage, blob) = (doc.entry.stage(side), doc.blob(side));
    let mut lines = Vec::new();
    match stage {
        None => lines.push(tr::CARD_SIDE_DELETED.get().to_string()),
        Some(st) => {
            let size = blob.map_or(0, |b| b.size);
            match (kind, blob.map(|b| &b.content)) {
                (CardKind::Submodule, _) => lines.push(tr::card_commit(short_oid(st.oid))),
                (CardKind::Symlink, Some(BlobContent::Text { lines: t, .. })) => {
                    lines.push(tr::card_points_to(t.first().cloned().unwrap_or_default()));
                    lines.push(tr::card_detail(
                        short_oid(st.oid),
                        human_size(size),
                        mode_text(st.mode),
                    ));
                }
                (_, Some(BlobContent::LfsPointer(p))) => {
                    lines.push(tr::card_lfs_object(
                        p.oid.chars().take(12).collect::<String>(),
                        human_size(p.size),
                    ));
                    lines.push(tr::card_detail(
                        short_oid(st.oid),
                        human_size(size),
                        mode_text(st.mode),
                    ));
                }
                _ => lines.push(tr::card_detail(
                    short_oid(st.oid),
                    human_size(size),
                    mode_text(st.mode),
                )),
            }
        }
    }
    CardSide { side, title, lines }
}

fn choice(label: String, action: CardAction, key: Action) -> CardChoice {
    CardChoice { label, action, key }
}

/// The headline, the buttons and what `Keep` stands for.
fn choices_for(
    doc: &MergeDocument,
    kind: CardKind,
) -> (String, Vec<CardChoice>, Option<ConflictSide>) {
    let e = &doc.entry;
    let mut out = Vec::new();
    let mut keep = None;
    let headline = match kind {
        CardKind::DeleteModify | CardKind::Rename => {
            // The side that still has the file.
            keep = [ConflictSide::Ours, ConflictSide::Theirs]
                .into_iter()
                .find(|s| e.stage(*s).is_some());
            if kind == CardKind::DeleteModify {
                if e.kind == ConflictKind::DeletedByUs {
                    tr::CARD_DELETED_IN_A.get().to_string()
                } else {
                    tr::CARD_DELETED_IN_B.get().to_string()
                }
            } else {
                tr::CARD_RENAME.get().to_string()
            }
        }
        CardKind::Binary => tr::CARD_BINARY.get().to_string(),
        CardKind::LfsPointer => tr::CARD_LFS.get().to_string(),
        CardKind::TooLarge => tr::CARD_TOO_LARGE.get().to_string(),
        CardKind::Symlink => tr::CARD_SYMLINK.get().to_string(),
        CardKind::ModeOnly => tr::card_mode(
            e.ours.map(|s| mode_text(s.mode)).unwrap_or_default(),
            e.theirs.map(|s| mode_text(s.mode)).unwrap_or_default(),
        ),
        CardKind::ModeAndContent => tr::CARD_MODE_CONTENT.get().to_string(),
        CardKind::Submodule => tr::CARD_SUBMODULE.get().to_string(),
    };
    match kind {
        CardKind::DeleteModify | CardKind::Rename => {
            if let Some(side) = keep {
                out.push(choice(
                    tr::CARD_KEEP_FILE.get().to_string(),
                    CardAction::Side(side),
                    Action::MergeCardKeep,
                ));
            }
            out.push(choice(
                if kind == CardKind::DeleteModify {
                    tr::CARD_ACCEPT_DELETE.get().to_string()
                } else {
                    tr::CARD_DELETE.get().to_string()
                },
                CardAction::Delete,
                Action::MergeCardDelete,
            ));
        }
        _ => {
            out.push(choice(
                tr::CARD_KEEP_A.get().to_string(),
                CardAction::Side(ConflictSide::Ours),
                Action::MergeCardA,
            ));
            out.push(choice(
                tr::CARD_TAKE_B.get().to_string(),
                CardAction::Side(ConflictSide::Theirs),
                Action::MergeCardB,
            ));
            if e.base.is_some() {
                out.push(choice(
                    tr::CARD_TAKE_BASE.get().to_string(),
                    CardAction::Side(ConflictSide::Base),
                    Action::MergeCardBase,
                ));
            }
        }
    }
    if matches!(
        kind,
        CardKind::Binary | CardKind::LfsPointer | CardKind::TooLarge | CardKind::ModeAndContent
    ) {
        out.push(choice(
            tr::CARD_EXTERNAL.get().to_string(),
            CardAction::External,
            Action::MergeCardExternal,
        ));
    }
    (headline, out, keep)
}

/// The merge command a card key (the `merge_card` keymap context) stands for.
pub fn card_cmd_of(action: Action) -> Option<MergeCmd> {
    Some(match action {
        Action::MergeCardA => MergeCmd::UseFileA,
        Action::MergeCardB => MergeCmd::UseFileB,
        Action::MergeCardBase => MergeCmd::UseFileBase,
        Action::MergeCardKeep => MergeCmd::Keep,
        Action::MergeCardDelete => MergeCmd::Delete,
        Action::MergeCardExternal => MergeCmd::ExternalTool,
        _ => return None,
    })
}
