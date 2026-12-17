//! The right pane's file-list menus that act on paths: the commit's changed files (and View all files), and
//! the folder rows of the working-changes lists. The terminal UI's `pane_menu` and `status_pane::
//! folder_context_entries`, row for row: the same rows in the same order, the same separators, the same
//! words, the same conditions (a row whose file is gone from the working tree is grayed out with its reason,
//! "Treat as" waits for git's binary answer as a placeholder).
//!
//! Pure: this builds [`Item`]s from a [`PaneTarget`] resolved when the menu opened; `app::workspace::
//! pane_menu` runs them, so the mouse, the menu key and the palette cannot drift.

use std::path::Path;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_app::palette::vocab::tree_fold::{FoldCtx, TreeFold};
use gitpoulpi_core::domain::Oid;
use gitpoulpi_core::textconv::ConvertOp;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::pane_menu as pm;
use gitpoulpi_i18n::msg::status_pane as sp;

use crate::commands::repo_ops::RepoOp;
use crate::daemon::repo_ops as rules;
use crate::ref_menu::Item;

/// The terminal UI's context menus carry no glyph in front of a row, so the desktop's do not either.
fn glyph(_glyph: &str, text: String) -> String {
    text
}

/// The list a menu was opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneList {
    Unstaged,
    Staged,
    /// The commit's changed files, or its whole tree (View all files).
    Commit,
    /// The working tree's View all files list.
    WipAll,
}

/// What the menu was opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneKind {
    File,
    Folder,
    /// Outside any row.
    Empty,
    /// Two or more selected rows (Ctrl or Shift click).
    Selection,
    /// A box's `⋯`, its bulk button folded for want of room: the button's action alone.
    Bulk,
}

/// Everything an action of the menu acts on, resolved when the menu opened (the lists move on under an open
/// menu, the target does not).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneTarget {
    pub list: PaneList,
    pub kind: PaneKind,
    /// The commit whose files the list shows (`PaneList::Commit`).
    pub commit: Option<Oid>,
    /// The files acted on: the row's file or the folder's files, repository-relative with `/`.
    pub paths: Vec<String>,
    /// The folder row the menu was opened on.
    pub folder: Option<String>,
    /// Commit list, a file the commit changed: its index in the changed files (for the diff). `None`: the
    /// commit did not change it (View all files).
    pub file_index: Option<usize>,
}

impl PaneTarget {
    pub fn first(&self) -> &str {
        self.paths.first().map_or("", String::as_str)
    }
}

/// What a row of a pane menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneOp {
    OpenDiff,
    /// The file's content (File View) at the commit.
    OpenFile,
    FileHistory,
    FileBlame,
    OpenInEditor,
    OpenInDefault,
    EditFile,
    /// The image editors, on a read-only copy of the commit's version.
    EditImage,
    OpenWith,
    ShowInFolder,
    /// The repository-relative path.
    CopyPath,
    CopyFullPath,
    IgnoreFile,
    IgnoreExtension,
    IgnoreFolder,
    TreatFileBinary,
    TreatFileText,
    TreatExtensionBinary,
    TreatExtensionText,
    TreatFolderBinary,
    TreatFolderText,
    /// Remove from disk, after a confirmation.
    Delete,
    /// The Create patch dialog for these files: the commit's version of them, or their changes in the working
    /// tree.
    CreatePatch,
    /// The diff of the commit's version against the file on disk.
    DiffWorkingTree,
    /// Overwrite the working copy with the commit's version, after a confirmation (Undo puts it back).
    Restore,
    Stage,
    Unstage,
    Discard,
    StashFolder,
    Convert(ConvertOp),
    OpenFolder,
    CreateFile,
    OpenRepoFolder,
    Fold(TreeFold),
    /// The working-changes lists' empty-area rows: the bulk buttons' twins.
    StageAll,
    UnstageAll,
    DiscardAll,
    /// A multi-selection's rows.
    IgnoreFiles,
    IgnoreExtensions,
    TreatBinary,
    TreatText,
    CopyPaths,
    CopyFullPaths,
}

/// What the entries are built from.
pub struct PaneMenuInput<'a> {
    pub target: &'a PaneTarget,
    /// The working copy exists (a file), or the folder does.
    pub on_disk: bool,
    /// Whether git diffs the single file as binary (`None`: not answered).
    pub binary: Option<bool>,
    /// "code", "notepad++", ...; `None` words the row without a name.
    pub editor_name: Option<String>,
}

/// `text` cut at 40 columns with an ellipsis (a menu caption).
pub fn cut(text: &str) -> String {
    if text.chars().count() > 40 {
        let head: String = text.chars().take(39).collect();
        format!("{head}\u{2026}")
    } else {
        text.to_string()
    }
}

/// The menu caption: the file (or folder) name, cut at 40 columns, or "Working changes".
pub fn caption(target: &PaneTarget) -> String {
    match target.kind {
        PaneKind::Folder => cut(&format!("{}/", target.folder.as_deref().unwrap_or(""))),
        PaneKind::File => cut(target.first()),
        PaneKind::Empty | PaneKind::Bulk => msg::status_list::WORKING_CHANGES.get().to_string(),
        PaneKind::Selection => pm::title_files(target.paths.len() as u64),
    }
}

fn row(g: &str, label: impl Into<String>, op: PaneOp) -> Item {
    Item::act(
        glyph(g, label.into()),
        crate::commands::refs_ops::RefOp::Repo(RepoOp::Pane(op)),
    )
}

fn danger(g: &str, label: impl Into<String>, op: PaneOp) -> Item {
    Item::danger(
        glyph(g, label.into()),
        crate::commands::refs_ops::RefOp::Repo(RepoOp::Pane(op)),
    )
}

/// A row grayed out with its reason when the working copy is gone.
fn needs_disk(on_disk: bool, g: &str, label: impl Into<String>, op: PaneOp) -> Item {
    if on_disk {
        row(g, label, op)
    } else {
        Item::off(glyph(g, label.into()), pm::NOT_IN_TREE.get().to_string())
    }
}

fn sub(label: impl Into<String>, items: Vec<Item>) -> Item {
    Item::Submenu {
        label: label.into(),
        items,
    }
}

/// The fold rows of a list's menus, each showing its key.
fn fold_rows(ops: &[TreeFold], ctx: FoldCtx) -> Vec<Item> {
    ops.iter()
        .map(|op| {
            Item::act(
                op.label().to_string(),
                crate::commands::refs_ops::RefOp::Repo(RepoOp::Pane(PaneOp::Fold(*op))),
            )
            .keyed(op.key(ctx))
        })
        .collect()
}

fn fold_ctx(list: PaneList) -> FoldCtx {
    match list {
        PaneList::Commit => FoldCtx::LogFiles,
        _ => FoldCtx::Status,
    }
}

/// `Convert >` for a file or a folder: grayed out when the working copy is gone, or the file is binary.
fn convert_row(input: &PaneMenuInput<'_>) -> Item {
    let t = input.target;
    let off = |why: String| Item::off(glyph("\u{25A4}", pm::CONVERT.get().to_string()), why);
    if t.kind == PaneKind::File && !input.on_disk {
        return off(pm::NOT_IN_TREE.get().to_string());
    }
    if t.kind == PaneKind::File && input.binary == Some(true) {
        return off(pm::BINARY_FILE.get().to_string());
    }
    crate::repo_menu::convert_submenu_with(|op| RepoOp::Pane(PaneOp::Convert(op)))
}

/// The rows of a file menu that git's binary answer decides: "Treat as binary or text" and "Convert" (the
/// terminal UI's `pane_menu::BinaryRow`). An open menu rebuilt when that answer lands takes only these from
/// the new rows ([`crate::ref_menu::RefMenu::refresh_rows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryRow {
    Treat,
    Convert,
}

/// Which [`BinaryRow`] `item` is, by its label (the working-changes file menu and the file lists' menus build
/// them from the same strings).
pub fn binary_row(item: &Item) -> Option<BinaryRow> {
    let label = match item {
        Item::Action { label, .. } | Item::Submenu { label, .. } => label.as_str(),
        Item::Separator => return None,
    };
    let convert = pm::CONVERT.get();
    if [
        sp::FM_TREAT_PENDING.get(),
        sp::FM_TREAT_TEXT.get(),
        sp::FM_TREAT_BINARY.get(),
    ]
    .contains(&label)
    {
        Some(BinaryRow::Treat)
    } else if label == convert {
        Some(BinaryRow::Convert)
    } else {
        None
    }
}

/// What Copy path (`root` = `None`: git's repository-relative form, `/` separators) and Copy full path put on
/// the clipboard for the repository paths `rel`, one line each. A full path is spelled with this platform's
/// separators only (`Path::join` gave `D:\src\repo\src/a.txt` on Windows).
pub fn copied_paths(root: Option<&Path>, rel: &[String]) -> Vec<String> {
    copied_paths_with(root, rel, std::path::MAIN_SEPARATOR)
}

fn copied_paths_with(root: Option<&Path>, rel: &[String], sep: char) -> Vec<String> {
    match root {
        None => rel.to_vec(),
        Some(root) => rel
            .iter()
            .map(|p| gitpoulpi_core::paths::full_path_with(&root.to_string_lossy(), p, sep))
            .collect(),
    }
}

/// The folder as the `.gitignore` line `dir/`, with forward slashes.
pub fn folder_ignore_pattern(folder: &str) -> String {
    format!("{}/", folder.replace('\\', "/"))
}

/// The menu's rows.
pub fn pane_items(input: &PaneMenuInput<'_>) -> Vec<Item> {
    use PaneOp as A;
    let t = input.target;
    match (t.kind, t.list) {
        // The working-changes lists' own empty area (`status_empty_entries`): the bulk buttons' twins and
        // the folder-level rows.
        (PaneKind::Empty, list @ (PaneList::Unstaged | PaneList::Staged)) => {
            let mut out = Vec::new();
            if list == PaneList::Staged {
                out.push(row("\u{2212}", sp::UNSTAGE_ALL.get(), A::UnstageAll));
            } else {
                out.push(row("+", sp::EMPTY_CREATE_FILE.get(), A::CreateFile));
                out.push(row("+", sp::STAGE_ALL.get(), A::StageAll));
                out.push(danger(
                    "\u{2717}",
                    msg::menu_log::DISCARD_ALL.get(),
                    A::DiscardAll,
                ));
            }
            out.push(Item::Separator);
            out.push(row("\u{1F4C1}", pm::OPEN_REPO.get(), A::OpenRepoFolder));
            out.push(Item::Separator);
            out.extend(fold_rows(
                &[TreeFold::ExpandAll, TreeFold::CollapseAll],
                FoldCtx::Status,
            ));
            out
        }
        (PaneKind::Selection, list) => selection_items(input, list),
        // The `⋯` of a box too narrow for its bulk button: the same action (the terminal UI's
        // `OverflowItem::StatusBulk`).
        (PaneKind::Bulk, PaneList::Staged) => vec![row(
            "\u{2212}",
            StatusSection::Staged.bulk_label(),
            A::UnstageAll,
        )],
        (PaneKind::Bulk, _) => vec![row("+", StatusSection::Unstaged.bulk_label(), A::StageAll)],
        (PaneKind::Empty, _) => {
            let mut out = vec![
                row("+", sp::EMPTY_CREATE_FILE.get(), A::CreateFile),
                row("\u{1F4C1}", pm::OPEN_REPO.get(), A::OpenRepoFolder),
                Item::Separator,
            ];
            out.extend(fold_rows(
                &[TreeFold::ExpandAll, TreeFold::CollapseAll],
                fold_ctx(t.list),
            ));
            out
        }
        (PaneKind::Folder, PaneList::Commit | PaneList::WipAll) => {
            let folder = t.folder.clone().unwrap_or_default();
            let mut out = vec![
                needs_disk(input.on_disk, "\u{1F4C1}", sp::FO_OPEN.get(), A::OpenFolder),
                row("\u{2398}", sp::FA_COPY_PATH.get(), A::CopyPath),
                row("\u{2398}", pm::COPY_FULL_PATH.get(), A::CopyFullPath),
                Item::Separator,
                row(
                    "\u{2298}",
                    sp::fo_ignore_named(folder_ignore_pattern(&folder)),
                    A::IgnoreFolder,
                ),
                sub(
                    sp::FO_TREAT.get(),
                    vec![
                        row("\u{25A4}", sp::FO_TREAT_BINARY.get(), A::TreatFolderBinary),
                        row("\u{25A4}", sp::FO_TREAT_TEXT.get(), A::TreatFolderText),
                    ],
                ),
                convert_row(input),
                Item::Separator,
                needs_disk(input.on_disk, "+", sp::FO_CREATE_FILE.get(), A::CreateFile),
                Item::Separator,
            ];
            if t.list == PaneList::Commit {
                out.insert(
                    out.len() - 2,
                    row("\u{2398}", sp::FO_CREATE_PATCH.get(), A::CreatePatch),
                );
            }
            out.extend(fold_rows(
                &[TreeFold::ExpandBelow, TreeFold::CollapseBelow],
                fold_ctx(t.list),
            ));
            out
        }
        (PaneKind::Folder, list) => {
            let folder = t.folder.clone().unwrap_or_default();
            let staged = list == PaneList::Staged;
            let mut out = vec![if staged {
                row("\u{2212}", sp::FO_UNSTAGE.get(), A::Unstage)
            } else {
                row("+", sp::FO_STAGE.get(), A::Stage)
            }];
            if !staged {
                out.push(danger("\u{2717}", sp::FO_DISCARD.get(), A::Discard));
                out.push(row(
                    "\u{2298}",
                    sp::fo_ignore_named(folder_ignore_pattern(&folder)),
                    A::IgnoreFolder,
                ));
            }
            out.push(sub(
                sp::FO_TREAT.get(),
                vec![
                    row("\u{25A4}", sp::FO_TREAT_BINARY.get(), A::TreatFolderBinary),
                    row("\u{25A4}", sp::FO_TREAT_TEXT.get(), A::TreatFolderText),
                ],
            ));
            out.push(crate::repo_menu::convert_submenu_with(|op| {
                RepoOp::Pane(PaneOp::Convert(op))
            }));
            out.push(row("\u{2398}", sp::FO_STASH.get(), A::StashFolder));
            out.push(row("\u{2398}", sp::FO_CREATE_PATCH.get(), A::CreatePatch));
            out.push(Item::Separator);
            out.push(row("\u{1F4C1}", sp::FO_OPEN.get(), A::OpenFolder));
            out.push(row("+", sp::FO_CREATE_FILE.get(), A::CreateFile));
            out.push(Item::Separator);
            out.extend(fold_rows(
                &[TreeFold::ExpandBelow, TreeFold::CollapseBelow],
                FoldCtx::Status,
            ));
            out
        }
        (PaneKind::File, _) => file_items(input),
    }
}

/// The menu of a multi-selection (`selection_entries`): what is common to every selected file.
fn selection_items(input: &PaneMenuInput<'_>, list: PaneList) -> Vec<Item> {
    use PaneOp as A;
    let mut out = Vec::new();
    match list {
        PaneList::Unstaged => {
            out.push(row("+", sp::FA_STAGE.get(), A::Stage));
            out.push(danger("\u{2717}", sp::FA_DISCARD.get(), A::Discard));
        }
        PaneList::Staged => out.push(row("\u{2212}", sp::FA_UNSTAGE.get(), A::Unstage)),
        PaneList::Commit | PaneList::WipAll => {}
    }
    if list != PaneList::Staged {
        out.push(sub(
            sp::FM_IGNORE.get(),
            vec![
                row("\u{2298}", pm::IGNORE_THESE.get(), A::IgnoreFiles),
                row("\u{2298}", pm::IGNORE_EXTENSIONS.get(), A::IgnoreExtensions),
            ],
        ));
    }
    out.push(row("\u{25A4}", sp::FM_TREAT_BINARY.get(), A::TreatBinary));
    out.push(row("\u{25A4}", sp::FM_TREAT_TEXT.get(), A::TreatText));
    out.push(convert_row(input));
    out.push(Item::Separator);
    out.push(row("\u{2398}", pm::COPY_PATHS.get(), A::CopyPaths));
    out.push(row("\u{2398}", pm::COPY_FULL_PATHS.get(), A::CopyFullPaths));
    if list == PaneList::Commit {
        out.push(row("\u{2398}", sp::FA_CREATE_PATCH.get(), A::CreatePatch));
    }
    if list != PaneList::Staged {
        out.push(Item::Separator);
        if list == PaneList::Commit {
            out.push(row("\u{21BA}", pm::RESTORE_MANY.get(), A::Restore));
        }
        out.push(danger("\u{2717}", pm::DELETE_FILES.get(), A::Delete));
    }
    out
}

/// A commit's file row.
fn file_items(input: &PaneMenuInput<'_>) -> Vec<Item> {
    use PaneOp as A;
    let t = input.target;
    let path = t.first();
    let name = rules::name_of(path);
    let ext = rules::ext_of(path);
    let on_disk = input.on_disk;
    // The commit's list opens the commit's diff and compares with the working tree; the working tree's
    // View all files has only the file's content.
    let commit = t.list == PaneList::Commit;
    let mut out = Vec::new();
    if commit {
        out.push(row(
            "\u{2194}",
            msg::commit_files::OPEN_DIFF.get(),
            A::OpenDiff,
        ));
        if t.file_index.is_some() {
            out.push(row("\u{25A4}", pm::OPEN_FILE.get(), A::OpenFile));
        }
        out.push(needs_disk(
            on_disk,
            "\u{2194}",
            pm::DIFF_WORKING_TREE.get(),
            A::DiffWorkingTree,
        ));
    } else {
        out.push(row("\u{25A4}", pm::OPEN_FILE.get(), A::OpenFile));
    }
    out.push(row("\u{29D6}", sp::FA_FILE_HISTORY.get(), A::FileHistory));
    out.push(row("\u{2630}", sp::FA_FILE_BLAME.get(), A::FileBlame));
    out.push(Item::Separator);
    out.push(needs_disk(
        on_disk,
        "\u{270E}",
        match &input.editor_name {
            Some(name) => sp::fm_open_in(name),
            None => gitpoulpi_app::palette::vocab::status_pane::FileContextAction::OpenInEditor
                .label()
                .to_string(),
        },
        A::OpenInEditor,
    ));
    out.push(needs_disk(
        on_disk,
        "\u{2197}",
        sp::FA_OPEN_IN_DEFAULT.get(),
        A::OpenInDefault,
    ));
    // The apps for the file's type, on a read-only copy of the version the list shows.
    if let Some(open) = crate::open_with::row_for(Path::new(path)) {
        out.push(row(
            "\u{2197}",
            open.label(),
            match open {
                crate::open_with::Row::EditImage => A::EditImage,
                crate::open_with::Row::OpenWith => A::OpenWith,
            },
        ));
    }
    out.push(needs_disk(
        on_disk,
        "\u{1F4C1}",
        sp::FA_SHOW_IN_FOLDER.get(),
        A::ShowInFolder,
    ));
    out.push(needs_disk(
        on_disk,
        "\u{270E}",
        sp::FA_EDIT_FILE.get(),
        A::EditFile,
    ));
    out.push(Item::Separator);
    out.push(row("\u{2398}", sp::FA_COPY_PATH.get(), A::CopyPath));
    out.push(row("\u{2398}", pm::COPY_FULL_PATH.get(), A::CopyFullPath));
    if (commit && t.file_index.is_some()) || t.list == PaneList::WipAll {
        out.push(row("\u{2398}", sp::FA_CREATE_PATCH.get(), A::CreatePatch));
    }
    out.push(Item::Separator);
    let mut ignore = vec![row("\u{2298}", sp::fm_ignore_name(&name), A::IgnoreFile)];
    if let Some(ext) = &ext {
        ignore.push(row("\u{2298}", sp::fm_ignore_ext(ext), A::IgnoreExtension));
    }
    out.push(sub(sp::FM_IGNORE.get(), ignore));
    out.push(match input.binary {
        Some(binary) => {
            let (file, by_ext, title) = if binary {
                (
                    A::TreatFileText,
                    A::TreatExtensionText,
                    sp::FM_TREAT_TEXT.get(),
                )
            } else {
                (
                    A::TreatFileBinary,
                    A::TreatExtensionBinary,
                    sp::FM_TREAT_BINARY.get(),
                )
            };
            let mut items = vec![row("\u{25A4}", sp::fm_treat_name(&name), file)];
            if let Some(ext) = &ext {
                items.push(row("\u{25A4}", sp::fm_ignore_ext(ext), by_ext));
            }
            sub(title, items)
        }
        None => Item::off(
            glyph("\u{25A4}", sp::FM_TREAT_PENDING.get().to_string()),
            String::new(),
        ),
    });
    out.push(convert_row(input));
    out.push(Item::Separator);
    if commit {
        out.push(danger("\u{21BA}", pm::RESTORE.get(), A::Restore));
    }
    out.push(if on_disk {
        danger("\u{2717}", sp::FA_DELETE_FILE.get(), A::Delete)
    } else {
        Item::off(
            glyph("\u{2717}", sp::FA_DELETE_FILE.get().to_string()),
            pm::NOT_IN_TREE.get().to_string(),
        )
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_full_path_uses_one_kind_of_separator() {
        let rel = vec!["src/a.txt".to_string()];
        assert_eq!(
            copied_paths_with(Some(Path::new(r"D:\src\repo")), &rel, '\\'),
            vec![r"D:\src\repo\src\a.txt".to_string()]
        );
        assert_eq!(
            copied_paths_with(Some(Path::new("D:/src/repo")), &["src".to_string()], '\\'),
            vec![r"D:\src\repo\src".to_string()]
        );
        assert_eq!(
            copied_paths_with(None, &rel, '\\'),
            rel,
            "Copy path keeps git's form"
        );
        assert_eq!(
            copied_paths_with(Some(Path::new("/srv/repo")), &rel, '/'),
            vec!["/srv/repo/src/a.txt".to_string()]
        );
    }

    use crate::ref_target::FileSide;
    use crate::repo_menu::{file_items, FileMenuInput};
    use gitpoulpi_core::domain::FileStatus;

    fn labels(items: &[Item]) -> Vec<String> {
        items.iter().map(|i| i.label().to_string()).collect()
    }

    /// LFS status landed between the menu opening and git's binary answer: the rebuilt rows have an LFS
    /// row the open menu has not, and every row below it would move one down under a pointer already aimed
    /// at a row (a click on "Open with..." ran "Open in default program"). Only the rows the answer decides
    /// change; the rest keep their place, the LFS row waits for the next menu.
    #[test]
    fn a_late_binary_answer_moves_no_row_when_lfs_status_landed_meanwhile() {
        // A picture: its apps row is "Edit image in...", decided by the name alone (no OS lookup).
        let input = |lfs: Vec<RepoOp>, binary: Option<bool>| FileMenuInput {
            path: "art/pic.png",
            side: FileSide::Unstaged,
            status: Some(FileStatus::Modified),
            lfs,
            editor_name: None,
            binary,
        };
        let open = file_items(&input(Vec::new(), None));
        let fresh = file_items(&input(
            vec![RepoOp::LfsTrackFile, RepoOp::LfsTrackExtension],
            Some(true),
        ));
        assert_eq!(fresh.len(), open.len() + 1, "the state grew an LFS row");
        let before = labels(&open);
        let kept = crate::ref_menu::keep_rows(open, &fresh, binary_row);
        let after = labels(&kept);
        assert_eq!(after.len(), before.len(), "{before:?}\n{after:?}");
        for (row, (was, now)) in before.iter().zip(&after).enumerate() {
            if was == sp::FM_TREAT_PENDING.get() || was == pm::CONVERT.get() {
                continue;
            }
            assert_eq!(was, now, "row {row} moved");
        }
        assert!(!after.iter().any(|l| l == "LFS"), "{after:?}");
        // The answer's own rows did change: Treat as text, Convert grayed for a binary file.
        assert!(
            after.iter().any(|l| l == sp::FM_TREAT_TEXT.get()),
            "{after:?}"
        );
        let convert = kept
            .iter()
            .find(|i| i.label() == pm::CONVERT.get())
            .unwrap();
        assert!(
            matches!(convert, Item::Action { disabled: Some(why), .. } if why == pm::BINARY_FILE.get()),
            "{convert:?}"
        );
    }
}
