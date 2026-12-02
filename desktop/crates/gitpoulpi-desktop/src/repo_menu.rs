//! The rows of the menus the worktree, submodule, remote, LFS and file commands open. They are the ref menu's
//! [`Item`]s (one view, one keyboard behaviour), each carrying a [`RepoOp`]: the terminal UI's rows in its
//! order, with the ones the desktop cannot run (the daemon has no such operation) present and dimmed with
//! the reason.

use gitpoulpi_config::OpenInEntry;
use gitpoulpi_core::domain::{FileStatus, LfsRepoStatus, Submodule, Worktree};
use gitpoulpi_i18n::msg;

use crate::commands::file_ops::FileOp;
use crate::commands::refs_ops::RefOp;
use crate::commands::repo_ops::RepoOp;
use crate::daemon::repo_ops as rules;
use crate::ref_menu::Item;

/// The terminal UI's context menus carry no glyph in front of a row, so the desktop's do not either.
fn glyph(_glyph: &str, text: String) -> String {
    text
}
use crate::ref_target::FileSide;

fn row(g: &str, label: impl Into<String>, op: RepoOp) -> Item {
    Item::act(glyph(g, label.into()), RefOp::Repo(op))
}

fn danger(g: &str, label: impl Into<String>, op: RepoOp) -> Item {
    Item::danger(glyph(g, label.into()), RefOp::Repo(op))
}

fn file_row(g: &str, label: impl Into<String>, op: FileOp) -> Item {
    row(g, label, RepoOp::File(op))
}

fn sub(label: impl Into<String>, items: Vec<Item>) -> Item {
    Item::Submenu {
        label: label.into(),
        items,
    }
}

/// The WORKTREES header's `+` menu. "From the selected commit" is grayed (with the reason) while the Log has
/// no commit selected (the terminal UI's `worktree_plus_entries`).
pub fn worktree_plus(commit_selected: bool) -> Vec<Item> {
    use msg::worktree_manage as m;
    vec![
        row("\u{229E}", m::PLUS_HEAD.get(), RepoOp::WorktreeFromHead),
        if commit_selected {
            row("\u{229E}", m::PLUS_COMMIT.get(), RepoOp::WorktreeAtCommit)
        } else {
            Item::off(
                glyph("\u{229E}", m::PLUS_COMMIT.get().to_string()),
                m::SELECT_A_COMMIT.get().to_string(),
            )
        },
        row("\u{229E}", m::PLUS_CHOOSE.get(), RepoOp::WorktreeChoose),
    ]
}

/// The "Open in" entries of a worktree (their plain labels, like the terminal UI's submenu).
pub fn open_in_rows(entries: &[OpenInEntry]) -> Vec<Item> {
    entries
        .iter()
        .take(u8::MAX as usize)
        .enumerate()
        .map(|(i, e)| {
            Item::act(
                e.label.clone(),
                RefOp::Repo(RepoOp::WorktreeOpenIn(i as u8)),
            )
        })
        .collect()
}

/// The menu of a worktree row (the terminal UI's `worktree_menu_entries`): Open in a new tab, the Open in
/// submenu, then Merge into... (a worktree on a branch) and Remove worktree... (never the main one).
pub fn worktree_items(w: &Worktree, entries: &[OpenInEntry]) -> Vec<Item> {
    use msg::worktree_manage as m;
    let mut rows = vec![row(
        "\u{2197}",
        m::MENU_OPEN_TAB.get(),
        RepoOp::WorktreeOpen,
    )];
    rows.push(if entries.is_empty() {
        Item::off(
            glyph("\u{25B6}", m::MENU_OPEN_IN_NONE.get().to_string()),
            m::MENU_OPEN_IN_NONE_WHY.get().to_string(),
        )
    } else {
        sub(
            glyph("\u{25B6}", m::MENU_OPEN_IN.get().to_string()),
            open_in_rows(entries),
        )
    });
    let mut more = Vec::new();
    if let Some(branch) = &w.branch {
        more.push(row(
            "\u{2933}",
            m::menu_merge(branch),
            RepoOp::WorktreeMergeInto,
        ));
    }
    if !w.is_main {
        more.push(danger(
            "\u{2717}",
            m::MENU_REMOVE.get(),
            RepoOp::WorktreeRemove,
        ));
    }
    if !more.is_empty() {
        rows.push(Item::Separator);
        rows.extend(more);
    }
    rows
}

/// The menu of a submodule row (the terminal UI's rows): Update, Init, a rule, Open.
pub fn submodule_items(_s: &Submodule) -> Vec<Item> {
    use msg::menu_ref as m;
    vec![
        row(
            "\u{21E9}",
            m::SUBMODULE_UPDATE.get(),
            RepoOp::SubmoduleUpdate,
        ),
        row("\u{2022}", m::SUBMODULE_INIT.get(), RepoOp::SubmoduleInit),
        Item::Separator,
        row("\u{2197}", m::SUBMODULE_OPEN.get(), RepoOp::SubmoduleOpen),
    ]
}

/// The menu of a remote (its name in the REMOTE section), the terminal UI's `remote_menu_entries`: Set as
/// default is not offered on the default remote.
pub fn remote_items(name: &str, is_default: bool, hidden: bool, leftover: bool) -> Vec<Item> {
    use msg::remotes as m;
    // A namespace no remote is configured for (a leftover): nothing here can fetch, push or edit an address
    // that does not exist, so the menu offers the two things that make sense (the terminal UI's
    // `leftover_menu_entries`).
    if leftover {
        let mut rows = vec![
            row("\u{2398}", m::COPY_NAME.get(), RepoOp::RemoteCopyName),
            Item::Separator,
            row("\u{270E}", m::add_as_remote(name), RepoOp::RemoteEdit),
            Item::Separator,
        ];
        rows.push(if hidden {
            row(
                "\u{2299}",
                m::SHOW_REMOTE_IN_GRAPH.get(),
                RepoOp::RemoteGraph { hide: false },
            )
        } else {
            row(
                "\u{2299}",
                m::HIDE_REMOTE_IN_GRAPH.get(),
                RepoOp::RemoteGraph { hide: true },
            )
        });
        rows.push(danger(
            "\u{2717}",
            m::REMOVE_LEFTOVER.get(),
            RepoOp::RemoteRemove,
        ));
        return rows;
    }
    let mut rows = vec![
        row("\u{27F2}", m::fetch_remote(name), RepoOp::RemoteFetch),
        Item::Separator,
        row("\u{2398}", m::COPY_NAME.get(), RepoOp::RemoteCopyName),
        row("\u{2398}", m::COPY_LINK.get(), RepoOp::RemoteCopyLink),
        Item::Separator,
    ];
    if !is_default {
        rows.push(row(
            "\u{2713}",
            m::SET_DEFAULT.get(),
            RepoOp::RemoteSetDefault,
        ));
    }
    rows.push(row("\u{270E}", m::edit_remote(name), RepoOp::RemoteEdit));
    rows.push(Item::Separator);
    rows.push(if hidden {
        row(
            "\u{2299}",
            m::SHOW_REMOTE_IN_GRAPH.get(),
            RepoOp::RemoteGraph { hide: false },
        )
    } else {
        row(
            "\u{2299}",
            m::HIDE_REMOTE_IN_GRAPH.get(),
            RepoOp::RemoteGraph { hide: true },
        )
    });
    rows.push(danger(
        "\u{2717}",
        m::remove_remote(name),
        RepoOp::RemoteRemove,
    ));
    rows
}

/// What hovering the rows of a remote's menu says, by the row's label (the terminal UI's `tooltip` of
/// `RemoteUiAction`: Fetch and Set as default have one, the other rows say it all).
pub fn remote_tips(name: &str) -> Vec<(String, String)> {
    use msg::remotes as m;
    vec![
        (m::fetch_remote(name), m::tip_fetch_remote(name)),
        (m::SET_DEFAULT.get().to_string(), m::tip_set_default(name)),
    ]
}

/// The LFS button's menu. `usable` is `Some(reason)` while git-lfs cannot run.
pub fn lfs_items(status: Option<&LfsRepoStatus>, usable: Option<String>) -> Vec<Item> {
    use msg::lfs_ui as m;
    if let Some(why) = usable {
        return vec![
            Item::off(
                glyph("\u{21E3}", m::MENU_FETCH_ALL.get().to_string()),
                why.clone(),
            ),
            row(
                "\u{2197}",
                msg::palette::LFS_OPEN_INSTALL_PAGE.get(),
                RepoOp::LfsInstallPage,
            ),
        ];
    }
    let mut rows = Vec::new();
    if status.is_some_and(|s| !s.filters_configured || !s.hooks_installed) {
        rows.push(row(
            "\u{2699}",
            msg::palette::LFS_INITIALIZE_FOR_THIS_REPOSITORY.get(),
            RepoOp::LfsInit,
        ));
        rows.push(Item::Separator);
    }
    rows.push(row(
        "\u{21E3}",
        m::MENU_FETCH_ALL.get(),
        RepoOp::LfsFetchAll,
    ));
    rows.push(row(
        "\u{2713}",
        m::MENU_CHECKOUT_ALL.get(),
        RepoOp::LfsCheckout,
    ));
    rows.push(row("\u{21E9}", m::MENU_PULL_ALL.get(), RepoOp::LfsPull));
    rows.push(row("\u{21E7}", m::MENU_PUSH_ALL.get(), RepoOp::LfsPushAll));
    rows.push(row("\u{2702}", m::MENU_PRUNE.get(), RepoOp::LfsPrune));
    rows.push(Item::Separator);
    rows.push(row(
        "+",
        msg::palette::LFS_TRACK_PATTERN.get(),
        RepoOp::LfsTrackPattern,
    ));
    rows.push(row(
        "-",
        msg::palette::LFS_UNTRACK_PATTERN.get(),
        RepoOp::LfsUntrackPattern,
    ));
    rows.push(row(
        "\u{1F512}",
        msg::palette::LFS_SHOW_LOCKS.get(),
        RepoOp::LfsShowLocks,
    ));
    rows
}

/// What a file row's menu is built from.
pub struct FileMenuInput<'a> {
    pub path: &'a str,
    pub side: FileSide,
    /// The row's own status (the index status in Staged, the working tree's in Unstaged).
    pub status: Option<FileStatus>,
    /// The LFS rows the file gets (none when LFS is off or unusable).
    pub lfs: Vec<RepoOp>,
    /// "code", "notepad++", ... for the `Open in <editor>` row; `None` words it without a name.
    pub editor_name: Option<String>,
    /// Whether git diffs the file as binary (`None`: git has not answered yet, the Treat and Convert rows are
    /// grayed-out placeholders until it does).
    pub binary: Option<bool>,
}

/// The `Convert >` submenu of a file (Encoding, Line endings, Indentation), the terminal UI's `convert_submenu`.
fn convert_submenu() -> Item {
    convert_submenu_with(|op| RepoOp::File(FileOp::Convert(op)))
}

/// The `Convert >` submenu whose rows run `wrap(op)`.
pub(crate) fn convert_submenu_with(
    wrap: impl Fn(gitpoulpi_core::textconv::ConvertOp) -> RepoOp,
) -> Item {
    use gitpoulpi_core::textconv::{ConvertOp, Eol};
    use msg::pane_menu as pm;
    let op = |label: String, op: ConvertOp| row("\u{25A4}", label, wrap(op));
    let encodings = gitpoulpi_core::textconv::ALL
        .iter()
        .map(|c| op(c.name().to_string(), ConvertOp::Encoding(*c)))
        .collect();
    let eols = [Eol::Lf, Eol::Crlf, Eol::Cr]
        .into_iter()
        .map(|e| op(e.code().unwrap_or("").to_string(), ConvertOp::Eol(e)))
        .collect();
    let mut indent = Vec::new();
    for size in [1usize, 2, 3, 4, 5, 6, 7, 8] {
        indent.push(op(
            pm::indent_spaces(size as u64),
            ConvertOp::Indent { tabs: false, size },
        ));
    }
    for size in [2usize, 3, 4, 8] {
        indent.push(op(
            pm::indent_tabs(size as u64),
            ConvertOp::Indent { tabs: true, size },
        ));
    }
    sub(
        pm::CONVERT.get(),
        vec![
            sub(pm::CONVERT_ENCODING.get(), encodings),
            sub(pm::CONVERT_EOL.get(), eols),
            sub(pm::CONVERT_INDENT.get(), indent),
        ],
    )
}

/// The menu of a file, in the terminal UI's order and with its rows (`status_pane::file_context_entries`):
/// Stage or Unstage (with the key), Discard, Ignore, Treat as, Convert, LFS and Stash, the History and Blame,
/// the external diff and the apps, Copy path and Create patch, Edit and Delete. An untracked file drops
/// Discard and the history rows; the Staged list drops Discard and Ignore. A commit's file has the viewing
/// rows only.
pub fn file_items(input: &FileMenuInput<'_>) -> Vec<Item> {
    use gitpoulpi_app::palette::vocab::status_pane::FileContextAction as A;
    use msg::pane_menu as pm;
    use msg::status_pane as m;
    let path = input.path;
    let name = rules::name_of(path);
    let ext = rules::ext_of(path);
    let working = input.side != FileSide::Commit;
    let staged = input.side == FileSide::Staged;
    let untracked = matches!(input.status, Some(FileStatus::Untracked));
    let on_disk = !matches!(input.status, Some(FileStatus::Deleted));
    let mut rows = Vec::new();
    if matches!(input.status, Some(FileStatus::Conflicted)) {
        return conflicted_items();
    }
    if working {
        rows.push(if staged {
            file_row("\u{2212}", A::Unstage.label(), FileOp::Unstage)
                .keyed(gitpoulpi_app::keymap::Action::GitUnstageFile)
        } else {
            file_row("+", A::Stage.label(), FileOp::Stage)
                .keyed(gitpoulpi_app::keymap::Action::GitStageFile)
        });
        if !staged && !untracked {
            rows.push(danger(
                "\u{2717}",
                A::Discard.label(),
                RepoOp::File(FileOp::Discard),
            ));
        }
        if !staged {
            let mut ignore = vec![file_row(
                "\u{2298}",
                m::fm_ignore_name(&name),
                FileOp::IgnoreFile,
            )];
            if let Some(ext) = &ext {
                ignore.push(file_row(
                    "\u{2298}",
                    m::fm_ignore_ext(ext),
                    FileOp::IgnoreExtension,
                ));
            }
            rows.push(sub(m::FM_IGNORE.get(), ignore));
        }
        // A text file offers Binary, a binary one Text, each for this file or for its extension; until git has
        // answered the row is a placeholder (attributes decide, not content), and Convert keeps its place so a
        // click aimed at the rows below cannot land on another one when the answer arrives.
        match input.binary {
            None => rows.push(Item::off(
                glyph("\u{25A4}", m::FM_TREAT_PENDING.get().to_string()),
                String::new(),
            )),
            Some(binary) => {
                let (title, file, by_ext) = if binary {
                    (
                        m::FM_TREAT_TEXT.get(),
                        FileOp::TreatFileText,
                        FileOp::TreatExtensionText,
                    )
                } else {
                    (
                        m::FM_TREAT_BINARY.get(),
                        FileOp::TreatFileBinary,
                        FileOp::TreatExtensionBinary,
                    )
                };
                let mut items = vec![file_row("\u{25A4}", m::fm_treat_name(&name), file)];
                if let Some(ext) = &ext {
                    items.push(file_row("\u{25A4}", m::fm_ignore_ext(ext), by_ext));
                }
                rows.push(sub(title, items));
            }
        }
        if on_disk {
            rows.push(match input.binary {
                Some(false) => convert_submenu(),
                Some(true) => Item::off(
                    glyph("\u{25A4}", pm::CONVERT.get().to_string()),
                    pm::BINARY_FILE.get().to_string(),
                ),
                None => Item::off(
                    glyph("\u{25A4}", pm::CONVERT.get().to_string()),
                    String::new(),
                ),
            });
        }
        if !input.lfs.is_empty() {
            let items = input
                .lfs
                .iter()
                .map(|&op| {
                    let label = match op {
                        RepoOp::LfsTrackFile => m::fm_track_name(&name),
                        RepoOp::LfsTrackExtension => m::fm_track_ext(ext.as_deref().unwrap_or("")),
                        RepoOp::LfsLock => A::LfsLock.label().to_string(),
                        RepoOp::LfsUnlock => A::LfsUnlock.label().to_string(),
                        _ => A::LfsForceUnlock.label().to_string(),
                    };
                    row("\u{25A3}", label, op)
                })
                .collect();
            rows.push(sub("LFS", items));
        }
        rows.push(file_row(
            "\u{2398}",
            A::StashFile.label(),
            FileOp::StashFile,
        ));
        rows.push(Item::Separator);
    }
    if !untracked {
        rows.push(file_row(
            "\u{29D6}",
            A::FileHistory.label(),
            FileOp::History,
        ));
        rows.push(file_row("\u{2630}", A::FileBlame.label(), FileOp::Blame));
        rows.push(Item::Separator);
    }
    if working {
        rows.push(if untracked {
            Item::off(
                glyph("\u{2194}", A::ExternalDiff.label().to_string()),
                m::FM_UNTRACKED.get().to_string(),
            )
        } else {
            file_row("\u{2194}", A::ExternalDiff.label(), FileOp::ExternalDiff)
        });
    }
    if on_disk {
        rows.push(file_row(
            "\u{270E}",
            match &input.editor_name {
                Some(name) => m::fm_open_in(name),
                None => A::OpenInEditor.label().to_string(),
            },
            FileOp::OpenInEditor,
        ));
        rows.push(file_row(
            "\u{2197}",
            A::OpenInDefault.label(),
            FileOp::OpenInDefault,
        ));
        // The apps for the file's type: the image editors for a picture, else the OS's list.
        if let Some(open) = crate::open_with::row_for(std::path::Path::new(path)) {
            rows.push(file_row(
                "\u{2197}",
                open.label(),
                match open {
                    crate::open_with::Row::EditImage => FileOp::EditImage,
                    crate::open_with::Row::OpenWith => FileOp::OpenWith,
                },
            ));
        }
        rows.push(file_row(
            "\u{1F4C1}",
            A::ShowInFolder.label(),
            FileOp::ShowInFolder,
        ));
    }
    rows.push(Item::Separator);
    rows.push(file_row("\u{2398}", A::CopyPath.label(), FileOp::CopyPath));
    if working {
        rows.push(file_row(
            "\u{2398}",
            A::CreatePatch.label(),
            FileOp::CreatePatch,
        ));
    }
    if on_disk {
        rows.push(Item::Separator);
        rows.push(file_row("\u{270E}", A::EditFile.label(), FileOp::EditFile));
        if working {
            rows.push(danger(
                "\u{2717}",
                A::DeleteFile.label(),
                RepoOp::File(FileOp::DeleteFile),
            ));
        }
    }
    rows
}

/// The menu of a conflicted file, in the terminal UI's order: the resolution leads (staging an unmerged path
/// without choosing a side is what produces a commit full of conflict markers, so plain Stage is left off).
fn conflicted_items() -> Vec<Item> {
    use gitpoulpi_app::palette::vocab::status_pane::FileContextAction as A;
    use gitpoulpi_core::domain::ConflictSide as S;
    vec![
        file_row(
            "\u{2726}",
            A::OpenMergeEditor.label(),
            FileOp::OpenMergeEditor,
        ),
        Item::Separator,
        file_row(
            "\u{2713}",
            A::ResolveUsing(S::Ours).label(),
            FileOp::ResolveUsing(S::Ours),
        ),
        file_row(
            "\u{2713}",
            A::ResolveUsing(S::Theirs).label(),
            FileOp::ResolveUsing(S::Theirs),
        ),
        file_row(
            "\u{2713}",
            A::ResolveUsing(S::Base).label(),
            FileOp::ResolveUsing(S::Base),
        ),
        Item::Separator,
        file_row("\u{29D6}", A::FileHistory.label(), FileOp::History),
        file_row("\u{2630}", A::FileBlame.label(), FileOp::Blame),
        Item::Separator,
        file_row("\u{2194}", A::ExternalDiff.label(), FileOp::ExternalDiff),
        file_row("\u{2398}", A::CopyPath.label(), FileOp::CopyPath),
    ]
}
