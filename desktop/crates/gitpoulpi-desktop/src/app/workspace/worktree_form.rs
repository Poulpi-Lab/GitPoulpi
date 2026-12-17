//! The Create worktree form (the terminal UI's `worktree_dialog`): a Name the Folder follows until the
//! Folder is edited, the Ref a new branch starts from (a searchable list), the Worktree branch (one field
//! with two meanings: a name that is no local branch makes a new branch from the Ref; the name of a free
//! local branch is checked out as it is), "Name after branch", "Regenerate", the AI naming while AI is on,
//! and whether the new worktree opens as a tab.
//!
//! The rules are `gitpoulpi_app::worktree_form`; this file keeps the names in step as the fields change.

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_app::worktree_form::{BranchChoice, WorktreeFields};
use gitpoulpi_core::domain::{
    short, worktree_name_after_branch, Ref, RefKind, Worktree, WorktreeAddOptions, WorktreeStart,
};
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Context, Entity, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::daemon::repo_ops::{self as rules, WorktreeSeed};
use crate::form_dialog::{self, ComboOption, Field, FormSpec, FormView, Values};

/// The field indices.
const NAME: usize = 0;
const FOLDER: usize = 1;
const REF: usize = 2;
const BRANCH: usize = 3;
/// The AI description (only while AI is on) and the "open as a tab" box follow.
#[cfg(feature = "ai")]
const DESCRIBE: usize = 4;

/// What the form remembers beyond its fields.
struct State {
    seed: WorktreeSeed,
    root: std::path::PathBuf,
    branches: Vec<BranchChoice>,
    /// What the Name, the Folder and the branch field last held when the form itself wrote them: a field
    /// that differs was typed by hand (Regenerate leaves it alone, the Folder stops following the Name).
    auto_name: String,
    auto_path: String,
    auto_branch: String,
    /// The branch field came from the caller: Regenerate leaves it alone.
    branch_given: bool,
}

impl State {
    /// The Ref the new branch starts from, as the Ref list says (`b:<branch>`, `c:<commit>`).
    fn start_of(&self, ref_value: &str) -> WorktreeStart {
        match ref_value.strip_prefix("b:") {
            Some(b) => WorktreeStart::Branch(b.to_string()),
            None => self.seed.start.clone(),
        }
    }

    /// Whether `start`'s branch is checked out in a worktree already.
    fn start_busy(&self, start: &WorktreeStart) -> bool {
        match start {
            WorktreeStart::Branch(b) => self
                .branches
                .iter()
                .find(|x| x.name == *b)
                .map(|x| x.busy)
                .unwrap_or(self.seed.branch_busy && self.seed.start == *start),
            WorktreeStart::Commit(_) => false,
        }
    }

    /// `Some(busy)` when `name` is a local branch, `None` when it is not one here (a new branch).
    fn branch_status(&self, name: &str) -> Option<bool> {
        if let Some(b) = self.branches.iter().find(|b| b.name == name) {
            return Some(b.busy);
        }
        match &self.seed.start {
            WorktreeStart::Branch(b) if b == name => Some(self.seed.branch_busy),
            _ => None,
        }
    }

    fn plan(&self, v: &Values) -> Result<(std::path::PathBuf, WorktreeAddOptions), String> {
        let start = self.start_of(v.text(REF));
        WorktreeFields {
            name: v.text(NAME),
            path: v.text(FOLDER),
            branch: v.text(BRANCH),
            start: &start,
            seed: &self.seed,
            start_busy: self.start_busy(&start),
            branches: &self.branches,
        }
        .plan()
    }

    /// The Worktree branch list: "no branch" (the Ref as it is), then the free local branches.
    fn branch_options(&self, start: &WorktreeStart) -> Vec<ComboOption> {
        let busy = self.start_busy(start);
        let none = match start {
            WorktreeStart::Branch(b) if !busy => msg::worktree::branch_hint_checkout(b),
            WorktreeStart::Branch(_) => msg::worktree::BRANCH_HINT_REQUIRED.get().into(),
            WorktreeStart::Commit(_) => msg::worktree::BRANCH_HINT_DETACHED.get().into(),
        };
        let mut options = vec![ComboOption::new(none, "")];
        let mut seen = std::collections::HashSet::new();
        for b in self.branches.iter().filter(|b| !b.busy) {
            if seen.insert(b.name.clone()) {
                options.push(ComboOption::new(b.name.clone(), b.name.clone()));
            }
        }
        if let WorktreeStart::Branch(b) = &self.seed.start {
            if !self.seed.branch_busy && seen.insert(b.clone()) {
                options.push(ComboOption::new(b.clone(), b.clone()));
            }
        }
        options
    }

    /// What the new branch starts from, worded.
    fn start_label(&self, start: &WorktreeStart) -> String {
        match start {
            WorktreeStart::Branch(b) => b.clone(),
            WorktreeStart::Commit(oid) => {
                if matches!(&self.seed.start, WorktreeStart::Commit(s) if s == oid)
                    && !self.seed.label.is_empty()
                {
                    self.seed.label.clone()
                } else {
                    short(*oid)
                }
            }
        }
    }
}

fn ref_value(start: &WorktreeStart) -> String {
    match start {
        WorktreeStart::Branch(b) => format!("b:{b}"),
        WorktreeStart::Commit(oid) => format!("c:{}", oid.to_hex()),
    }
}

/// The Ref list: the commit the form was opened on (a Log row, a tag, a remote branch) first, then the
/// local branches.
fn ref_options(seed: &WorktreeSeed, branches: &[BranchChoice]) -> Vec<ComboOption> {
    let mut options: Vec<ComboOption> = branches
        .iter()
        .map(|b| ComboOption::new(b.name.clone(), format!("b:{}", b.name)))
        .collect();
    match &seed.start {
        WorktreeStart::Commit(oid) => options.insert(
            0,
            ComboOption::new(
                msg::worktree::commit_choice(&seed.label, short(*oid)),
                ref_value(&seed.start),
            ),
        ),
        WorktreeStart::Branch(b) if !branches.iter().any(|x| x.name == *b) => {
            options.insert(0, ComboOption::new(b.clone(), format!("b:{b}")))
        }
        _ => {}
    }
    options
}

impl Workspace {
    /// The Create worktree form for `seed`; `choose` opens on the Worktree branch list.
    pub(super) fn worktree_form(
        &mut self,
        seed: WorktreeSeed,
        choose: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.backend.repo_root();
        let refs: Vec<Ref> = self.refs_snapshot(cx).refs;
        let worktrees: Vec<Worktree> = self.refs.read(cx).worktrees().to_vec();
        let branches: Vec<BranchChoice> = refs
            .iter()
            .filter_map(|r| match &r.kind {
                RefKind::LocalBranch { name } => Some(BranchChoice {
                    name: name.clone(),
                    busy: worktrees.iter().any(|w| w.branch.as_deref() == Some(name)),
                }),
                _ => None,
            })
            .collect();
        let generated = rules::generated_worktree_name();
        // What the branch field starts with: a branch the caller chose to open (free) is checked out as
        // it is, a name the caller proposed stays, anything else gets the generated name.
        let (branch, given) = match &seed.start {
            _ if choose => (String::new(), false),
            WorktreeStart::Branch(b) if !seed.branch_busy => (b.clone(), true),
            WorktreeStart::Commit(_) if !seed.new_branch.is_empty() => {
                (seed.new_branch.clone(), true)
            }
            _ => (generated.clone(), false),
        };
        let folder = rules::default_worktree_path(&root, &generated)
            .display()
            .to_string();
        #[cfg(feature = "ai")]
        let ai = crate::ai::enabled();
        #[cfg(not(feature = "ai"))]
        let ai = false;
        let state = Rc::new(RefCell::new(State {
            seed: seed.clone(),
            root,
            branches,
            auto_name: generated.clone(),
            auto_path: folder.clone(),
            auto_branch: if given { String::new() } else { branch.clone() },
            branch_given: given,
        }));
        let (ref_opts, branch_opts) = {
            let st = state.borrow();
            (
                ref_options(&seed, &st.branches),
                st.branch_options(&seed.start),
            )
        };
        let mut fields = vec![
            Field::text(
                msg::worktree::NAME.get(),
                msg::worktree::NAME_HINT,
                &generated,
            ),
            Field::text(
                msg::worktree::FOLDER.get(),
                msg::worktree::FOLDER_HINT,
                &folder,
            ),
            Field::combo(
                msg::worktree::REF_FIELD.get(),
                msg::worktree::REF_HINT,
                ref_opts,
                &ref_value(&seed.start),
                false,
            ),
            Field::combo(
                msg::worktree::BRANCH_FIELD.get(),
                msg::worktree::BRANCH_FIELD,
                branch_opts,
                &branch,
                true,
            ),
        ];
        if ai {
            // Several lines like the terminal's box: Enter adds one.
            fields.push(Field::area(
                msg::worktree::AI_DESCRIBE.get(),
                msg::worktree::AI_DESCRIBE_HINT,
                "",
            ));
        }
        let open_ix = fields.len();
        fields.push(Field::check(msg::worktree::OPEN_TAB.get(), true));
        let spec = FormSpec {
            title: msg::worktree::title(&seed.label),
            intro: Vec::new(),
            fields,
            submit: msg::dialog::CREATE.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let check = {
            let state = state.clone();
            move |v: &Values| state.borrow().plan(v).map(|_| ())
        };
        let form = form_dialog::open_sized(window, cx, spec, form_dialog::WIDE_FORM, check, {
            let state = state.clone();
            move |v, _, cx| {
                let planned = state.borrow().plan(&v);
                let open = v.check(open_ix);
                if let Ok((path, opts)) = planned {
                    with_workspace(cx, move |ws, _, cx| ws.add_worktree(path, opts, open, cx));
                }
            }
        });
        let weak = form.downgrade();
        form.update(cx, |f, cx| {
            f.add_tool(
                form_dialog::Tool::Browse,
                msg::dialog::BROWSE.get().to_string(),
                |_, window, cx| browse_folder(window, cx),
                cx,
            );
            // Browse... right of the folder, as the terminal UI's.
            f.tool_beside(form_dialog::Tool::Browse, 1, cx);
            // The terminal UI's label column (at least 14) left of Name, Folder, From and Branch, and
            // the "Open as a tab" box in the fields' column under them.
            f.set_beside_only(vec![NAME, FOLDER, REF, BRANCH, open_ix], 14, cx);
            // The terminal UI's footer: Tab next, Enter create, Browse, Space toggles the box.
            f.set_hints(
                || {
                    let mut hints = form_dialog::keys_hint(msg::dialog::HINT_CREATE.get(), true);
                    hints.retain(|(k, _)| k != "Ctrl+U");
                    hints.push((
                        "Space".to_string(),
                        msg::dialog::HINT_TOGGLE.get().to_string(),
                    ));
                    hints
                },
                cx,
            );
            let preview_state = state.clone();
            // "Will create" stays whole, the path and branch are cut at their start to keep one line.
            f.set_preview_lead(msg::worktree::WILL_CREATE.get().to_string(), cx);
            f.set_preview(
                Rc::new(move |v: &Values| {
                    Some(match preview_state.borrow().plan(v) {
                        Ok((path, opts)) => (rules::worktree_summary(&path, &opts), false),
                        Err(why) => (why, true),
                    })
                }),
                cx,
            );
            // Name after branch right of the name (Alt+N), Regenerate right of the branch (Alt+R), as the
            // terminal UI's; the AI naming sits beside Cancel.
            f.add_beside(
                0,
                msg::worktree::NAME_AFTER_BRANCH.get().to_string(),
                Some('n'),
                Rc::new({
                    let (state, weak) = (state.clone(), weak.clone());
                    move |window, cx| name_after_branch(&state, &weak, window, cx)
                }),
                cx,
            );
            f.add_beside(
                3,
                msg::worktree::REGENERATE.get().to_string(),
                Some('r'),
                Rc::new({
                    let (state, weak) = (state.clone(), weak.clone());
                    move |window, cx| regenerate(&state, &weak, window, cx)
                }),
                cx,
            );
            #[cfg(feature = "ai")]
            if ai {
                let (state, weak) = (state.clone(), weak.clone());
                // The button shows the description box (Hide puts it away again), like the terminal's.
                f.set_extra(
                    format!(
                        "{} {}",
                        crate::agent_view::SPARK,
                        msg::worktree::AI_BUTTON.get()
                    ),
                    Rc::new({
                        let weak = weak.clone();
                        move |window, cx| {
                            if let Some(form) = weak.upgrade() {
                                form.update(cx, |f, cx| f.toggle_box(window, cx));
                            }
                        }
                    }),
                    cx,
                );
                f.set_hidden_box(
                    DESCRIBE,
                    (
                        msg::worktree::AI_RUN.get().to_string(),
                        msg::worktree::AI_STOP.get().to_string(),
                        msg::worktree::AI_HIDE.get().to_string(),
                    ),
                    Rc::new(move |window, cx| name_with_ai(&state, &weak, window, cx)),
                    cx,
                );
            }
            f.set_on_edit(Rc::new({
                let (state, weak) = (state.clone(), weak.clone());
                move |ix, window, cx| edited(&state, &weak, ix, window, cx)
            }));
        });
        form.update(cx, |f, cx| {
            // Notes under the Ref and the branch say what the fields mean now.
            let v = f.values(cx);
            let st = state.borrow();
            refresh_notes(&st, &v, f, cx);
            if choose {
                f.open_combo(BRANCH, cx);
                f.focus_field(BRANCH, window, cx);
            }
        });
    }
}

/// Ctrl+B and the Browse button: the folder picker, starting at the Folder's parent; the worktree goes
/// inside the chosen folder, under the name the Folder already had.
fn browse_folder(window: &mut Window, cx: &mut App) {
    let current = form_dialog::current(cx)
        .map(|f| f.read(cx).values(cx).text(FOLDER).to_string())
        .unwrap_or_default();
    let field = std::path::PathBuf::from(&current);
    let start = field
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or(field.clone());
    form_dialog::choose_path_from(
        &start.to_string_lossy(),
        true,
        window,
        cx,
        move |dir, window, cx| {
            let leaf = field
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_else(|| "worktree".into());
            let path = dir.join(leaf).display().to_string();
            if let Some(form) = form_dialog::current(cx) {
                form.update(cx, |f, cx| {
                    f.set_text(FOLDER, &path, window, cx);
                    f.focus_field(BRANCH, window, cx);
                });
            }
        },
    );
}

/// The notes under the Ref and the Worktree branch.
fn refresh_notes(st: &State, v: &Values, f: &mut FormView, cx: &mut Context<FormView>) {
    let start = st.start_of(v.text(REF));
    let branch = v.text(BRANCH);
    let existing = !branch.is_empty() && st.branch_status(branch) == Some(false);
    let note = if branch.is_empty() {
        None
    } else if existing {
        Some(msg::worktree::HINT_EXISTING_BRANCH.get().to_string())
    } else if st.branch_status(branch).is_none() {
        Some(msg::worktree::hint_new_branch(st.start_label(&start)))
    } else {
        None
    };
    f.set_note(BRANCH, note, cx);
    // The Ref is unused while an existing branch is checked out as it is, and says so.
    f.set_note(
        REF,
        existing.then(|| msg::worktree::REF_UNUSED.get().to_string()),
        cx,
    );
}

fn set_text(form: &Entity<FormView>, ix: usize, text: &str, window: &mut Window, cx: &mut App) {
    form.update(cx, |f, cx| f.set_text(ix, text, window, cx));
}

/// A field changed: the Folder follows the Name until it is edited, the Ref moves where a new branch
/// starts (and what "no branch" means), the notes follow.
fn edited(
    state: &Rc<RefCell<State>>,
    form: &gpui_kit::WeakEntity<FormView>,
    ix: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(form) = form.upgrade() else { return };
    let v = form.read(cx).values(cx);
    if ix == NAME {
        let (follow, path) = {
            let st = state.borrow();
            (
                v.text(FOLDER) == st.auto_path || v.texts[FOLDER].trim() == st.auto_path,
                rules::default_worktree_path(&st.root, v.text(NAME))
                    .display()
                    .to_string(),
            )
        };
        if follow {
            state.borrow_mut().auto_path = path.clone();
            set_text(&form, FOLDER, &path, window, cx);
        }
    }
    if ix == REF {
        let options = {
            let st = state.borrow();
            st.branch_options(&st.start_of(v.text(REF)))
        };
        form.update(cx, |f, cx| f.set_combo_options(BRANCH, options, cx));
    }
    let v = form.read(cx).values(cx);
    let st = state.borrow();
    form.update(cx, |f, cx| refresh_notes(&st, &v, f, cx));
}

/// "Name after branch": the Name becomes `worktree-<branch>` (no doubled word), the Folder follows.
fn name_after_branch(
    state: &Rc<RefCell<State>>,
    form: &gpui_kit::WeakEntity<FormView>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(form) = form.upgrade() else { return };
    let branch = form.read(cx).values(cx).text(BRANCH).to_string();
    let name = worktree_name_after_branch(&branch);
    if name.is_empty() {
        form.update(cx, |f, cx| {
            f.set_error(Some(msg::worktree::NEED_BRANCH.get().to_string()), cx)
        });
        return;
    }
    state.borrow_mut().auto_name = name.clone();
    set_text(&form, NAME, &name, window, cx);
}

/// "Regenerate": a new `worktree-<id>`. It replaces the Name unless it was typed by hand, and the branch
/// only when it is a generated (or AI-proposed) new name: never one the user typed or the caller
/// proposed, nor an existing branch, nor an empty field. The Folder follows the Name as always.
fn regenerate(
    state: &Rc<RefCell<State>>,
    form: &gpui_kit::WeakEntity<FormView>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(form) = form.upgrade() else { return };
    let v = form.read(cx).values(cx);
    let generated = rules::generated_worktree_name();
    let (name_auto, branch_replaceable) = {
        let st = state.borrow();
        let branch = v.text(BRANCH);
        (
            v.text(NAME) == st.auto_name,
            !branch.is_empty()
                && !st.branch_given
                && branch == st.auto_branch
                && st.branch_status(branch).is_none(),
        )
    };
    if name_auto {
        state.borrow_mut().auto_name = generated.clone();
        set_text(&form, NAME, &generated, window, cx);
    }
    if branch_replaceable {
        state.borrow_mut().auto_branch = generated.clone();
        set_text(&form, BRANCH, &generated, window, cx);
    }
    form.update(cx, |f, cx| f.set_error(None, cx));
}

#[cfg(feature = "ai")]
type AiSink = Box<dyn Fn(gitpoulpi_link::ai_request::AiNames, &mut Window, &mut App)>;

#[cfg(feature = "ai")]
thread_local! {
    /// Who wants the next "Name with AI" answer: the open Create worktree form.
    static AI_SINK: RefCell<Option<AiSink>> = const { RefCell::new(None) };
}

/// The AI's answer to "Name with AI" (the window hands it over): `worktree-<slug>` and the new branch,
/// a branch that exists already made unique so the answer never silently checks something out.
#[cfg(feature = "ai")]
pub fn ai_named(names: gitpoulpi_link::ai_request::AiNames, window: &mut Window, cx: &mut App) {
    AI_SINK.with(|s| {
        if let Some(sink) = s.borrow().as_ref() {
            sink(names, window, cx)
        }
    });
}

#[cfg(feature = "ai")]
fn name_with_ai(
    state: &Rc<RefCell<State>>,
    form: &gpui_kit::WeakEntity<FormView>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(entity) = form.upgrade() else { return };
    let description = entity.read(cx).values(cx).text(DESCRIBE).to_string();
    if description.is_empty() {
        entity.update(cx, |f, cx| {
            f.box_state(
                false,
                Some((msg::worktree::AI_NEED_TEXT.get().to_string(), true)),
                false,
                cx,
            )
        });
        return;
    }
    let branches: Vec<String> = state
        .borrow()
        .branches
        .iter()
        .map(|b| b.name.clone())
        .collect();
    let (state, weak) = (state.clone(), form.clone());
    AI_SINK.with(|s| {
        *s.borrow_mut() = Some(Box::new(move |names, window, cx| {
            let Some(form) = weak.upgrade() else { return };
            let mut unique = names.branch.clone();
            let mut n = 2;
            while state.borrow().branch_status(&unique).is_some() {
                unique = format!("{}-{n}", names.branch);
                n += 1;
            }
            let name = worktree_name_after_branch(&names.name);
            {
                let mut st = state.borrow_mut();
                st.auto_name = name.clone();
                st.auto_branch = unique.clone();
                st.branch_given = false;
            }
            set_text(&form, NAME, &name, window, cx);
            set_text(&form, BRANCH, &unique, window, cx);
            // The box goes and the keyboard is on the Name again.
            form.update(cx, |f, cx| {
                f.box_state(false, None, true, cx);
                f.focus_field(NAME, window, cx);
            });
        }));
    });
    entity.update(cx, |f, cx| f.box_state(true, None, false, cx));
    let weak = form.clone();
    with_workspace(cx, move |ws, window, cx| {
        let started = ws.try_start_ai(
            crate::ai::AiRequest::WorktreeName {
                description,
                branches,
            },
            window,
            cx,
        );
        match started {
            // A running request is named by the status line until its answer lands.
            Ok(line) => ws.say(line, cx),
            // Refused (AI off, busy): the box says why, not the status line.
            Err(why) => {
                AI_SINK.with(|s| *s.borrow_mut() = None);
                if let Some(form) = weak.upgrade() {
                    form.update(cx, |f, cx| f.box_state(false, Some((why, true)), false, cx));
                }
            }
        }
    });
    let _ = window;
}

/// The AI could not name the worktree: the form says why (the terminal UI shows it in the dialog, not on
/// the status line). A canceled request says nothing.
#[cfg(feature = "ai")]
pub fn ai_failed(why: &str, cx: &mut App) {
    AI_SINK.with(|s| *s.borrow_mut() = None);
    if let Some(form) = form_dialog::current(cx) {
        let line = (why != "canceled").then(|| (msg::worktree::ai_failed(why), true));
        form.update(cx, |f, cx| f.box_state(false, line, false, cx));
    }
}
