//! Making a repository from the Home tab: the Clone form (URL, destination folder, folder name, shallow)
//! and the Init form (folder, name, initial branch). Both send the daemon requests the terminal UI sends,
//! on the Home tab's link (`daemon::repo_make`), so a clone is a daemon job: the status line's jobs
//! indicator shows it, its cross cancels it. The new repository opens in its own tab when the work ends.

use std::path::PathBuf;

use gitpoulpi_core::domain::{CloneOptions, InitOptions, RepoRef};
use gitpoulpi_i18n::msg;
use gpui_kit::{Context, Window};

use super::{store, Shell};
use crate::commands::status;
use crate::daemon::repo_make::expand_home;
use crate::form_dialog::{self, Field, FormSpec, Values};
use crate::prefs::PrefsStore;

/// The folder an init form's values name, or why they cannot be used.
pub fn init_target(v: &Values) -> Result<(PathBuf, Option<String>), String> {
    use msg::init as m;
    let parent = expand_home(v.text(0));
    if v.text(0).is_empty() {
        return Err(m::CHOOSE_FOLDER.get().to_string());
    }
    if !parent.is_absolute() {
        return Err(m::NOT_ABSOLUTE.get().to_string());
    }
    let name = v.text(1);
    if name.contains(['/', '\\']) {
        return Err(m::NAME_IS_ONE_FOLDER.get().to_string());
    }
    if name == "." || name == ".." {
        return Err(m::not_a_folder_name(format!("\"{name}\"")));
    }
    if name.ends_with(['.', ' ']) {
        return Err(m::trailing(format!("\"{name}\"")));
    }
    let path = if name.is_empty() {
        parent
    } else {
        parent.join(name)
    };
    if path.is_file() {
        return Err(msg::worktree::is_a_file(path.display()));
    }
    let branch = v.text(2);
    if branch.contains(char::is_whitespace) || branch.starts_with('-') || branch.contains("..") {
        return Err(m::bad_branch(format!("\"{branch}\"")));
    }
    Ok((path, (!branch.is_empty()).then(|| branch.to_string())))
}

impl Shell {
    /// The Clone form.
    pub fn clone_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clone_dialog_with("", window, cx);
    }

    pub fn clone_dialog_with(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.clone_then = None;
        self.clone_form(url, None, window, cx);
    }

    /// The Clone dialog the Radar's Clone opens: on the row's account with its project chosen, the way the
    /// terminal's `open_clone_for_radar` does, with no review to carry on afterwards.
    pub fn clone_dialog_radar(
        &mut self,
        url: &str,
        integration: &str,
        project: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clone_then = None;
        let mut start = crate::clone_view::start_from(url, None, cx);
        start.target = Some((
            integration.to_string(),
            project.to_string(),
            msg::radar::msg_clone_note(project),
        ));
        crate::clone_view::open(cx.weak_entity(), start, window, cx);
    }

    /// The Clone dialog the Radar opens for "Clone and Review": once cloned, the request is reviewed in the
    /// repository's tab.
    pub fn clone_dialog_then(
        &mut self,
        url: &str,
        then: gitpoulpi_link::radar::pending::Pending,
        at: (&str, &str, String),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clone_then = Some(then);
        let mut start = crate::clone_view::start_from(url, None, cx);
        start.target = Some((at.0.to_string(), at.1.to_string(), at.2));
        crate::clone_view::open(cx.weak_entity(), start, window, cx);
    }

    /// The Clone dialog on `url`; `where_to` replaces the configured clone root.
    pub(super) fn clone_form(
        &mut self,
        url: &str,
        where_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = crate::clone_view::start_from(url, where_to, cx);
        crate::clone_view::open(cx.weak_entity(), start, window, cx);
    }

    /// Sends the clone to the daemon and opens the result when it ends.
    pub fn start_clone(
        &mut self,
        url: String,
        dest: PathBuf,
        opts: CloneOptions,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cloning.contains(&dest) {
            return status::set(cx, msg::repo_dialogs::clone_already(dest.display()));
        }
        self.cloning.push(dest.clone());
        if let Some(then) = self.clone_then.take() {
            self.clone_carry.push((dest.clone(), then));
        }
        status::set(cx, msg::repo_dialogs::clone_started(store::name_for(&dest)));
        let fut = self.home_backend.clone_repo(&url, &dest, &opts);
        cx.spawn(async move |this, cx| {
            let result = fut.await;
            let _ = this.update(cx, |this, cx| this.made(dest, result, true, cx));
        })
        .detach();
    }

    /// The Init form. "Initialize in" starts on the last folder used in this session, else the folder
    /// GitPoulpi works in: the repository on screen, else the one it was started in (the terminal UI's
    /// `ManagementEntry::Init`: `last_folder()`, else the working directory).
    pub fn init_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let branch = PrefsStore::get(cx)
            .common()
            .general
            .default_branch_name
            .clone();
        let root = last_folder(cx)
            .or_else(|| crate::app::workspace_of(cx).map(|ws| ws.read(cx).backend().repo_root()))
            .or_else(|| std::env::current_dir().ok())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let spec = FormSpec {
            title: msg::init::TITLE.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::text(
                    msg::init::INITIALIZE_IN.get(),
                    msg::init::PARENT_HINT,
                    &root,
                ),
                Field::text(msg::init::NAME.get(), msg::init::NAME_HINT, ""),
                Field::text(
                    msg::init::INITIAL_BRANCH.get(),
                    msg::init::BRANCH_HINT,
                    &branch,
                ),
            ],
            submit: msg::dialog::CREATE.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let form = form_dialog::open_sized(
            window,
            cx,
            spec,
            form_dialog::WIDE_FORM,
            |v| init_target(v).map(|_| ()),
            |v, window, cx| {
                if let (Ok((path, branch)), Some(shell)) = (init_target(&v), super::shell_of(cx)) {
                    shell.update(cx, |s, cx| s.start_init(path, branch, window, cx));
                }
            },
        );
        form.update(cx, |f, cx| {
            f.add_tool(
                form_dialog::Tool::Browse,
                msg::dialog::BROWSE.get().to_string(),
                |_, window, cx| form_dialog::browse_into(0, true, window, cx),
                cx,
            );
            // Browse... right of the folder, as the terminal UI's.
            f.tool_beside(form_dialog::Tool::Browse, 0, cx);
            // The terminal UI's label column (at least 16) left of each field.
            f.set_beside(16, cx);
            f.set_hints(
                || form_dialog::keys_hint(msg::dialog::HINT_CREATE.get(), true),
                cx,
            );
            f.add_note(2, msg::init::BRANCH_NOTE.get().to_string(), cx);
            f.set_preview(
                std::rc::Rc::new(|v| {
                    Some(match init_target(v) {
                        Ok((path, _)) => (
                            format!("{}{}", msg::init::WILL_CREATE.get(), path.display()),
                            false,
                        ),
                        Err(why) => (why, true),
                    })
                }),
                cx,
            );
        });
        // The caret starts in Name, as the terminal UI's (the folder is already filled in).
        window.defer(cx, move |window, cx| {
            form.update(cx, |f, cx| f.focus_field(1, window, cx))
        });
    }

    pub fn start_init(
        &mut self,
        path: PathBuf,
        branch: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        remember_folder(path.parent().unwrap_or(&path), cx);
        status::set(cx, msg::init::CREATING.get());
        let opts = InitOptions {
            bare: false,
            initial_branch: branch,
        };
        let fut = self.home_backend.init_repo(&path, &opts);
        cx.spawn(async move |this, cx| {
            let result = fut.await;
            let _ = this.update(cx, |this, cx| this.made(path, result, false, cx));
        })
        .detach();
    }

    /// A clone or an init ended: the new repository opens in a tab, or the status line says why not.
    fn made(
        &mut self,
        dest: PathBuf,
        result: Result<RepoRef, String>,
        cloned: bool,
        cx: &mut Context<Self>,
    ) {
        self.cloning.retain(|d| *d != dest);
        let then = self
            .clone_carry
            .iter()
            .position(|(d, _)| *d == dest)
            .map(|i| self.clone_carry.remove(i).1);
        match result {
            Ok(repo) => {
                let text = if cloned {
                    msg::repo_dialogs::cloned_into(dest.display())
                } else {
                    msg::repo_dialogs::created(dest.display())
                };
                status::set(cx, text);
                let (win, me, root) = (self.window, cx.weak_entity(), repo.root);
                cx.defer(move |cx| {
                    let _ = win.update(cx, |_, window, cx| {
                        let _ = me.update(cx, |s, cx| {
                            s.open_path(&root, window, cx);
                            s.carry_to(&root, then, cx);
                        });
                    });
                });
            }
            Err(e) if e.to_lowercase().contains("cancel") => {
                status::set(cx, msg::repo_dialogs::clone_canceled(dest.display()))
            }
            Err(e) if cloned => crate::problem::report(
                cx,
                crate::problem::Source::Clone,
                &msg::repo_dialogs::clone_failed(dest.display(), e),
                Some(&dest),
            ),
            Err(e) => crate::problem::report(
                cx,
                crate::problem::Source::Create,
                &msg::repo_dialogs::create_failed(dest.display(), e),
                Some(&dest),
            ),
        }
    }
}

/// The folder the last Init of this session created its repository in (the terminal UI's `LAST_FOLDER`):
/// kept by the app, so two windows of tests in one process never see each other's.
#[derive(Default)]
struct LastFolder(Option<PathBuf>);
impl gpui_kit::Global for LastFolder {}

fn last_folder(cx: &gpui_kit::App) -> Option<PathBuf> {
    cx.try_global::<LastFolder>().and_then(|f| f.0.clone())
}

/// Remembers `dir` as the folder the next Init starts in.
fn remember_folder(dir: &std::path::Path, cx: &mut gpui_kit::App) {
    cx.set_global(LastFolder(Some(dir.to_path_buf())));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(texts: &[&str]) -> Values {
        Values {
            texts: texts.iter().map(|t| t.to_string()).collect(),
            checks: vec![false],
            ..Values::default()
        }
    }

    #[test]
    fn an_init_folder_name_is_one_folder_and_the_branch_is_checked() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().to_str().unwrap();
        let (path, branch) = init_target(&values(&[root, "new", "main"])).unwrap();
        assert_eq!((path, branch), (d.path().join("new"), Some("main".into())));
        let (path, branch) = init_target(&values(&[root, "", ""])).unwrap();
        assert_eq!((path, branch), (d.path().to_path_buf(), None));
        assert!(init_target(&values(&[root, "a/b", ""])).is_err());
        assert!(init_target(&values(&[root, "..", ""])).is_err());
        assert!(init_target(&values(&[root, "x", "bad name"])).is_err());
        assert!(init_target(&values(&["", "x", ""])).is_err());
        assert!(init_target(&values(&["rel", "x", ""])).is_err());
    }
}
