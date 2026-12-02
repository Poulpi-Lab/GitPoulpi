//! "Edit in" for the image view: the default program, and the list of image editors (`ui.image_editors`,
//! else the ones found on this machine). The working-changes copy is edited in place; any other version
//! (a commit's, the index, a deleted file) goes to a read-only temporary copy, so an editor cannot change
//! the repository. The list, the expansion and the presets are `gitpoulpi_config::image_editors`.

use gitpoulpi_i18n::msg;
use std::path::{Path, PathBuf};

use gitpoulpi_config::image_editors::{self, ImageVars};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_config::OpenInEntry;
use gitpoulpi_core::domain::short;
use gitpoulpi_i18n::msg::image_edit_in as ie;
use gpui_kit::{Context, Window};

use super::image::ImagePanel;
use super::ViewEvent;
use crate::commands::file_ops;
use crate::dialogs::{self, Choice, Spec};

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let f = dir.join(program);
            f.is_file() || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
        })
    })
}

/// The editors the list offers: the configured list, else the detected ones (the OS default app last).
pub fn editors(configured: Option<Vec<OpenInEntry>>) -> Vec<OpenInEntry> {
    configured.unwrap_or_else(|| {
        let os = Os::current();
        let detected = image_editors::detect(&|k| std::env::var(k).ok(), os, &on_path, &|p| {
            Path::new(p).exists()
        });
        image_editors::effective_list(&detected, os)
    })
}

/// [`editors`] for the file called `name`: the applications the OS registers for its type follow the
/// configured or detected ones when they are not in the list already (the terminal UI's
/// `current_entries_for`; the lookup runs in the background, none are added until it is done).
pub fn editors_for(configured: Option<Vec<OpenInEntry>>, name: &str) -> Vec<OpenInEntry> {
    let own = editors(configured);
    if name.is_empty() {
        return own;
    }
    let apps = crate::open_with::lookup(name)
        .map(|f| f.apps.clone())
        .unwrap_or_default();
    gitpoulpi_config::os_apps::merge_after(&own, &apps)
}

/// The rows of the Edit in list (the terminal UI's popup, `image_view::edit_in::options`): every editor with
/// the default marked `\u{2022}`, then `Configure...`, which opens Settings, Images.
pub fn edit_in_labels(entries: &[OpenInEntry], default_label: &str) -> Vec<String> {
    let default = image_editors::default_index(entries, default_label);
    let mut rows: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mark = if i == default { "\u{2022} " } else { "  " };
            format!("{mark}{}", e.label)
        })
        .collect();
    rows.push(format!("  {}", ie::CONFIGURE.get()));
    rows
}

/// Opens Settings on its Images page (the `Configure...` row).
fn configure(cx: &mut gpui_kit::App) {
    let Some(win) = cx.windows().first().copied() else {
        return;
    };
    cx.defer(move |cx| {
        let _ = win.update(cx, |_, window, cx| {
            let _ = crate::settings::open(Some(gitpoulpi_app::settings::Page::Images), window, cx);
        });
    });
}

/// Writes `bytes` to a read-only copy in the temporary folder: `.../gitpoulpi-image-<pid>/<rev>/<name>`.
pub fn materialise(bytes: &[u8], rev: &str, name: &str) -> std::io::Result<PathBuf> {
    let part = |t: &str, fallback: &str| {
        let clean: String = t
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || "._-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if clean.is_empty() || clean.chars().all(|c| c == '.') {
            fallback.to_string()
        } else {
            clean
        }
    };
    let base = Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = std::env::temp_dir()
        .join(format!("gitpoulpi-image-{}", std::process::id()))
        .join(part(rev, "rev"));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(part(&base, "image"));
    if path.exists() {
        let mut perms = std::fs::metadata(&path)?.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&path, perms);
        std::fs::remove_file(&path)?;
    }
    std::fs::write(&path, bytes)?;
    let mut perms = std::fs::metadata(&path)?.permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms)?;
    Ok(path)
}

impl ImagePanel {
    /// The file the editor opens, and the line to say: the working copy itself, or a temporary copy.
    fn editable_file(&self) -> Result<(PathBuf, Option<String>), String> {
        let side = self.primary_side();
        let spec = self.spec();
        let sides = [spec.before, spec.after];
        let Some(which) = sides[side] else {
            return Err(ie::NO_IMAGE.get().to_string());
        };
        let root = self.root();
        if spec.on_disk && which == gitpoulpi_link::DiffContentSide::WorkingTree {
            let file = file_ops::absolute(&root, &spec.path.to_string_lossy());
            if file.exists() {
                return Ok((file, None));
            }
        }
        let Some(pic) = self.pic(side) else {
            return Err(ie::NOT_LOADED.get().to_string());
        };
        let rev = match which {
            gitpoulpi_link::DiffContentSide::Index | gitpoulpi_link::DiffContentSide::Stage(_) => {
                "index".to_string()
            }
            gitpoulpi_link::DiffContentSide::Head => "HEAD".to_string(),
            gitpoulpi_link::DiffContentSide::WorkingTree => "working-tree".to_string(),
            gitpoulpi_link::DiffContentSide::CommitAt(c)
            | gitpoulpi_link::DiffContentSide::ParentOf(c) => short(c),
            _ => short(spec.at),
        };
        let name = spec.path.to_string_lossy().into_owned();
        match materialise(&pic.raw, &rev, &name) {
            Ok(path) => Ok((path, Some(msg::image_edit_in::copy_notice(&name, &rev)))),
            Err(e) => Err(ie::copy_failed(e)),
        }
    }

    /// `o`: opens the picture in the system's default program.
    pub fn edit_default(&mut self, cx: &mut Context<Self>) {
        match self.editable_file() {
            Ok((file, note)) => {
                let said = match file_ops::open_in_default(&file) {
                    Ok(what) => note.unwrap_or_else(|| msg::desktop::launched(&what)),
                    Err(why) => msg::menu_repo::start_failed(file.to_string_lossy(), &why),
                };
                cx.emit(ViewEvent::Say(said));
            }
            Err(why) => cx.emit(ViewEvent::Say(why)),
        }
    }

    /// `Shift+O`: the list of image editors; the answer runs one on the picture.
    pub fn edit_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (file, note) = match self.editable_file() {
            Ok(found) => found,
            Err(why) => return cx.emit(ViewEvent::Say(why)),
        };
        let common = crate::prefs::PrefsStore::get(cx).common();
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let entries = editors_for(common.ui.image_editors.clone(), &name);
        if entries.is_empty() {
            return cx.emit(ViewEvent::Say(ie::NO_ENTRIES.get().to_string()));
        }
        let labels = edit_in_labels(&entries, &common.ui.image_editor_default);
        let default = image_editors::default_index(&entries, &common.ui.image_editor_default);
        let spec = Spec {
            title: ie::BUTTON.get().to_string(),
            lines: vec![file.to_string_lossy().into_owned()],
            choices: labels.into_iter().map(Choice::new).collect(),
            hint: String::new(),
            highlight_first: false,
            yes_no_keys: false,
        };
        let me = cx.weak_entity();
        let root = self.root();
        dialogs::open_list(
            window,
            cx,
            spec,
            default,
            move |ix, cx| {
                if ix == entries.len() {
                    return configure(cx);
                }
                let said = match run(&entries, ix, &file, &root) {
                    Ok(label) => {
                        note.unwrap_or_else(|| gitpoulpi_i18n::msg::open_in_run::opening(&label))
                    }
                    Err(why) => why,
                };
                let _ = me.update(cx, |_, cx| cx.emit(ViewEvent::Say(said)));
            },
            || {},
        );
    }
}

/// The list of programs for `file` (`labels` are its rows, `entries` what runs); the pick runs on it and
/// `say` is told how it went (`note` replaces the plain "opening ..." line, e.g. for a read-only copy).
#[allow(clippy::too_many_arguments)]
pub fn choose_and_run(
    window: &mut Window,
    cx: &mut gpui_kit::App,
    title: String,
    file: PathBuf,
    labels: Vec<String>,
    entries: Vec<OpenInEntry>,
    root: PathBuf,
    note: Option<String>,
    default: usize,
    say: impl Fn(&mut gpui_kit::App, String) + 'static,
) {
    // The Edit in list ends with a `Configure...` row (one row more than the editors).
    let configurable = labels.len() > entries.len();
    let spec = Spec {
        title,
        lines: vec![file.to_string_lossy().into_owned()],
        choices: labels.into_iter().map(Choice::new).collect(),
        hint: String::new(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open_list(
        window,
        cx,
        spec,
        default,
        move |ix, cx| {
            if configurable && ix == entries.len() {
                return configure(cx);
            }
            let said = match run(&entries, ix, &file, &root) {
                Ok(label) => {
                    note.unwrap_or_else(|| gitpoulpi_i18n::msg::open_in_run::opening(&label))
                }
                Err(why) => why,
            };
            say(cx, said);
        },
        || {},
    );
}

/// Runs entry `ix` on `file`: the label on success.
fn run(entries: &[OpenInEntry], ix: usize, file: &Path, root: &Path) -> Result<String, String> {
    let entry = entries
        .get(ix)
        .ok_or_else(|| gitpoulpi_i18n::msg::open_in_run::no_entry(ix + 1))?;
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let (file_text, dir_text, repo_text) = (
        file.to_string_lossy().into_owned(),
        dir.to_string_lossy().into_owned(),
        if file.starts_with(root) {
            root.to_string_lossy().into_owned()
        } else {
            String::new()
        },
    );
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let argv = image_editors::expand(
        &entry.command,
        &ImageVars {
            file: &file_text,
            dir: &dir_text,
            name: &name,
            repo: &repo_text,
        },
        &|k| std::env::var(k).ok(),
    )
    .map_err(|e| gitpoulpi_i18n::msg::open_in_run::bad_command(&entry.label, e))?;
    file_ops::spawn(&argv, Some(&dir))?;
    Ok(entry.label.clone())
}
