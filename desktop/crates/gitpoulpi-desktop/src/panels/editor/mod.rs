//! The built-in text editor: a working-tree file in the centre of the window, on the shared document
//! model (`gitpoulpi_app::text::doc::Doc`) and the shared text surface (`surface.rs`).
//!
//! Opened from the file menu's "Open in editor" (when no external editor is configured), "Edit file", the
//! diff's `e` and the palette. Saving writes a temp file beside the target and renames it over it; when
//! the file changed on disk since it was opened a question asks before overwriting. Closing with unsaved
//! changes asks Save / Discard / Cancel. The window then refreshes (the daemon notices the file).
//!
//! | File        | Role |
//! |-------------|------|
//! | `surface.rs`| the text surface (painting), shared with the merge view; `input.rs` its keys and mouse, `ime.rs` the platform's text input protocol |
//! | `view.rs`   | the bar, the find and go-to-line fields and the status bar |
//! | `status.rs` | the status bar's menus (encoding, line breaks, indentation) |

mod find;
pub mod ime;
pub mod input;
mod minimap;
pub mod status;
pub mod surface;
pub(crate) mod view;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gitpoulpi_app::highlight::{Highlight, Run};
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_app::text::doc::{Doc, MAX_EDIT_BYTES};
use gitpoulpi_i18n::msg::editor as msg;
use gpui_kit::component::input::InputState;
use gpui_kit::{Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};

use crate::dialogs::{self, Choice, Spec};
use surface::{Surface, TextHost};

/// How long one frame may spend highlighting before the rest is drawn plain.
const HIGHLIGHT_BUDGET: Duration = Duration::from_millis(8);

/// What the panel tells the window.
pub enum EditorEvent {
    /// Leave the editor (nothing unsaved, or the work was discarded).
    Close,
    /// The file was written: refresh the working tree.
    Saved,
    /// A line for the status line.
    Say(String),
}

/// Modification time and size: how the editor notices the file changing on disk under it.
type Stamp = (Option<SystemTime>, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok(), meta.len()))
}

/// The search bar.
struct FindBar {
    input: Entity<InputState>,
    query: String,
    matches: Vec<Range<usize>>,
    current: Option<usize>,
    /// The document version the matches were computed for.
    version: u64,
}

pub struct EditorPanel {
    /// Repository-relative.
    pub path: PathBuf,
    abs: PathBuf,
    doc: Doc,
    hl: Option<Highlight>,
    hl_pending: bool,
    /// The bar's width and the width its left part (buttons or field) took, as last drawn: what the
    /// status on its right has room for (`view.rs`, the terminal UI's drop order).
    bar_fit: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    surface: Surface,
    stamp: Option<Stamp>,
    find: Option<FindBar>,
    goto: Option<Entity<InputState>>,
    line_numbers: bool,
    /// The WS button: spaces, tabs and line ends drawn visible (off when the editor opens).
    show_ws: bool,
    /// Where the status chips (encoding, line breaks, indentation) were painted this frame: their lists hang
    /// from them (`status.rs`); a chip the bar dropped for room is zero, and its list opens as the dialog.
    chip_at: [std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>; 3],
    /// The open status list.
    status_list: Option<crate::combo_popup::Open<StatusMenu>>,
    /// Where the minimap was painted, and whether the button is down on it (`minimap.rs`).
    minimap_at: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    minimap_drag: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<EditorEvent> for EditorPanel {}

/// Reads `rel` under the working tree `root` into a document, or says why not.
pub fn load(root: &Path, rel: &Path) -> Result<(PathBuf, Doc), String> {
    let shown = rel.display().to_string();
    let abs = root.join(rel);
    let meta = std::fs::metadata(&abs).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => msg::not_in_tree(&shown),
        _ => msg::cannot_open(&shown, e),
    })?;
    if meta.is_dir() {
        return Err(msg::is_folder(&shown));
    }
    if meta.len() > MAX_EDIT_BYTES {
        return Err(gitpoulpi_app::text::doc::LoadRefusal::TooLarge(meta.len()).message(&shown));
    }
    let bytes = std::fs::read(&abs).map_err(|e| msg::cannot_read(&shown, e))?;
    let doc = Doc::decode(&bytes).map_err(|why| why.message(&shown))?;
    Ok((abs, doc))
}

impl EditorPanel {
    /// Opens `rel` (under `root`) in a new panel.
    pub fn open(root: &Path, rel: &Path, cx: &mut Context<Self>) -> Result<Self, String> {
        let (abs, doc) = load(root, rel)?;
        Ok(Self::from_loaded(rel.to_path_buf(), abs, doc, cx))
    }

    /// A panel over a document [`load`] read.
    pub fn from_loaded(rel: PathBuf, abs: PathBuf, doc: Doc, cx: &mut Context<Self>) -> Self {
        let ed = crate::prefs::PrefsStore::get(cx).common().editor.clone();
        gitpoulpi_app::editor_prefs::install(&ed);
        let hl = ed
            .syntax_highlighting
            .then(|| Highlight::for_file(&rel, doc.line(0), crate::theme::syntax::theme_source));
        Self {
            path: rel,
            stamp: stamp(&abs),
            abs,
            doc,
            hl,
            hl_pending: false,
            bar_fit: Default::default(),
            surface: Surface::new(cx.focus_handle()),
            find: None,
            goto: None,
            line_numbers: ed.line_numbers,
            show_ws: false,
            chip_at: Default::default(),
            status_list: None,
            minimap_at: Default::default(),
            minimap_drag: false,
            _subs: Vec::new(),
        }
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    pub fn is_dirty(&self) -> bool {
        self.doc.is_dirty()
    }

    /// The text of the document (for tests and the status line).
    pub fn text(&self) -> &str {
        self.doc.text()
    }

    pub fn focus_text(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        self.surface.focus.focus(window, cx);
    }

    /// Puts the caret at the end of the text.
    pub fn set_cursor_end(&mut self) {
        let end = self.doc.text().len();
        self.doc.set_cursor(end, false);
    }

    fn shown(&self) -> String {
        self.path.display().to_string()
    }

    fn say(&self, text: String, cx: &mut Context<Self>) {
        cx.emit(EditorEvent::Say(text));
    }

    // -- saving ------------------------------------------------------------------------------------

    /// Ctrl+S: writes the file (asking first when it changed on disk since it was opened).
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_with(false, window, cx);
    }

    fn save_with(&mut self, overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.shown();
        if !self.doc.is_dirty() && !overwrite {
            return self.say(msg::no_changes(&shown), cx);
        }
        if !overwrite && self.stamp.is_some() && stamp(&self.abs) != self.stamp {
            return self.ask_overwrite(window, cx);
        }
        let bytes = match self.doc.try_encode() {
            Ok(bytes) => bytes,
            Err(why) => {
                return self.say(
                    msg::save_unencodable(
                        self.doc.charset().name(),
                        why.count,
                        format!("{:?}", why.ch),
                        why.line,
                    ),
                    cx,
                )
            }
        };
        match write_atomic(&self.abs, &bytes) {
            Ok(()) => {
                self.doc.mark_saved();
                self.stamp = stamp(&self.abs);
                self.say(msg::saved(&shown), cx);
                cx.emit(EditorEvent::Saved);
                cx.notify();
            }
            Err(e) => self.say(msg::save_failed(&shown, e), cx),
        }
    }

    /// The file changed on disk since it was opened: overwrite it, or keep editing.
    fn ask_overwrite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::changed_on_disk(self.shown()),
                lines: Vec::new(),
                choices: vec![
                    Choice::destructive(gitpoulpi_i18n::msg::desktop::OVERWRITE.get()),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| this.overwrite_now(cx));
                }
            },
            || {},
        );
    }

    fn overwrite_now(&mut self, cx: &mut Context<Self>) {
        // Not through `save_with`: that needs a window for the question, and the answer is given.
        let shown = self.shown();
        let Ok(bytes) = self.doc.try_encode() else {
            return self.say(msg::save_failed(&shown, "encoding"), cx);
        };
        match write_atomic(&self.abs, &bytes) {
            Ok(()) => {
                self.doc.mark_saved();
                self.stamp = stamp(&self.abs);
                self.say(msg::saved(&shown), cx);
                cx.emit(EditorEvent::Saved);
                cx.notify();
            }
            Err(e) => self.say(msg::save_failed(&shown, e), cx),
        }
    }

    // -- closing -----------------------------------------------------------------------------------

    /// Esc / the close control: leaves, or asks Save / Discard / Cancel first.
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.doc.is_dirty() {
            cx.emit(EditorEvent::Close);
            return;
        }
        let me = cx.weak_entity();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::PROMPT_TITLE.get().to_string(),
                lines: vec![msg::prompt_question(self.shown())],
                choices: vec![
                    Choice::new(msg::SAVE.get()).key('s'),
                    Choice::destructive(msg::DISCARD.get()).key('d'),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()).key('c'),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| match ix {
                0 => {
                    let _ = me.update(cx, |this, cx| {
                        this.overwrite_if_unchanged_then_close(cx);
                    });
                }
                1 => {
                    let _ = me.update(cx, |_, cx| cx.emit(EditorEvent::Close));
                }
                _ => {}
            },
            || {},
        );
    }

    /// Save, then close; a save that did not happen (the file changed on disk) keeps the editor open.
    fn overwrite_if_unchanged_then_close(&mut self, cx: &mut Context<Self>) {
        if self.stamp.is_some() && stamp(&self.abs) != self.stamp {
            return self.say(msg::changed_on_disk(self.shown()), cx);
        }
        self.overwrite_now(cx);
        if !self.doc.is_dirty() {
            cx.emit(EditorEvent::Close);
        }
    }

    // -- undo --------------------------------------------------------------------------------------

    pub fn undo_edit(&mut self, cx: &mut Context<Self>) {
        self.surface.follow = true;
        if self.doc.undo() {
            self.edited(cx);
        } else {
            self.say(msg::NOTHING_UNDO.get().to_string(), cx);
        }
        cx.notify();
    }

    pub fn redo_edit(&mut self, cx: &mut Context<Self>) {
        self.surface.follow = true;
        if self.doc.redo() {
            self.edited(cx);
        } else {
            self.say(msg::NOTHING_REDO.get().to_string(), cx);
        }
        cx.notify();
    }

    /// The caret's `(line, column)`, both 1-based.
    pub fn position(&self) -> (usize, usize) {
        let (l, c) = self.doc.cursor_line_col();
        (l + 1, c + 1)
    }

    pub fn grammar(&self) -> String {
        self.hl
            .as_ref()
            .map_or(msg::PLAIN_TEXT.get().to_string(), |h| h.name().to_string())
    }

    pub fn selection_text(&self) -> Option<String> {
        self.doc
            .selection()
            .map(|(a, b)| self.doc.text()[a..b].to_string())
    }

    /// The colour runs of line `line`, once highlighted (tests look for syntax colours).
    pub fn runs_of(&self, line: usize) -> Option<Vec<Run>> {
        self.line_runs(line)
    }

    /// Ctrl+V / the palette's Paste: the clipboard's text at the caret.
    pub fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        match cx.read_from_clipboard().and_then(|c| c.text()) {
            Some(text) => {
                ime::insert_str(self, &text);
                self.surface.follow = true;
                TextHost::edited(self, cx);
            }
            // The terminal UI's line, with the reason its clipboard library gives for an empty clipboard.
            None => self.say(
                gitpoulpi_i18n::msg::input::nothing_to_paste(
                    "The clipboard contents were not available in the requested format or the \
                     clipboard is empty.",
                ),
                cx,
            ),
        }
    }

    pub fn is_composing(&self) -> bool {
        self.surface.marked.is_some()
    }
}

impl Focusable for EditorPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.surface.focus.clone()
    }
}

crate::impl_text_input!(EditorPanel);

impl TextHost for EditorPanel {
    fn doc(&self) -> &Doc {
        &self.doc
    }
    fn edit<R>(&mut self, f: impl FnOnce(&mut Doc) -> R) -> R {
        f(&mut self.doc)
    }
    fn caret_doc(&mut self) -> &mut Doc {
        &mut self.doc
    }
    fn surface(&self) -> &Surface {
        &self.surface
    }
    fn surface_mut(&mut self) -> &mut Surface {
        &mut self.surface
    }
    fn edited(&mut self, cx: &mut Context<Self>) {
        if let (Some(line), Some(hl)) = (self.doc.take_changed_from(), self.hl.as_mut()) {
            hl.invalidate_from(line);
        }
        self.refresh_matches();
        cx.notify();
    }
    fn undo(&mut self, cx: &mut Context<Self>) {
        self.undo_edit(cx);
    }
    fn redo(&mut self, cx: &mut Context<Self>) {
        self.redo_edit(cx);
    }
    fn prepare_runs(&mut self, from: usize, to: usize) {
        let doc = &self.doc;
        if let Some(hl) = self.hl.as_mut() {
            let done = hl.advance_window(
                |i| doc.line(i),
                doc.line_count(),
                from,
                to,
                HIGHLIGHT_BUDGET,
            );
            self.hl_pending = !done;
        }
    }
    fn line_runs(&self, line: usize) -> Option<Vec<Run>> {
        self.hl.as_ref()?.line(line).map(<[Run]>::to_vec)
    }
    fn matches(&self) -> (&[Range<usize>], Option<usize>) {
        self.find
            .as_ref()
            .map_or((&[], None), |f| (&f.matches, f.current))
    }
    fn occurrences(&self, line: usize) -> Vec<Range<usize>> {
        self.occurrences_in(line)
    }
    fn line_numbers(&self) -> bool {
        self.line_numbers
    }
    fn show_whitespace(&self) -> bool {
        self.show_ws
    }
}

impl EditorPanel {
    /// Whether the editor draws its whitespace (the WS button, `Ctrl+Shift+Space`).
    pub fn whitespace_on(&self) -> bool {
        self.show_ws
    }

    /// The WS button (or `Ctrl+Shift+Space`): spaces, tabs and line ends shown or hidden.
    pub fn toggle_whitespace(&mut self, cx: &mut Context<Self>) {
        self.show_ws = !self.show_ws;
        cx.notify();
    }
}

/// Writes `bytes` to a temp file beside `path` and renames it over it, so a crash mid-write never leaves
/// half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.gitpoulpi-save-{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if let Ok(meta) = std::fs::metadata(path) {
            std::fs::set_permissions(&tmp, meta.permissions())?;
        }
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
