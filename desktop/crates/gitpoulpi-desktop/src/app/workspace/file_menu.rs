//! The file context menu as a part of the window: opening it (a right click on a row of the working-changes
//! lists or of a commit's files, or the menu key) and carrying out its rows. The rows are
//! `repo_menu::file_items`; the programs they start are `commands::file_ops`.
//!
//! Stage, Unstage and Discard are the working-changes pane's own ops on its selection (a right click selects
//! the row first, like any list), so a menu row and the keyboard do the same thing.

use gitpoulpi_core::domain::RuleScope;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{ClipboardItem, Context, Pixels, Point, Window};

use super::Workspace;
use crate::commands::file_ops::{self, FileOp};
use crate::commands::ops::StatusOp;
use crate::commands::staging;
use crate::commands::view_ops::OpenKind;
use crate::daemon::repo_ops as rules;
use crate::ref_target::{FileSide, RefTarget};
use crate::repo_menu::{self, FileMenuInput};

impl Workspace {
    /// A right click (or the menu key) on a file row: the file's menu at `at`.
    pub fn open_file_menu(
        &mut self,
        path: String,
        side: FileSide,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let status = self.right.read(cx).status_of(&path, side);
        let input = FileMenuInput {
            path: &path,
            side,
            status,
            lfs: self.lfs_rows_for(&path, side),
            editor_name: file_ops::editor_name(&file_ops::External::current(cx)),
            // Git's own sniff of the file on disk (a NUL byte), the answer the terminal UI's row waits for.
            binary: Some(gitpoulpi_link::binary_hint::sniff(
                &self.backend.repo_root(),
                std::path::Path::new(&path),
            )),
        };
        let items = repo_menu::file_items(&input);
        self.show_items(items, RefTarget::File(path, side), at, window, cx);
    }

    /// The file a file command acts on: the menu's, else the selected one.
    fn file_of(&self, target: Option<RefTarget>, cx: &gpui_kit::App) -> Option<(String, FileSide)> {
        match target {
            Some(RefTarget::File(p, s)) => Some((p, s)),
            _ => self.right.read(cx).current_file(),
        }
    }

    pub(in crate::app) fn run_file_op(
        &mut self,
        op: FileOp,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((path, side)) = self.file_of(target, cx) else {
            return self.say(msg::desktop::SELECT_FILE.get(), cx);
        };
        let root = self.backend.repo_root();
        let builtin = file_ops::editor_is_builtin(&file_ops::External::current(cx));
        match op {
            FileOp::EditFile
            | FileOp::OpenInBuiltinEditor
            | FileOp::OpenMergeEditor
            | FileOp::ResolveUsing(_) => self.run_view_file_op(op, path, window, cx),
            FileOp::OpenInEditor if builtin => {
                self.run_view_file_op(FileOp::OpenInBuiltinEditor, path, window, cx)
            }
            FileOp::Stage | FileOp::Unstage | FileOp::Discard => {
                let status_op = match op {
                    FileOp::Stage => StatusOp::StageSelected,
                    FileOp::Unstage => StatusOp::UnstageSelected,
                    _ => StatusOp::DiscardSelected,
                };
                self.right.update(cx, |r, cx| {
                    r.select_file(&path, side, cx);
                    staging::run_status(r, status_op, window, cx)
                });
            }
            FileOp::CreatePatch => self.patch_of_file(path, window, cx),
            FileOp::ExternalDiff => {
                let template = file_ops::External::current(cx).diff_tool;
                let staged = side == FileSide::Staged;
                let said = msg::status_list::opening_diff_tool(&path);
                // Reads the blobs with git, off the render thread; a failure is said when it comes.
                cx.spawn(async move |this, cx| {
                    let rel = path.clone();
                    let done = cx
                        .background_executor()
                        .spawn(async move {
                            file_ops::open_external_diff(&root, &rel, staged, &template)
                        })
                        .await;
                    if let Err(why) = done {
                        let _ =
                            this.update(cx, |_, cx| crate::commands::status::set_error(cx, why));
                    }
                })
                .detach();
                self.say(said, cx);
            }
            FileOp::DeleteFile => self.ask_delete_file(path, window, cx),
            FileOp::IgnoreFile | FileOp::IgnoreExtension | FileOp::IgnoreFolder => {
                let scope = match op {
                    FileOp::IgnoreFile => RuleScope::File,
                    FileOp::IgnoreExtension => RuleScope::Extension,
                    _ => RuleScope::Folder,
                };
                let target_path = if scope == RuleScope::Folder {
                    match rules::folder_of(&path) {
                        Some(f) => f,
                        None => return self.say(msg::desktop::SELECT_FILE.get(), cx),
                    }
                } else {
                    path.clone()
                };
                match rules::ignore_action(&target_path, scope) {
                    Some(action) => {
                        let pattern =
                            rules::ignore_pattern(&target_path, scope).unwrap_or_default();
                        self.backend.submit(action);
                        self.say(msg::status_list::ignoring_in(&pattern, ".gitignore"), cx);
                    }
                    None => self.say(msg::status_list::NO_EXTENSION.get(), cx),
                }
            }
            FileOp::TreatFileBinary
            | FileOp::TreatFileText
            | FileOp::TreatExtensionBinary
            | FileOp::TreatExtensionText => {
                use gitpoulpi_core::domain::{RuleKind, Treat};
                let (scope, treat) = match op {
                    FileOp::TreatFileBinary => (RuleScope::File, Treat::Binary),
                    FileOp::TreatFileText => (RuleScope::File, Treat::Text),
                    FileOp::TreatExtensionBinary => (RuleScope::Extension, Treat::Binary),
                    _ => (RuleScope::Extension, Treat::Text),
                };
                let Some(pattern) = gitpoulpi_core::domain::rule_pattern(
                    RuleKind::Attributes,
                    ".gitattributes",
                    &path,
                    scope,
                ) else {
                    return self.say(msg::status_list::NO_EXTENSION.get(), cx);
                };
                self.backend
                    .submit(rules::treat_action(&path, scope, treat));
                let said = if treat == Treat::Binary {
                    msg::status_list::treating_binary(&path, &pattern, ".gitattributes")
                } else {
                    msg::status_list::treating_text(&path, &pattern, ".gitattributes")
                };
                self.say(said, cx);
            }
            FileOp::Convert(op) => {
                self.backend.submit(Action::ConvertFiles {
                    paths: vec![path.replace('\\', "/")],
                    op,
                });
            }
            FileOp::StashFile => {
                self.backend.submit(Action::StashFile(path.clone().into()));
                self.say(msg::status_list::stashing(&path), cx);
            }
            FileOp::OpenInEditor | FileOp::OpenInDefault | FileOp::ShowInFolder => {
                let file = file_ops::absolute(&root, &path);
                if !file.exists() {
                    return self.say(msg::desktop::FILE_NOT_ON_DISK.get(), cx);
                }
                let ext = file_ops::External::current(cx);
                let started = match op {
                    FileOp::OpenInEditor => file_ops::open_in_editor(&ext, &file),
                    FileOp::OpenInDefault => file_ops::open_in_default(&file),
                    _ => file_ops::show_in_folder(&ext, &file),
                };
                match started {
                    Ok(what) => self.say(msg::desktop::launched(&what), cx),
                    Err(why) => crate::commands::status::set_error(
                        cx,
                        msg::menu_repo::start_failed(file.to_string_lossy(), &why),
                    ),
                }
            }
            FileOp::CopyPath => {
                cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                self.say(msg::commit_files::copied_path(&path), cx);
            }
            FileOp::History | FileOp::Blame => {
                let kind = if op == FileOp::History {
                    OpenKind::History
                } else {
                    OpenKind::Blame
                };
                match self.target_of(path.into(), side, cx) {
                    Some(target) => self.open_kind(kind, target, window, cx),
                    None => self.say(msg::desktop::SELECT_FILE.get(), cx),
                }
            }
        }
    }
}
