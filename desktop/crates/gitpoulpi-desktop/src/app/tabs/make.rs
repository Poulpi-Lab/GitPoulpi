//! Making a repository from the Home tab: the Clone form (URL, destination folder, folder name, shallow)
//! and the Init form (folder, name, initial branch). Both send the daemon requests the terminal UI sends,
//! on the Home tab's link (`daemon::repo_make`), so a clone is a daemon job: the status line's jobs
//! indicator shows it, its cross cancels it. The new repository opens in its own tab when the work ends.

use std::path::PathBuf;

use gitpoulpi_core::domain::{CloneOptions, InitOptions, RepoRef};
use gitpoulpi_i18n::msg;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};

use super::{store, Shell};
use crate::commands::status;
use crate::daemon::repo_make::{clone_dest, expand_home, inspect_dest, repo_name_from_url, Dest};
use crate::form_dialog::{self, Field, FormSpec, Values};
use crate::prefs::PrefsStore;

/// The destination a clone form's values name, or why they cannot be used.
pub fn clone_target(v: &Values) -> Result<(String, PathBuf), String> {
    let url = v.text(0);
    if url.is_empty() {
        return Err(msg::clone::ENTER_URL.get().to_string());
    }
    if url.contains(char::is_whitespace) {
        return Err(msg::clone::URL_NO_SPACES.get().to_string());
    }
    let name = match v.text(2) {
        "" => repo_name_from_url(url),
        n => n.to_string(),
    };
    let dest = clone_dest(v.text(1), &name)?;
    if inspect_dest(&dest) == Dest::NotEmpty {
        return Err(msg::clone::CONFIRM_NOT_EMPTY.get().to_string());
    }
    Ok((url.to_string(), dest))
}

/// What the Clone form sends: the destination and URL of [`clone_target`], and the options (shallow, the
/// sparse directories) by the shared rules of the terminal UI's dialog (`gitpoulpi_app::clone_form`).
pub fn clone_plan(v: &Values) -> Result<(String, PathBuf, CloneOptions), String> {
    let (url, dest) = clone_target(v)?;
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let where_to = dest
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let sparse = v.check(4).then(|| v.text(5));
    let (_, dest, opts) = gitpoulpi_app::clone_form::plan(&gitpoulpi_app::clone_form::CloneForm {
        url: &url,
        hosted_mode: false,
        where_to: &where_to,
        name: &name,
        shallow: v.check(3),
        sparse_dirs: sparse,
    })?;
    Ok((url, dest, opts))
}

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

    /// The Clone dialog the Radar opens for "Clone and Review": once cloned, the request is reviewed in the
    /// repository's tab.
    pub fn clone_dialog_then(
        &mut self,
        url: &str,
        then: gitpoulpi_link::radar::pending::Pending,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clone_then = Some(then);
        self.clone_form(url, None, window, cx);
    }

    /// The Clone form on `url`; `where_to` replaces the configured clone root (a form reopened by the
    /// sources picker keeps what was typed).
    pub(super) fn clone_form(
        &mut self,
        url: &str,
        where_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = where_to.unwrap_or_else(|| {
            PrefsStore::get(cx)
                .common()
                .repos
                .clone_root_or_default()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let spec = FormSpec {
            title: msg::clone::TITLE.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::text(msg::clone::URL.get(), msg::clone::URL_HINT.get(), url),
                Field::text(
                    msg::clone::WHERE_TO.get(),
                    msg::clone::WHERE_HINT.get(),
                    &root,
                ),
                Field::text(
                    msg::clone::FOLDER_NAME.get(),
                    msg::clone::FOLDER_NAME_HINT.get(),
                    "",
                ),
                Field::check(msg::clone::SHALLOW.get(), false),
                Field::check(msg::sparse::CLONE_CHECK.get(), false),
                Field::text(
                    msg::sparse::CLONE_HINT.get(),
                    msg::settings_repo::SPARSE_PLACEHOLDER.get(),
                    "",
                ),
            ],
            submit: msg::clone::GO.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |v| clone_plan(v).map(|_| ()),
            |v, window, cx| {
                if let (Ok((url, dest, opts)), Some(shell)) = (clone_plan(&v), super::shell_of(cx))
                {
                    shell.update(cx, |s, cx| s.start_clone(url, dest, opts, window, cx));
                }
            },
        );
        form.update(cx, |f, cx| {
            f.add_tool(
                form_dialog::Tool::Browse,
                msg::dialog::BROWSE.get().to_string(),
                |_, window, cx| form_dialog::browse_into(1, true, window, cx),
                cx,
            );
            f.add_tool(
                form_dialog::Tool::Sources,
                msg::clone::CLONE_FROM.get().to_string(),
                |values, window, cx| {
                    let (url, where_to) = (values.text(0).to_string(), values.text(1).to_string());
                    window.close_dialog(cx);
                    if let Some(shell) = super::shell_of(cx) {
                        shell.update(cx, |s, cx| s.clone_sources(url, where_to, window, cx));
                    }
                },
                cx,
            );
        });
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

    /// The Init form.
    pub fn init_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (root, branch) = {
            let prefs = PrefsStore::get(cx);
            let common = prefs.common();
            (
                common
                    .repos
                    .clone_root_or_default()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                common.general.default_branch_name.clone(),
            )
        };
        let spec = FormSpec {
            title: msg::init::TITLE.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::text(
                    msg::init::INITIALIZE_IN.get(),
                    msg::init::PARENT_HINT.get(),
                    &root,
                ),
                Field::text(msg::init::NAME.get(), msg::init::NAME_HINT.get(), ""),
                Field::text(
                    msg::init::INITIAL_BRANCH.get(),
                    msg::init::BRANCH_HINT.get(),
                    &branch,
                ),
            ],
            submit: msg::dialog::CREATE.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let form = form_dialog::open(
            window,
            cx,
            spec,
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
        });
    }

    pub fn start_init(
        &mut self,
        path: PathBuf,
        branch: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            Err(e) if cloned => {
                status::set_error(cx, msg::repo_dialogs::clone_failed(dest.display(), e))
            }
            Err(e) => status::set_error(cx, msg::repo_dialogs::create_failed(dest.display(), e)),
        }
    }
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
    fn a_clone_needs_a_url_a_full_folder_and_a_free_destination() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().to_str().unwrap();
        assert!(clone_target(&values(&["", root, ""])).is_err());
        assert!(clone_target(&values(&["a b", root, ""])).is_err());
        assert!(clone_target(&values(&["https://h/o/tools.git", "rel", ""])).is_err());
        let (url, dest) = clone_target(&values(&["https://h/o/tools.git", root, ""])).unwrap();
        assert_eq!(url, "https://h/o/tools.git");
        assert_eq!(dest, d.path().join("tools"));
        let (_, dest) = clone_target(&values(&["https://h/o/tools.git", root, "mine"])).unwrap();
        assert_eq!(dest, d.path().join("mine"));
        std::fs::create_dir_all(d.path().join("tools")).unwrap();
        std::fs::write(d.path().join("tools/f"), "x").unwrap();
        assert!(clone_target(&values(&["https://h/o/tools.git", root, ""])).is_err());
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
