//! The Script rule's editor: an overlay over the whole workbench, the terminal UI's "Lua script" panel
//! (`crates/gitpoulpi-tui/src/rewrite_view/script.rs`, `paint_script`). Left: "Script" and the editor with
//! its line numbers (a line the check names is marked in the danger colour), the check line, "Parameters"
//! with one row per parameter of the script's header (label, then the field; a missing value says so in the
//! field), the file to load from or save to, "Load from file...", "Save to file..." and, with AI on, the ✦
//! button. Right: "Test on selection" (lit while it can run, flat with the reason under it otherwise) with
//! what it runs on, Cancel while it runs, the status lines and the result table.
//!
//! The rule form lists the script as one line in the detail pane; a click on it (or Enter on it) opens this
//! overlay, as adding a Script rule does. What is typed goes into the rule at every key. Keys, as the
//! terminal UI's `on_script_key`: Tab / Shift+Tab walk the parts (the editor, each parameter, the file, the
//! buttons, the result table), F5 tests, Esc closes (in a text parameter it first puts the value back);
//! Enter or Space presses a button, the arrows step between the buttons and move in the table. A press
//! outside the panel or on its cross closes it. Files are repository-relative and read or written on the
//! spot; a path that could leave the repository is refused.

use std::path::{Component, Path, PathBuf};

use gitpoulpi_app::rewrite_rules::form::{FieldId, FieldInput, FieldValue};
use gitpoulpi_core::domain::rewrite::{Rule, ScriptLanguage};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_link::rewrite_script::{problem_lines, CheckView, ResultKind};
use gpui_kit::component::input::{
    Editor, EditorState, Escape, GutterDecoration, GutterDecorationCollection, GutterStyle,
    IndentInline, Input, InputEvent, InputState, OutdentInline,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window,
};

use gpui_kit::Focusable as _;

use super::{Notice, RewriteView};
use crate::check::Checkbox;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The key context of the overlay: its Tab, Esc and F5 win over the workbench's.
pub const CONTEXT: &str = "GpRewriteScript";

gpui_kit::actions!(
    gp_rewrite_script,
    [ScriptNext, ScriptPrev, ScriptEsc, ScriptTest]
);

/// Tab / Shift+Tab walk the overlay's parts, Esc closes it, F5 tests (the terminal UI's `on_script_key`).
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", ScriptNext, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("shift-tab", ScriptPrev, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("escape", ScriptEsc, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("f5", ScriptTest, Some(CONTEXT)),
    ]);
}

/// The height of one row of the overlay (the terminal's cell).
const ROW: f32 = 22.0;

/// The width of one terminal cell, for the terminal UI's breakpoints and column widths.
const CELL_W: f32 = 9.6;

/// Where "Save to file" proposes to write: next to the shared recipes, with the extension of the script's
/// language (the terminal UI's `default_path`).
// i18n-english: a path, not interface text.
fn default_path(language: ScriptLanguage) -> String {
    let extension = match language {
        ScriptLanguage::Lua | ScriptLanguage::LuaExternal => "lua",
        ScriptLanguage::Python => "py",
        ScriptLanguage::Shell if cfg!(windows) => "ps1",
        ScriptLanguage::Shell => "sh",
    };
    format!(".gitpoulpi/rewrite/script.{extension}")
}

/// Where the keyboard is in the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptFocus {
    Editor,
    /// Parameter `.0` of the script's header.
    Param(usize),
    Path,
    Load,
    Save,
    /// The ✦ Write with AI button (only offered with AI on).
    Ai,
    Test,
    Results,
}

/// The open overlay.
pub struct ScriptEditor {
    pub(super) focus: ScriptFocus,
    text: Entity<EditorState>,
    /// The danger marks beside the lines the check names.
    marks: GutterDecorationCollection,
    path: Entity<InputState>,
    /// The text parameters' fields: `(index in the header, field)`.
    params: Vec<(usize, Entity<InputState>)>,
    /// The toggles of the header, so a new header list rebuilds the fields.
    shape: Vec<(usize, bool)>,
    /// What loading, saving or a refused test said last.
    pub(super) note: Option<Notice>,
    /// The result table's cursor.
    pub(super) cursor: usize,
    rows: ScrollHandle,
    /// The panel's width at the last paint: side by side from 80 terminal cells, else one above the other.
    width: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    /// The rule as it was when a text parameter took the keys: Esc there puts it back.
    snapshot: Option<Rule>,
    /// The overlay's own focus, for the buttons and the result table.
    own: FocusHandle,
    _subs: Vec<Subscription>,
    param_subs: Vec<Subscription>,
}

impl RewriteView {
    // ---- reading (render and tests) --------------------------------------------------------------------

    pub fn script_editor_open(&self) -> bool {
        self.script.editor.is_some()
    }

    /// Where the keyboard is in the overlay (tests).
    pub fn script_editor_focus(&self) -> Option<ScriptFocus> {
        self.script.editor.as_ref().map(|e| e.focus)
    }

    /// What the overlay's note line says (tests).
    pub fn script_editor_note(&self) -> Option<String> {
        self.script
            .editor
            .as_ref()
            .and_then(|e| e.note.as_ref())
            .map(|n| n.text.clone())
    }

    /// The file path field's text (tests).
    pub fn script_editor_path(&self, cx: &gpui_kit::App) -> Option<String> {
        self.script
            .editor
            .as_ref()
            .map(|e| e.path.read(cx).value().to_string())
    }

    /// The editor's text (tests).
    pub fn script_editor_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.script
            .editor
            .as_ref()
            .map(|e| e.text.read(cx).value().to_string())
    }

    // ---- open and close --------------------------------------------------------------------------------

    /// Opens the editor on the script of the rule under the cursor. A file source has no text to edit here; a
    /// build without scripts says so.
    pub fn open_script_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !gitpoulpi_app::features::REWRITE_SCRIPTS {
            return self.say(t::SCRIPT_NOT_BUILT.get(), true, cx);
        }
        let Some(text) = self.script_text().map(str::to_string) else {
            return;
        };
        self.close_all_menus();
        let language = self
            .script_ref()
            .map_or(ScriptLanguage::Lua, |s| s.language);
        let editor = cx.new(|cx| {
            let mut s = EditorState::new(window, cx)
                .folding(false)
                .indent_guides(false)
                .soft_wrap(false);
            s.set_value(text, window, cx);
            s
        });
        let marks = editor.update(cx, |s, cx| {
            s.create_gutter_decorations_collection(vec![], cx)
        });
        let path = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            s.set_value(default_path(language), window, cx);
            s
        });
        let subs = vec![
            cx.subscribe_in(
                &editor,
                window,
                |this: &mut RewriteView, state, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = state.read(cx).value().to_string();
                        this.set_script_text(text, window, cx);
                    }
                    // A focus event arrives at the next frame: a key that moved the keyboard on since
                    // (Tab right after a click) wins.
                    if matches!(ev, InputEvent::Focus) && state.focus_handle(cx).is_focused(window)
                    {
                        this.set_script_focus_only(ScriptFocus::Editor, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &path,
                window,
                |this: &mut RewriteView, state, ev: &InputEvent, window, cx| match ev {
                    InputEvent::PressEnter { .. } => this.script_step_focus(1, window, cx),
                    InputEvent::Focus if state.focus_handle(cx).is_focused(window) => {
                        this.set_script_focus_only(ScriptFocus::Path, cx)
                    }
                    _ => {}
                },
            ),
        ];
        self.script.editor = Some(ScriptEditor {
            focus: ScriptFocus::Editor,
            text: editor,
            marks,
            path,
            params: Vec::new(),
            shape: Vec::new(),
            note: None,
            cursor: 0,
            rows: ScrollHandle::new(),
            width: Default::default(),
            snapshot: None,
            own: cx.focus_handle(),
            _subs: subs,
            param_subs: Vec::new(),
        });
        self.sync_script_editor(window, cx);
        // The editor takes the keys once the key that opened it is over: the palette's Enter would
        // otherwise reach it as a new line.
        cx.spawn_in(window, async move |this, cx| {
            this.update_in(cx, |v, window, cx| {
                if v.script_editor_focus() == Some(ScriptFocus::Editor) {
                    v.script_focus(ScriptFocus::Editor, window, cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Closes the overlay; the rule keeps what was typed. The detail pane's fields are rebuilt (they did not
    /// follow the overlay's parameters).
    pub fn close_script_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.script.editor.take().is_none() {
            return;
        }
        self.widgets = None;
        self.rebuild_widgets(window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Follows the rule: a text that changed elsewhere (a language's template, a load, the AI) replaces the
    /// editor's, the parameter fields follow the header, and their values the rule.
    pub(super) fn sync_script_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.script.editor.is_none() {
            return;
        }
        let Some(text) = self.script_text().map(str::to_string) else {
            return self.close_script_editor(window, cx);
        };
        let shape: Vec<(usize, bool)> = self
            .param_fields()
            .into_iter()
            .map(|(at, i)| {
                (
                    i,
                    matches!(self.detail.fields[at].value, FieldValue::Toggle(_)),
                )
            })
            .collect();
        let values: Vec<(usize, String)> = self
            .param_fields()
            .into_iter()
            .filter_map(|(at, i)| match &self.detail.fields[at].value {
                FieldValue::Text(v) => Some((i, v.clone())),
                _ => None,
            })
            .collect();
        let Some(ed) = self.script.editor.as_mut() else {
            return;
        };
        if ed.text.read(cx).value().as_ref() != text {
            ed.text.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        if ed.shape != shape {
            ed.shape = shape;
            let mut params = Vec::new();
            let mut subs = Vec::new();
            for (i, value) in &values {
                let i = *i;
                let input = cx.new(|cx| {
                    let mut s = InputState::new(window, cx);
                    s.set_value(value.clone(), window, cx);
                    s
                });
                subs.push(cx.subscribe_in(
                    &input,
                    window,
                    move |this: &mut RewriteView, input, ev: &InputEvent, window, cx| match ev {
                        InputEvent::Change => {
                            let v = input.read(cx).value().to_string();
                            if let Some(at) = this.param_at(i) {
                                this.edit_field(at, FieldInput::Text(v), window, cx);
                            }
                        }
                        InputEvent::PressEnter { .. } => {
                            if let Some(ed) = &mut this.script.editor {
                                ed.snapshot = None;
                            }
                            this.script_step_focus(1, window, cx);
                        }
                        InputEvent::Focus if input.focus_handle(cx).is_focused(window) => {
                            let snapshot = this.recipe.rules.get(this.rules.cursor).cloned();
                            if let Some(ed) = &mut this.script.editor {
                                if ed.focus != ScriptFocus::Param(i) || ed.snapshot.is_none() {
                                    ed.snapshot = snapshot;
                                }
                                ed.focus = ScriptFocus::Param(i);
                            }
                            cx.notify();
                        }
                        _ => {}
                    },
                ));
                params.push((i, input));
            }
            ed.params = params;
            ed.param_subs = subs;
        } else {
            for (i, value) in values {
                if let Some((_, input)) = ed.params.iter().find(|(p, _)| *p == i) {
                    if input.read(cx).value().as_ref() != value
                        && !input.read(cx).focus_handle(cx).is_focused(window)
                    {
                        input.update(cx, |s, cx| s.set_value(value, window, cx));
                    }
                }
            }
        }
        self.mark_bad_lines(cx);
    }

    /// The lines the check names get a danger mark beside their number (the terminal UI paints the number
    /// itself in the danger colour).
    fn mark_bad_lines(&mut self, cx: &mut Context<Self>) {
        let bad = match self.check_view() {
            CheckView::Problems(p) => problem_lines(&p),
            _ => Default::default(),
        };
        let danger = cx.global::<Skin>().danger;
        let Some(ed) = &self.script.editor else {
            return;
        };
        let text = ed.text.read(cx).value().to_string();
        let mut marks = Vec::new();
        let mut start = 0usize;
        for (n, line) in text.split('\n').enumerate() {
            if bad.contains(&(n + 1)) {
                marks.push(GutterDecoration::new(start..start + line.len()).with_color(danger));
            }
            start += line.len() + 1;
        }
        ed.marks.set(marks, cx);
    }

    /// The position in the detail form of parameter `i` of the header.
    fn param_at(&self, i: usize) -> Option<usize> {
        self.param_fields()
            .into_iter()
            .find(|(_, p)| *p == i)
            .map(|(at, _)| at)
    }

    /// Puts `text` into the rule's script: what the editor's keys do (it is vouched for as typed here).
    fn set_script_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.script_text() == Some(text.as_str()) {
            return;
        }
        if let Some(at) = self
            .detail
            .fields
            .iter()
            .position(|f| f.id == FieldId::ScriptText)
        {
            self.edit_field(at, FieldInput::Text(text), window, cx);
        }
    }

    // ---- focus -----------------------------------------------------------------------------------------

    /// The parts in Tab order for the script on screen.
    fn script_foci(&self) -> Vec<ScriptFocus> {
        let mut order = vec![ScriptFocus::Editor];
        order.extend(
            self.param_fields()
                .into_iter()
                .map(|(_, i)| ScriptFocus::Param(i)),
        );
        order.extend([ScriptFocus::Path, ScriptFocus::Load, ScriptFocus::Save]);
        if self.script_ai_offered() {
            order.push(ScriptFocus::Ai);
        }
        order.push(ScriptFocus::Test);
        if !self.test_lines().is_empty() {
            order.push(ScriptFocus::Results);
        }
        order
    }

    /// The focus moved there by a click inside a field: only the mark follows.
    fn set_script_focus_only(&mut self, to: ScriptFocus, cx: &mut Context<Self>) {
        if let Some(ed) = &mut self.script.editor {
            if ed.focus != to {
                ed.focus = to;
                ed.snapshot = None;
                cx.notify();
            }
        }
    }

    /// Moves the keyboard to `to`: its field takes the keys (a text parameter at once, as the terminal UI's
    /// fields), a button or the table the overlay's own focus.
    pub fn script_focus(&mut self, to: ScriptFocus, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = self.recipe.rules.get(self.rules.cursor).cloned();
        let Some(ed) = &mut self.script.editor else {
            return;
        };
        ed.focus = to;
        ed.snapshot = None;
        match to {
            ScriptFocus::Editor => ed.text.update(cx, |s, cx| s.focus(window, cx)),
            ScriptFocus::Path => ed.path.update(cx, |s, cx| s.focus(window, cx)),
            ScriptFocus::Param(i) => match ed.params.iter().find(|(p, _)| *p == i) {
                Some((_, input)) => {
                    ed.snapshot = snapshot;
                    input.update(cx, |s, cx| s.focus(window, cx));
                }
                None => ed.own.focus(window, cx),
            },
            _ => ed.own.focus(window, cx),
        }
        cx.notify();
    }

    /// The workbench took the keyboard back while the overlay is open (a palette or a dialog that closed gives
    /// the focus back to the view): its part on screen takes it again.
    pub(super) fn script_claim_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.question_open() || !self.focus.is_focused(window) {
            return;
        }
        if let Some(focus) = self.script_editor_focus() {
            self.script_focus(focus, window, cx);
        }
    }

    fn script_step_focus(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(focus) = self.script_editor_focus() else {
            return;
        };
        let order = self.script_foci();
        let at = order.iter().position(|f| *f == focus).unwrap_or(0) as isize;
        let next = order[(at + delta).rem_euclid(order.len() as isize) as usize];
        self.script_focus(next, window, cx);
    }

    // ---- keys ------------------------------------------------------------------------------------------

    /// Esc: in a text parameter that has the keys, the value it had is put back and the keys stay on the
    /// row; anywhere else the overlay closes.
    fn script_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editing = self.script.editor.as_ref().and_then(|ed| match ed.focus {
            ScriptFocus::Param(i) => ed
                .params
                .iter()
                .find(|(p, _)| *p == i)
                .filter(|(_, input)| input.read(cx).focus_handle(cx).is_focused(window))
                .map(|_| ed.snapshot.clone()),
            _ => None,
        });
        match editing {
            Some(snapshot) => {
                if let Some(rule) = snapshot {
                    if let Some(slot) = self.recipe.rules.get_mut(self.rules.cursor) {
                        *slot = rule;
                    }
                    self.touch();
                    self.sync_detail(window, cx);
                    // The fields show the value that was put back.
                    if let Some(ed) = &mut self.script.editor {
                        ed.shape.clear();
                    }
                    self.sync_script_editor(window, cx);
                }
                if let Some(ed) = &mut self.script.editor {
                    ed.snapshot = None;
                    ed.own.focus(window, cx);
                }
                cx.notify();
            }
            None => self.close_script_editor(window, cx),
        }
    }

    /// The keys of a part that is not a text field (the buttons, a toggle, the result table).
    fn script_own_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(focus) = self.script_editor_focus() else {
            return false;
        };
        match focus {
            ScriptFocus::Load | ScriptFocus::Save | ScriptFocus::Ai | ScriptFocus::Test => {
                match key {
                    "enter" | "space" => match focus {
                        ScriptFocus::Load => self.load_script_file(window, cx),
                        ScriptFocus::Save => self.save_script_file(cx),
                        ScriptFocus::Ai => self.open_ai_script(window, cx),
                        _ => self.start_script_test(cx),
                    },
                    "right" | "down" => self.script_step_focus(1, window, cx),
                    "left" | "up" => self.script_step_focus(-1, window, cx),
                    _ => return false,
                }
            }
            ScriptFocus::Param(i) => match key {
                "enter" | "space" => {
                    if let Some(at) = self.param_at(i) {
                        self.step_field(at, 1, window, cx);
                    }
                }
                "down" => self.script_step_focus(1, window, cx),
                "up" => self.script_step_focus(-1, window, cx),
                _ => return false,
            },
            ScriptFocus::Results => {
                let last = self.test_lines().len().saturating_sub(1) as isize;
                let page = 10isize;
                let step = match key {
                    "up" | "k" => -1,
                    "down" | "j" => 1,
                    "pageup" => -page,
                    "pagedown" => page,
                    "home" => isize::MIN / 2,
                    "end" => isize::MAX / 2,
                    _ => return false,
                };
                if let Some(ed) = &mut self.script.editor {
                    ed.cursor = (ed.cursor as isize + step).clamp(0, last.max(0)) as usize;
                    ed.rows.scroll_to_item(ed.cursor);
                }
            }
            ScriptFocus::Editor | ScriptFocus::Path => return false,
        }
        cx.notify();
        true
    }

    // ---- files -----------------------------------------------------------------------------------------

    /// The file `path` inside the repository, or `None` for anything that could leave it.
    fn script_file(&self, path: &str) -> Option<PathBuf> {
        let rel = Path::new(path.trim());
        if path.trim().is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            return None;
        }
        Some(self.store.repo_root.join(rel))
    }

    fn script_path_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.script
            .editor
            .as_ref()
            .map(|e| e.path.read(cx).value().trim().to_string())
    }

    /// "Load from file": the file's text replaces the script.
    pub fn load_script_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.script_path_text(cx) else {
            return;
        };
        let Some(full) = self.script_file(&path) else {
            return self.script_note(t::SCRIPT_PATH_BAD.get().to_string(), true, cx);
        };
        match std::fs::read_to_string(&full) {
            Ok(text) => {
                // A loaded script came from a file of the repository: it is not vouched for as typed here.
                if let Some(at) = self
                    .detail
                    .fields
                    .iter()
                    .position(|f| f.id == FieldId::ScriptText)
                {
                    self.script.loading = true;
                    self.edit_field(at, FieldInput::Text(text), window, cx);
                    self.script.loading = false;
                }
                self.script_note(t::script_load_ok(path), false, cx);
            }
            Err(e) => self.script_note(t::script_file_failed(path, e), true, cx),
        }
    }

    /// "Save to file": the script is written to the file (folders made).
    pub fn save_script_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.script_path_text(cx) else {
            return;
        };
        let Some(full) = self.script_file(&path) else {
            return self.script_note(t::SCRIPT_PATH_BAD.get().to_string(), true, cx);
        };
        let text = self.script_text().unwrap_or("").to_string();
        let written = full
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&full, text));
        match written {
            Ok(()) => self.script_note(t::script_save_ok(path), false, cx),
            Err(e) => self.script_note(t::script_file_failed(path, e), true, cx),
        }
    }

    // ---- the screen ------------------------------------------------------------------------------------

    /// A button of the overlay (the terminal UI's `dialog_kit::button`): `primary` on the accent, flat and dim
    /// while it cannot act, the selection fill while it has the keys.
    fn script_button(
        &self,
        skin: &Skin,
        id: &'static str,
        label: String,
        primary: bool,
        enabled: bool,
        focused: bool,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        super::render::button_or_off(skin, id, label, primary, enabled)
            .debug_selector(move || id.to_string())
            .flex_none()
            .when(focused && enabled, |d| d.bg(skin.selection))
    }

    /// The overlay and the shield over the rest of the workbench, while it is open.
    pub(super) fn script_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.script.editor.as_ref()?;
        // A question goes in front: the overlay waits behind it (the terminal UI paints one of them).
        if self.question_open() {
            return None;
        }
        self.mark_bad_lines(cx);
        let skin = cx.global::<Skin>().clone();
        let ed = self.script.editor.as_ref()?;
        let own = ed.own.clone();
        let external = self.script_ref().is_some_and(|s| s.language.is_external());
        let title = if external {
            t::SCRIPT_TITLE_EXTERNAL.get()
        } else {
            t::SCRIPT_TITLE.get()
        };
        // The terminal UI's breakpoints, in its cells: side by side from 80 columns, nothing but a line asking
        // for room under 40 columns or 12 rows.
        let (w, h) = ed.width.get();
        let cell = zpx(CELL_W).as_f32();
        let wide = w >= 80.0 * cell;
        let small = w > 0.0 && (w < 40.0 * cell || h < 12.0 * zpx(ROW).as_f32());
        let probe = {
            let measured = ed.width.clone();
            let me = cx.entity().downgrade();
            gpui_kit::canvas(
                move |b, _, cx| {
                    let now = (b.size.width.as_f32(), b.size.height.as_f32());
                    let was = measured.get();
                    if (was.0 - now.0).abs() > 0.5 || (was.1 - now.1).abs() > 0.5 {
                        measured.set(now);
                        let me = me.clone();
                        cx.defer(move |cx| {
                            let _ = me.update(cx, |_, cx| cx.notify());
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        };
        let left = self.script_left(&skin, cx);
        let right = self.script_right(&skin, cx);
        let ai_mark = self.ai_mark_visible();
        let body = if small {
            div()
                .id("rewrite-script-too-small")
                .debug_selector(|| "rewrite-script-too-small".into())
                .px_2()
                .text_sm()
                .text_color(skin.muted)
                .child(t::SCRIPT_TOO_SMALL.get())
                .into_any_element()
        } else if wide {
            h_flex()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(0.48))
                        .min_w(zpx(300.0))
                        .flex_none()
                        .child(left),
                )
                .child(div().h_full().w(zpx(1.0)).flex_none().bg(skin.muted))
                .child(div().h_full().flex_1().min_w_0().child(right))
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .h(gpui_kit::relative(0.6))
                        .min_h(zpx(10.0 * ROW))
                        .flex_none()
                        .child(left),
                )
                .child(div().w_full().h(zpx(1.0)).flex_none().bg(skin.muted))
                .child(div().flex_1().min_h_0().child(right))
                .into_any_element()
        };
        let panel = v_flex()
            .id("rewrite-script-editor")
            .debug_selector(|| "rewrite-script-editor".into())
            .key_context(CONTEXT)
            .track_focus(&own)
            .occlude()
            .absolute()
            .top(zpx(ROW))
            .bottom(zpx(ROW))
            .left(zpx(16.0))
            .right(zpx(16.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border_focused)
            .rounded(zpx(3.0))
            .shadow_md()
            .child(probe)
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation()
            })
            // The text fields' own Tab, Shift+Tab and Esc are the overlay's (the terminal UI's keys).
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                cx.stop_propagation();
                this.script_step_focus(1, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                cx.stop_propagation();
                this.script_step_focus(-1, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.script_escape(window, cx);
            }))
            .on_action(
                cx.listener(|this, _: &ScriptNext, window, cx| {
                    this.script_step_focus(1, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &ScriptPrev, window, cx| {
                this.script_step_focus(-1, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ScriptEsc, window, cx| this.script_escape(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ScriptTest, _, cx| this.start_script_test(cx)))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let ks = &ev.keystroke;
                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                if this.script_own_key(ks.key.as_str(), window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(
                h_flex()
                    .flex_none()
                    .px_2()
                    .pt_1()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .id("rewrite-script-title")
                            .debug_selector(|| "rewrite-script-title".into())
                            .text_sm()
                            .text_color(skin.accent)
                            .child(title),
                    )
                    .when(ai_mark, |d| {
                        d.child(
                            h_flex()
                                .id("rewrite-script-ai-mark")
                                .debug_selector(|| "rewrite-script-ai-mark".into())
                                .gap_1()
                                .text_sm()
                                .child(div().text_color(skin.ai).child(crate::agent_view::SPARK))
                                .child(
                                    div()
                                        .text_color(skin.accent)
                                        .child(gitpoulpi_i18n::msg::rewrite_ai::BANNER.get()),
                                ),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        crate::panels::editor::view::close_cross("rewrite-script-close", &skin)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_script_editor(window, cx)
                            })),
                    ),
            )
            .child(body);
        // A press outside the panel closes it (the terminal UI's `ScriptShield`).
        Some(
            div()
                .id("rewrite-script-shield")
                .debug_selector(|| "rewrite-script-shield".into())
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    gpui_kit::MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_script_editor(window, cx);
                    }),
                )
                .child(panel)
                .into_any_element(),
        )
    }

    /// The left half: the editor, the check, the parameters, the file and its buttons.
    fn script_left(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(ed) = &self.script.editor else {
            return div().into_any_element();
        };
        let focus = ed.focus;
        let (check, check_bad) = self.check_lines();
        let check_ok = matches!(self.check_view(), CheckView::Ok(_) | CheckView::ExternalOk);
        let check_color = if check_bad {
            skin.danger
        } else if check_ok {
            skin.text
        } else {
            skin.muted
        };
        let heading = |label: &'static str, id: &'static str, on: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .flex_none()
                .h(zpx(ROW))
                .px_1()
                .flex()
                .items_center()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(if on { skin.accent } else { skin.text })
                .child(label)
        };
        let params = self.param_fields();
        let label_cells = params
            .iter()
            .map(|(at, _)| self.detail.fields[*at].title().chars().count())
            .max()
            .unwrap_or(8)
            .clamp(8, 28);
        let label_w = zpx(label_cells as f32 * CELL_W);
        let value_w = zpx(24.0 * CELL_W);
        let (text_c, muted, danger, input_bg, hover) = (
            skin.text,
            skin.muted,
            skin.danger,
            skin.input_bg,
            skin.hover,
        );
        let mut rows = v_flex()
            .flex_none()
            .max_h(zpx(4.0 * ROW))
            .id("rewrite-script-params");
        if params.is_empty() {
            rows = rows.child(
                div()
                    .px_1()
                    .text_sm()
                    .text_color(muted)
                    .child(t::SCRIPT_PARAMS_NONE.get()),
            );
        }
        for (at, i) in params {
            let field = &self.detail.fields[at];
            let on = focus == ScriptFocus::Param(i);
            let value: AnyElement = match &field.value {
                FieldValue::Toggle(checked) => Checkbox::new(("rewrite-script-param-check", i))
                    .checked(*checked)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.script_focus(ScriptFocus::Param(i), window, cx);
                        if let Some(at) = this.param_at(i) {
                            this.edit_field(at, FieldInput::Toggle(*on), window, cx);
                        }
                    }))
                    .into_any_element(),
                FieldValue::Text(shown) => {
                    let input = ed.params.iter().find(|(p, _)| *p == i).map(|(_, x)| x);
                    // A missing value says so where it is missing, in the danger colour, until the field
                    // takes the keys.
                    match (&field.error, shown.is_empty(), on, input) {
                        (Some(why), true, false, _) | (Some(why), true, _, None) => div()
                            .id(("rewrite-script-param-missing", i))
                            .debug_selector(move || format!("rewrite-script-param-{i}"))
                            .w(value_w)
                            .h(zpx(ROW - 2.0))
                            .px_2()
                            .flex()
                            .items_center()
                            .rounded(zpx(3.0))
                            .bg(input_bg)
                            .hover(move |d| d.bg(hover))
                            .cursor_text()
                            .text_sm()
                            .text_color(danger)
                            .truncate()
                            .child(SharedString::from(why.clone()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.script_focus(ScriptFocus::Param(i), window, cx)
                            }))
                            .into_any_element(),
                        (_, _, _, Some(input)) => {
                            use gpui_kit::component::Sizable as _;
                            div()
                                .debug_selector(move || format!("rewrite-script-param-{i}"))
                                .w(value_w)
                                .child(Input::new(input).small())
                                .into_any_element()
                        }
                        _ => div().into_any_element(),
                    }
                }
                FieldValue::Choice { .. } => div().into_any_element(),
            };
            let error_beside = field.error.clone().filter(|_| match &field.value {
                FieldValue::Text(t) => !t.is_empty(),
                _ => true,
            });
            rows = rows.child(
                h_flex()
                    .flex_none()
                    .min_h(zpx(ROW))
                    .gap_2()
                    .pl(zpx(16.0))
                    .items_center()
                    .child(
                        div()
                            .w(label_w)
                            .flex_none()
                            .truncate()
                            .text_sm()
                            .text_color(text_c)
                            .child(SharedString::from(field.title().to_string())),
                    )
                    .child(value)
                    .when_some(error_beside, |d, why| {
                        d.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(danger)
                                .child(SharedString::from(why)),
                        )
                    }),
            );
        }
        let path_on = focus == ScriptFocus::Path;
        let ai_offered = self.script_ai_offered();
        let ai_busy = ai_busy();
        let gutter = GutterStyle::default()
            .with_line_number_color(skin.muted)
            .with_active_line_number_color(skin.muted);
        v_flex()
            .id("rewrite-script-left")
            .size_full()
            .p_1()
            .child(heading(
                t::SCRIPT_EDITOR_LABEL.get(),
                "rewrite-script-label",
                focus == ScriptFocus::Editor,
            ))
            .child(
                div()
                    .id("rewrite-script-text")
                    .debug_selector(|| "rewrite-script-text".into())
                    .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                        this.set_script_focus_only(ScriptFocus::Editor, cx)
                    }))
                    .flex_1()
                    .min_h(zpx(3.0 * ROW))
                    .mx_1()
                    .rounded(zpx(3.0))
                    .bg(input_bg)
                    .font_family(crate::fonts::MONO_FAMILY)
                    .child(
                        Editor::new(&ed.text)
                            .h_full()
                            .appearance(false)
                            .gutter_style(gutter),
                    ),
            )
            .child(
                v_flex()
                    .id("rewrite-script-check-lines")
                    .debug_selector(|| "rewrite-script-check-lines".into())
                    .flex_none()
                    .px_1()
                    .children(check.into_iter().map(move |line| {
                        div()
                            .h(zpx(ROW))
                            .flex()
                            .items_center()
                            .truncate()
                            .text_sm()
                            .text_color(check_color)
                            .child(SharedString::from(line))
                    })),
            )
            .child(heading(
                t::SCRIPT_PARAMS_LABEL.get(),
                "rewrite-script-params-label",
                matches!(focus, ScriptFocus::Param(_)),
            ))
            .child(rows)
            .child(
                h_flex()
                    .flex_none()
                    .min_h(zpx(ROW))
                    .gap_2()
                    .pl(zpx(16.0))
                    .items_center()
                    .child(
                        div()
                            .w(label_w)
                            .flex_none()
                            .truncate()
                            .text_sm()
                            .child(t::SCRIPT_FILE_LABEL.get()),
                    )
                    .child({
                        use gpui_kit::component::Sizable as _;
                        div()
                            .id("rewrite-script-path")
                            .debug_selector(|| "rewrite-script-path".into())
                            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                                this.set_script_focus_only(ScriptFocus::Path, cx)
                            }))
                            .flex_1()
                            .min_w_0()
                            .mr_1()
                            .child(Input::new(&ed.path).small())
                            .when(path_on, |d| d)
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .pt_1()
                    .pl(zpx(16.0))
                    .gap_2()
                    .child(
                        self.script_button(
                            skin,
                            "rewrite-script-load",
                            t::SCRIPT_BTN_LOAD.get().to_string(),
                            false,
                            true,
                            focus == ScriptFocus::Load,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.script_focus(ScriptFocus::Load, window, cx);
                            this.load_script_file(window, cx);
                        })),
                    )
                    .child(
                        self.script_button(
                            skin,
                            "rewrite-script-save",
                            t::SCRIPT_BTN_SAVE.get().to_string(),
                            false,
                            true,
                            focus == ScriptFocus::Save,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.script_focus(ScriptFocus::Save, window, cx);
                            this.save_script_file(cx);
                        })),
                    )
                    .when(ai_offered, |d| {
                        d.child(
                            super::render::button_or_off(
                                skin,
                                "rewrite-script-ai",
                                "",
                                false,
                                !ai_busy,
                            )
                            .debug_selector(|| "rewrite-script-ai".into())
                            .flex_none()
                            .gap_1()
                            .when(focus == ScriptFocus::Ai && !ai_busy, |d| {
                                d.bg(skin.selection)
                            })
                            .child(
                                div()
                                    .text_color(if ai_busy { skin.muted } else { skin.ai })
                                    .child(crate::agent_view::SPARK),
                            )
                            .child(gitpoulpi_i18n::msg::rewrite_ai::BTN_WRITE.get())
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.script_focus(ScriptFocus::Ai, window, cx);
                                    this.open_ai_script(window, cx);
                                },
                            )),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The right half: Test on selection, the status lines and the result table.
    fn script_right(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(ed) = &self.script.editor else {
            return div().into_any_element();
        };
        let focus = ed.focus;
        let running = self.test_running();
        let blocked = self.test_blocker().is_some();
        let mut lines: Vec<(String, gpui_kit::Hsla)> = Vec::new();
        if let Some(note) = &ed.note {
            lines.push((
                note.text.clone(),
                if note.error { skin.danger } else { skin.muted },
            ));
        }
        let (status, bad, dim) = self.test_status();
        let color = if bad {
            skin.danger
        } else if dim {
            skin.muted
        } else {
            skin.text
        };
        lines.extend(status.into_iter().map(|l| (l, color)));
        let results = self.test_lines();
        let (accent, text_c, muted, sel, hover) = (
            skin.accent,
            skin.text,
            skin.muted,
            skin.selection,
            skin.hover,
        );
        let cursor = ed.cursor;
        let table = (!results.is_empty()).then(|| {
            v_flex()
                .flex_1()
                .min_h_0()
                .child(
                    h_flex()
                        .flex_none()
                        .h(zpx(ROW))
                        .px_1()
                        .items_center()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child(
                            div()
                                .w(zpx(8.0 * CELL_W))
                                .flex_none()
                                .child(t::SCRIPT_COL_COMMIT.get()),
                        )
                        .child(div().child(t::SCRIPT_COL_CHANGE.get())),
                )
                .child(
                    v_flex()
                        .id("rewrite-script-rows")
                        .debug_selector(|| "rewrite-script-rows".into())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&ed.rows)
                        .children(results.into_iter().enumerate().map(|(ix, line)| {
                            let selected = focus == ScriptFocus::Results && cursor == ix;
                            h_flex()
                                .id(("rewrite-script-row", ix))
                                .debug_selector(move || format!("rewrite-script-row-{ix}"))
                                .flex_none()
                                .h(zpx(ROW))
                                .px_1()
                                .items_center()
                                .text_sm()
                                .cursor_pointer()
                                .hover(move |d| d.bg(hover))
                                .when(selected, move |d| d.bg(sel))
                                .child(
                                    div()
                                        .w(zpx(8.0 * CELL_W))
                                        .flex_none()
                                        .text_color(accent)
                                        .child(line.commit.unwrap_or_default()),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(if line.kind == ResultKind::Change {
                                            text_c
                                        } else {
                                            muted
                                        })
                                        .child(SharedString::from(line.text)),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.script_focus(ScriptFocus::Results, window, cx);
                                    if let Some(ed) = &mut this.script.editor {
                                        ed.cursor = ix;
                                    }
                                    cx.notify();
                                }))
                        })),
                )
        });
        v_flex()
            .id("rewrite-script-right")
            .size_full()
            .p_1()
            .gap_1()
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .px_1()
                    .items_center()
                    .child(
                        self.script_button(
                            skin,
                            "rewrite-script-test",
                            t::SCRIPT_BTN_TEST.get().to_string(),
                            true,
                            !blocked && !running,
                            focus == ScriptFocus::Test,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.script_focus(ScriptFocus::Test, window, cx);
                            this.start_script_test(cx);
                        })),
                    )
                    .when(running, |d| {
                        d.child(
                            super::render::button(
                                skin,
                                "rewrite-script-cancel",
                                t::SCRIPT_BTN_CANCEL.get(),
                                false,
                            )
                            .debug_selector(|| "rewrite-script-cancel".into())
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_script_test(cx))),
                        )
                    })
                    .when(!running && !self.scope_ctx.test_commits.is_empty(), |d| {
                        d.child(
                            div()
                                .id("rewrite-script-target")
                                .debug_selector(|| "rewrite-script-target".into())
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(muted)
                                .child(self.test_target()),
                        )
                    }),
            )
            .child(
                v_flex()
                    .id("rewrite-script-status")
                    .debug_selector(|| "rewrite-script-status".into())
                    .flex_none()
                    .px_1()
                    .pb(zpx(ROW))
                    .children(lines.into_iter().take(4).map(|(line, color)| {
                        div()
                            .text_sm()
                            .text_color(color)
                            .child(SharedString::from(line))
                    })),
            )
            .children(table)
            .into_any_element()
    }
}

/// Whether an AI request runs (the ✦ button is flat meanwhile).
fn ai_busy() -> bool {
    #[cfg(feature = "ai")]
    {
        crate::ai::running()
    }
    #[cfg(not(feature = "ai"))]
    {
        false
    }
}
