//! "Open a repository": a typed path with completion, and the operating system's folder chooser behind
//! the Browse button. The completion is the terminal UI's folder picker's (`dir_picker.rs`): a trailing
//! separator means "inside this folder", the last segment is a prefix to match, hidden folders only once a
//! dot is typed, never `.git`. The folders are listed off the UI thread; the newest request wins.
//!
//! Keyboard: Up / Down move the highlight, Tab (or Enter on a highlighted row) takes it into the field,
//! Enter on the field opens the typed folder, Escape and the close control cancel.

use crate::zoom::zpx;
use std::path::{Path, PathBuf};

use gitpoulpi_i18n::msg;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, Focusable, Global, InteractiveElement as _,
    IntoElement, ParentElement as _, PathPromptOptions, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity, Window,
};

use super::store::is_repository;
use crate::theme::Skin;

/// The key context of the dialog, for the keystroke interceptor.
pub const CONTEXT: &str = "GpPath";

/// A folder that continues what was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_repo: bool,
}

/// What a typed path splits into: the folder being listed and the name fragment typed so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub dir: PathBuf,
    pub prefix: String,
}

/// Splits a typed path at its last separator (either one, on every platform); a trailing separator
/// means "inside this folder". Relative paths are taken against `cwd`; `~` is the home folder.
pub fn split_fragment(cwd: &Path, typed: &str) -> Fragment {
    let typed = typed.trim_start();
    let absolutize = |p: &str| {
        let path = crate::daemon::repo_make::expand_home(p);
        if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        }
    };
    match typed.rfind(['/', '\\']) {
        Some(cut) => {
            let (head, tail) = typed.split_at(cut + 1);
            Fragment {
                dir: absolutize(head),
                prefix: tail.to_string(),
            }
        }
        None if typed == "~" => Fragment {
            dir: absolutize("~/"),
            prefix: String::new(),
        },
        None => Fragment {
            dir: cwd.to_path_buf(),
            prefix: typed.to_string(),
        },
    }
}

/// The subfolders of `dir`, sorted by name (case-insensitive), at most `limit`.
pub fn list_dirs(dir: &Path, limit: usize) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = read
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| {
            let path = e.path();
            Entry {
                name: e.file_name().to_string_lossy().into_owned(),
                is_repo: is_repository(&path),
                path,
            }
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out.truncate(limit);
    out
}

/// A prefix match; hidden folders only once a dot is typed; never `.git`.
pub fn filter_entries(entries: Vec<Entry>, prefix: &str) -> Vec<Entry> {
    let wanted = prefix.to_lowercase();
    let show_hidden = prefix.starts_with('.');
    entries
        .into_iter()
        .filter(|e| {
            e.name.to_lowercase().starts_with(&wanted)
                && (show_hidden || !e.name.starts_with('.'))
                && e.name != ".git"
        })
        .collect()
}

/// The longest prefix every name shares (case-sensitive: it is typed back as is).
pub fn common_prefix(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let mut end = first.len();
    for n in &names[1..] {
        end = end.min(
            first
                .char_indices()
                .zip(n.chars())
                .take_while(|((_, a), b)| a == b)
                .last()
                .map_or(0, |((i, c), _)| i + c.len_utf8()),
        );
    }
    first[..end].to_string()
}

/// The text a completed entry becomes: its path and a separator, so the next level lists at once.
pub fn completed(entry: &Entry) -> String {
    format!("{}{}", entry.path.display(), std::path::MAIN_SEPARATOR)
}

/// Why `text` cannot be opened, or the repository it names (the enclosing one when it is inside).
pub fn resolve(text: &str, cwd: &Path) -> Result<PathBuf, String> {
    let typed = text.trim();
    if typed.is_empty() {
        return Err(msg::folder_picker::TYPE_PATH.get().to_string());
    }
    let path = {
        let p = crate::daemon::repo_make::expand_home(typed);
        if p.is_absolute() {
            p
        } else {
            cwd.join(p)
        }
    };
    if !path.exists() {
        return Err(msg::folder_picker::NO_SUCH_FOLDER.get().to_string());
    }
    match crate::daemon::find_root(&path) {
        Some(root) => Ok(root),
        None => Err(msg::repo_dialogs::not_a_repo(path.display())),
    }
}

struct Active(WeakEntity<PathView>);
impl Global for Active {}

/// Moves the highlight (Up / Down) or takes the highlighted row (Tab) for a key typed while the dialog is
/// open. `true` when the key was taken.
pub fn navigate(key: &str, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = cx.try_global::<Active>().and_then(|a| a.0.upgrade()) else {
        return false;
    };
    match key {
        "up" | "down" | "tab" => {
            let delta = if key == "up" { -1 } else { 1 };
            view.update(cx, |v, cx| {
                if key == "tab" {
                    v.complete(window, cx)
                } else {
                    v.step(delta, window, cx)
                }
            });
            true
        }
        _ => false,
    }
}

type Opened = Box<dyn FnOnce(PathBuf, &mut Window, &mut App)>;

pub struct PathView {
    input: Entity<InputState>,
    cwd: PathBuf,
    items: Vec<Entry>,
    selected: Option<usize>,
    error: Option<String>,
    on_open: Option<Opened>,
    generation: u64,
    _listing: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl PathView {
    fn new(
        cwd: PathBuf,
        start: &str,
        on_open: Opened,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = msg::folder_picker::PATH_HINT.get();
        let start = start.to_string();
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(hint);
            s.set_value(start, window, cx);
            s
        });
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut PathView, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => this.typed(cx),
                InputEvent::PressEnter { .. } => this.enter(window, cx),
                _ => {}
            },
        )];
        let mut this = Self {
            input,
            cwd,
            items: Vec::new(),
            selected: None,
            error: None,
            on_open: Some(on_open),
            generation: 0,
            _listing: None,
            _subs: subs,
        };
        this.typed(cx);
        this
    }

    pub fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// The completions shown now.
    pub fn completions(&self) -> &[Entry] {
        &self.items
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
    }

    /// The field changed: list the folder it points into, off the UI thread.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.selected = None;
        self.generation += 1;
        let generation = self.generation;
        let fragment = split_fragment(&self.cwd, &self.text(cx));
        self._listing = Some(cx.spawn(async move |this, cx| {
            let dir = fragment.dir.clone();
            let listed = cx
                .background_executor()
                .spawn(async move { list_dirs(&dir, 400) })
                .await;
            let items = filter_entries(listed, &fragment.prefix);
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.items = items;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub fn step(&mut self, delta: isize, _window: &mut Window, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let n = self.items.len() as isize;
        let next = match self.selected {
            None if delta > 0 => 0,
            None => n - 1,
            Some(i) => (i as isize + delta).rem_euclid(n),
        };
        self.selected = Some(next as usize);
        cx.notify();
    }

    /// Tab: the highlighted row, else the part every candidate shares, else the only candidate.
    pub fn complete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match self.selected.and_then(|i| self.items.get(i)) {
            Some(entry) => completed(entry),
            None => match self.items.as_slice() {
                [] => return,
                [only] => completed(only),
                many => {
                    let names: Vec<&str> = many.iter().map(|e| e.name.as_str()).collect();
                    let common = common_prefix(&names);
                    let fragment = split_fragment(&self.cwd, &self.text(cx));
                    if common.len() <= fragment.prefix.len() {
                        return;
                    }
                    format!(
                        "{}{}{}",
                        fragment.dir.display(),
                        if fragment.dir.to_string_lossy().ends_with(['/', '\\']) {
                            ""
                        } else {
                            "/"
                        },
                        common
                    )
                }
            },
        };
        self.set_text(&text, window, cx);
    }

    fn pick(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.items.get(ix).cloned() {
            self.set_text(&completed(&entry), window, cx);
        }
    }

    /// Enter: take a highlighted row into the field, else open what is typed.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.selected.and_then(|i| self.items.get(i)).cloned() {
            self.selected = None;
            return self.set_text(&completed(&entry), window, cx);
        }
        self.submit(window, cx);
    }

    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match resolve(&self.text(cx), &self.cwd) {
            Err(why) => {
                self.error = Some(why);
                cx.notify();
            }
            Ok(root) => {
                let Some(done) = self.on_open.take() else {
                    return;
                };
                window.close_dialog(cx);
                window.defer(cx, move |window, cx| done(root, window, cx));
            }
        }
    }

    /// The operating system's folder chooser; the chosen folder goes into the field.
    fn browse(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let text = path.to_string_lossy().into_owned();
                    cx.update(|cx| {
                        if let Some(window) = cx.windows().first().copied() {
                            let _ = window.update(cx, |_, window, cx| {
                                let _ = this.update(cx, |this, cx| {
                                    this.set_text(&text, window, cx);
                                    this.submit(window, cx);
                                });
                            });
                        }
                    });
                }
            }
        })
        .detach();
    }
}

impl Focusable for PathView {
    fn focus_handle(&self, cx: &App) -> gpui_kit::FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for PathView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let rows = self.items.iter().take(8).enumerate().map(|(ix, e)| {
            let me = me.clone();
            let (sel, hover, muted, accent) = (skin.selection, skin.hover, skin.muted, skin.accent);
            h_flex()
                .id(("path-row", ix))
                .h(zpx(24.0))
                .px_2()
                .gap_2()
                .items_center()
                .text_sm()
                .cursor_pointer()
                .when(self.selected == Some(ix), |d| d.bg(sel))
                .hover(move |d| d.bg(hover))
                .child(div().flex_1().truncate().child(e.name.clone()))
                .when(e.is_repo, |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(accent)
                            .child(msg::folder_picker::REPO_TAG.get()),
                    )
                })
                .when(!e.is_repo, |d| {
                    d.child(div().text_xs().text_color(muted).child(""))
                })
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.pick(ix, window, cx));
                })
        });
        let button = |id: &'static str, label: String, primary: bool| {
            div()
                .id(id)
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if primary { skin.accent } else { skin.border })
                .text_sm()
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(label)
        };
        let (me_browse, me_open) = (me.clone(), me.clone());
        v_flex()
            .key_context(CONTEXT)
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(msg::folder_picker::TITLE_OPEN.get()),
            )
            .child(Input::new(&self.input).cleanable(true))
            .child(
                v_flex()
                    .id("path-completions")
                    .max_h(zpx(200.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .when_some(self.error.clone(), |d, why| {
                d.child(
                    div()
                        .id("path-error")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(SharedString::from(why)),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        button("path-browse", msg::dialog::BROWSE.get().to_string(), false)
                            .on_click(move |_, _, cx| {
                                let _ = me_browse.update(cx, |this, cx| this.browse(cx));
                            }),
                    )
                    .child(
                        button(
                            "path-open",
                            msg::folder_picker::CONFIRM_OPEN.get().to_string(),
                            true,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = me_open.update(cx, |this, cx| this.submit(window, cx));
                        }),
                    ),
            )
    }
}

/// Opens the dialog. `start` fills the field; `on_open` runs with the repository root once the dialog
/// is gone.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    start: &str,
    on_open: impl FnOnce(PathBuf, &mut Window, &mut App) + 'static,
) -> Entity<PathView> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let start = start.to_string();
    let view = cx.new(|cx| PathView::new(cwd, &start, Box::new(on_open), window, cx));
    cx.set_global(Active(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(520.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// The open dialog, if any.
pub fn current(cx: &App) -> Option<Entity<PathView>> {
    cx.try_global::<Active>().and_then(|a| a.0.upgrade())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(names: &[(&str, bool)]) -> Vec<Entry> {
        names
            .iter()
            .map(|(n, r)| Entry {
                name: n.to_string(),
                path: PathBuf::from("/work").join(n),
                is_repo: *r,
            })
            .collect()
    }

    #[test]
    fn a_trailing_separator_lists_inside_and_a_name_matches_in_the_parent() {
        let cwd = Path::new("/home/x");
        let f = split_fragment(cwd, "/work/");
        assert_eq!((f.dir, f.prefix.as_str()), (PathBuf::from("/work/"), ""));
        let f = split_fragment(cwd, "/work/al");
        assert_eq!((f.dir, f.prefix.as_str()), (PathBuf::from("/work/"), "al"));
        let f = split_fragment(cwd, "al");
        assert_eq!((f.dir, f.prefix.as_str()), (PathBuf::from("/home/x"), "al"));
        let f = split_fragment(cwd, "/work/.");
        assert_eq!(f.prefix, ".");
        let f = split_fragment(cwd, "C:\\work\\be");
        assert_eq!(f.prefix, "be");
    }

    #[test]
    fn the_filter_matches_prefixes_and_hides_dot_folders_until_a_dot_is_typed() {
        let all = entries(&[
            ("alpha", true),
            ("Albatross", false),
            ("beta", true),
            (".hidden", false),
            (".git", false),
        ]);
        let names = |v: Vec<Entry>| v.into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(
            names(filter_entries(all.clone(), "al")),
            ["alpha", "Albatross"]
        );
        assert_eq!(
            names(filter_entries(all.clone(), "")),
            ["alpha", "Albatross", "beta"]
        );
        assert_eq!(names(filter_entries(all, ".")), [".hidden"]);
    }

    #[test]
    fn tab_completes_to_what_the_candidates_share() {
        assert_eq!(common_prefix(&["alpha", "alphabet", "alpine"]), "alp");
        assert_eq!(common_prefix(&["one"]), "one");
        assert_eq!(common_prefix(&["a", "b"]), "");
        assert_eq!(common_prefix(&[]), "");
        assert_eq!(common_prefix(&["\u{e9}a", "\u{e9}b"]), "\u{e9}");
    }

    #[test]
    fn the_listing_has_folders_only_and_marks_repositories() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("repo/.git")).unwrap();
        std::fs::create_dir_all(d.path().join("plain")).unwrap();
        std::fs::write(d.path().join("file.txt"), "x").unwrap();
        let listed = list_dirs(d.path(), 10);
        assert_eq!(
            listed
                .iter()
                .map(|e| (e.name.as_str(), e.is_repo))
                .collect::<Vec<_>>(),
            [("plain", false), ("repo", true)]
        );
    }

    #[test]
    fn a_typed_path_resolves_to_its_repository_or_says_why_not() {
        let d = tempfile::tempdir().unwrap();
        let repo = d.path().join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        std::fs::create_dir_all(d.path().join("plain")).unwrap();
        let cwd = Path::new("/");
        assert_eq!(resolve(repo.to_str().unwrap(), cwd).unwrap(), repo);
        assert_eq!(
            resolve(repo.join("sub").to_str().unwrap(), cwd).unwrap(),
            repo
        );
        assert!(resolve("", cwd).is_err());
        assert!(resolve(d.path().join("missing").to_str().unwrap(), cwd).is_err());
        // A folder outside any repository (the temp dir itself is not inside one).
        let plain = resolve(d.path().join("plain").to_str().unwrap(), cwd);
        if crate::daemon::find_root(d.path()).is_none() {
            assert!(plain.is_err());
        }
    }
}
