//! The working-changes folder menu and Create File. A folder row's menu is a numbered list (a right click on
//! the row, or "Working Changes: Open Selected Folder Menu" with the keyboard): stage or unstage the folder,
//! discard what is under it (asks first), stash it, a patch of it, open it in the file explorer, a new file
//! in it. Create File asks for the name (checked as the terminal UI does), creates the empty file and opens
//! it in the built-in editor; it shows up in Unstaged as untracked.
//!
//! Every row is one submitted action (one undo entry), except the patch and the file explorer, which
//! change nothing in the repository, and Create File, which writes a file the journal does not track.

use std::path::{Path, PathBuf};

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::PatchSource;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::file_ops::{self, FileOp};
use crate::commands::new_file;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};

/// One row of the folder menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FolderAction {
    Stage,
    Unstage,
    Discard,
    Stash,
    Patch,
    OpenFolder,
    CreateFile,
}

impl FolderAction {
    fn label(self) -> String {
        use msg::status_pane as m;
        match self {
            Self::Stage => m::FO_STAGE.get().to_string(),
            Self::Unstage => m::FO_UNSTAGE.get().to_string(),
            Self::Discard => m::FO_DISCARD.get().to_string(),
            Self::Stash => m::FO_STASH.get().to_string(),
            Self::Patch => m::FO_CREATE_PATCH.get().to_string(),
            Self::OpenFolder => m::FO_OPEN.get().to_string(),
            Self::CreateFile => m::FO_CREATE_FILE.get().to_string(),
        }
    }
}

/// The rows of a folder's menu: the Staged list swaps Stage for Unstage and has no Discard.
fn rows_for(section: StatusSection) -> Vec<FolderAction> {
    use FolderAction as A;
    let mut rows = match section {
        StatusSection::Staged => vec![A::Unstage],
        StatusSection::Unstaged => vec![A::Stage, A::Discard],
    };
    rows.extend([A::Stash, A::Patch, A::OpenFolder, A::CreateFile]);
    rows
}

impl Workspace {
    /// The menu of the folder row `path` of `section`.
    pub fn open_folder_menu(
        &mut self,
        path: String,
        section: StatusSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = rows_for(section);
        let spec = Spec {
            title: format!("{path}/"),
            lines: Vec::new(),
            choices: rows
                .iter()
                .map(|a| match a {
                    FolderAction::Discard => Choice::destructive(a.label()),
                    _ => Choice::new(a.label()),
                })
                .collect(),
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                let (path, action) = (path.clone(), rows[ix]);
                with_workspace(cx, move |ws, window, cx| {
                    ws.run_folder_action(action, path, section, window, cx)
                });
            },
            || {},
        );
    }

    fn run_folder_action(
        &mut self,
        action: FolderAction,
        folder: String,
        section: StatusSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = PathBuf::from(&folder);
        match action {
            FolderAction::Stage => {
                self.backend.submit(Action::StageFolder(path));
                self.say(msg::status_pane::FO_STAGE.get(), cx);
            }
            FolderAction::Unstage => {
                self.backend.submit(Action::UnstageFolder(path));
                self.say(msg::status_pane::FO_UNSTAGE.get(), cx);
            }
            FolderAction::Discard => {
                let under = self.right.read(cx).files_under(section, &folder);
                if under.is_empty() {
                    return self.say(msg::status_list::nothing_under(&folder), cx);
                }
                let paths: Vec<PathBuf> = under.into_iter().map(PathBuf::from).collect();
                self.right
                    .update(cx, |r, cx| r.ask_discard(paths, window, cx));
            }
            FolderAction::Stash => {
                self.backend.submit(Action::StashFile(path));
                self.say(msg::status_list::stashing(format!("{folder}/")), cx);
            }
            FolderAction::Patch => {
                let name = Path::new(&folder)
                    .file_name()
                    .map_or_else(|| "wip".to_string(), |n| n.to_string_lossy().into_owned());
                self.start_patch(
                    PatchSource::WorkingTree {
                        paths: vec![folder],
                    },
                    name,
                    window,
                    cx,
                );
            }
            FolderAction::OpenFolder => {
                let dir = file_ops::absolute(&self.backend.repo_root(), &folder);
                let ext = file_ops::External::current(cx);
                match file_ops::open_folder(&ext, &dir) {
                    Ok(_) => self.say(msg::status_list::opened_folder(&folder), cx),
                    Err(why) => crate::commands::status::set_error(cx, why),
                }
            }
            FolderAction::CreateFile => self.start_create_file(folder, window, cx),
        }
    }

    /// "Open Link in Message...": the web addresses of the selected commit's message, one question each.
    pub fn open_message_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let urls = self
            .log
            .read(cx)
            .selected_message()
            .map(|m| crate::commands::message_links::find(&m))
            .unwrap_or_default();
        match urls.as_slice() {
            [] => self.say(msg::link_confirm::NONE.get(), cx),
            [one] => crate::panels::item::ask_open(one.clone(), window, cx),
            _ => {
                let spec = Spec {
                    title: msg::link_confirm::TITLE.get().to_string(),
                    lines: Vec::new(),
                    choices: urls
                        .iter()
                        .map(|u| Choice::new(u.clone()))
                        .chain([Choice::new(msg::dialog::CANCEL.get())])
                        .collect(),
                    hint: String::new(),
                    highlight_first: true,
                    yes_no_keys: false,
                };
                dialogs::open(
                    window,
                    cx,
                    spec,
                    move |ix, cx| {
                        if let Some(url) = urls.get(ix).cloned() {
                            with_workspace(cx, move |_, window, cx| {
                                crate::panels::item::ask_open(url, window, cx)
                            });
                        }
                    },
                    || {},
                );
            }
        }
    }

    /// Create a file: asks for the name (relative to `folder`, the repository root when empty).
    pub fn start_create_file(
        &mut self,
        folder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.backend.repo_root();
        let title = if folder.is_empty() {
            msg::menu_inline::BOX_NEW_FILE_ROOT.get().to_string()
        } else {
            msg::menu_inline::box_new_file(&folder)
        };
        let spec = FormSpec {
            title,
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::menu_inline::BOX_NEW_FILE_ROOT.get(),
                msg::menu_inline::PLACEHOLDER_FILE.get(),
                "",
            )],
            submit: msg::menu_inline::CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let (check_root, check_folder) = (root.clone(), PathBuf::from(&folder));
        form_dialog::open(
            window,
            cx,
            spec,
            move |v| new_file::validate(&check_root, &check_folder, v.text(0)).map(|_| ()),
            move |v, _, cx| {
                let (name, folder) = (v.text(0).to_string(), PathBuf::from(&folder));
                let root = root.clone();
                with_workspace(cx, move |ws, window, cx| {
                    match new_file::create(&root, &folder, &name) {
                        Ok(relative) => {
                            ws.say(msg::input::created(relative.display()), cx);
                            ws.run_view_file_op(
                                FileOp::OpenInBuiltinEditor,
                                relative.to_string_lossy().replace('\\', "/"),
                                window,
                                cx,
                            );
                        }
                        Err(why) => ws.say(why, cx),
                    }
                });
            },
        );
    }
}
