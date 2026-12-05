//! The working-changes folder rows' actions and Create File. A folder row's menu is the terminal UI's
//! (`pane_menu`: stage or unstage the folder, discard what is under it (asks first), ignore it, treat and
//! convert its files, stash it, a patch of it, open it in the file explorer, a new file in it, fold below); a
//! right click on the row, or "Working Changes: Open Selected Folder Menu" with the keyboard, opens it. Create
//! File asks for the name (checked as the terminal UI does), creates the empty file and opens it in the
//! built-in editor; it shows up in Unstaged as untracked.
//!
//! Every row is one submitted action (one undo entry), except the patch and the file explorer, which
//! change nothing in the repository, and Create File, which writes a file the journal does not track.

use std::path::PathBuf;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::file_ops::{self, FileOp};
use crate::commands::new_file;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};
use crate::pane_menu::{PaneList, PaneOp, PaneTarget};

impl Workspace {
    /// The rows of a folder's menu that act on the working-changes lists' folder as a whole.
    pub(super) fn run_folder_pane_op(
        &mut self,
        op: PaneOp,
        target: &PaneTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = target.folder.clone().unwrap_or_default();
        let path = PathBuf::from(&folder);
        let section = match target.list {
            PaneList::Staged => StatusSection::Staged,
            _ => StatusSection::Unstaged,
        };
        match op {
            PaneOp::Stage => {
                self.backend.submit(Action::StageFolder(path));
                self.say(msg::status_pane::FO_STAGE.get(), cx);
            }
            PaneOp::Unstage => {
                self.backend.submit(Action::UnstageFolder(path));
                self.say(msg::status_pane::FO_UNSTAGE.get(), cx);
            }
            PaneOp::Discard => {
                let under = self.right.read(cx).files_under(section, &folder);
                if under.is_empty() {
                    return self.say(msg::status_list::nothing_under(&folder), cx);
                }
                let paths: Vec<PathBuf> = under.into_iter().map(PathBuf::from).collect();
                self.right
                    .update(cx, |r, cx| r.ask_discard(paths, window, cx));
            }
            PaneOp::StashFolder => {
                self.backend.submit(Action::StashFile(path));
                self.say(msg::status_list::stashing(format!("{folder}/")), cx);
            }
            PaneOp::OpenFolder => {
                let dir = file_ops::absolute(&self.backend.repo_root(), &folder);
                let ext = file_ops::External::current(cx);
                match file_ops::open_folder(&ext, &dir) {
                    Ok(_) => self.say(msg::status_list::opened_folder(&folder), cx),
                    Err(why) => crate::commands::status::set_error(cx, why),
                }
            }
            _ => {}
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

    /// Create a file: asks for the name (relative to `folder`, the repository root when empty), inline in
    /// the Unstaged list as the terminal UI does, or in the small name box when the list is not on screen.
    pub fn start_create_file(
        &mut self,
        folder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inline = self
            .right
            .update(cx, |r, cx| r.begin_new_file(folder.clone(), window, cx));
        if !inline {
            self.create_file_in_box(folder, window, cx);
        }
    }

    /// Enter in the inline box: a refused name stays in the box with the reason below it, an accepted one
    /// closes it and the file is created and opened.
    pub(in crate::app) fn create_file_inline(
        &mut self,
        folder: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (root, folder) = (self.backend.repo_root(), PathBuf::from(folder));
        if let Err(why) = new_file::validate(&root, &folder, &name) {
            self.right.update(cx, |r, cx| r.refuse_new_file(why, cx));
            return;
        }
        self.right.update(cx, |r, cx| r.end_new_file(window, cx));
        self.file_created(new_file::create(&root, &folder, &name), window, cx);
    }

    /// A file was created (or could not be): said, then opened in the built-in editor.
    fn file_created(
        &mut self,
        made: Result<PathBuf, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match made {
            Ok(relative) => {
                self.say(msg::input::created(relative.display()), cx);
                self.run_view_file_op(
                    FileOp::OpenInBuiltinEditor,
                    relative.to_string_lossy().replace('\\', "/"),
                    window,
                    cx,
                );
            }
            Err(why) => self.say(why, cx),
        }
    }

    /// The small name box, when the Unstaged list cannot carry the field.
    fn create_file_in_box(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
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
                msg::menu_inline::PLACEHOLDER_FILE,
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
                    ws.file_created(new_file::create(&root, &folder, &name), window, cx)
                });
            },
        );
    }
}
