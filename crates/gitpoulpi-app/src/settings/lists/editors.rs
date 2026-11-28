//! The Open in page (`[[ui.open_in]]`, `ui.open_in_default`) and the Images
//! page's editor list (`[[ui.image_editors]]`, `ui.image_editor_default`):
//! one list of `OpenInEntry` with a label, a command and a default.
//!
//! The list on screen is the saved array when the file has one, else a
//! computed one the frontend gets from `gitpoulpi_config::open_in` /
//! `image_editors` (what this machine has). The first edit turns it into a
//! real array; every edit rewrites the whole array. The writers here take the
//! list by value and return an [`EditorEdit`] naming what to write.

use super::{AddKind, ListItem, ListOp, ListSpec, Mark};
use crate::settings::{Action, Control, Row, Target};
use gitpoulpi_config::open_in::{self, OpenInEntry, Os};
use gitpoulpi_config::{image_editors, set_image_editors_in_file, set_open_in_in_file};
use gitpoulpi_i18n::msg::{settings_images as images_t, settings_open_in as t};
use std::path::Path;

/// Which of the two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorsPage {
    /// The tab bar's "Open in" dropdown.
    OpenIn,
    /// The image view's "Edit in" combobox.
    Images,
}

/// A row of an entry's own, or the variable chips under the Command row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Label,
    Command,
    /// The variable chips: append one to the command.
    Chips,
    /// "Can open a worktree" (a checkbox; Open in only).
    Worktree,
}

/// The page-level buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorButton {
    Test,
    Restore,
}

/// The variable chips of the Open in Command row.
pub const OPEN_IN_VARIABLES: [&str; 5] =
    ["${cwd}", "${repo}", "${branch}", "${name}", "${web_url}"];
/// The variable chips of the Images Command row.
pub const IMAGE_VARIABLES: [&str; 4] = ["${file}", "${dir}", "${name}", "${repo}"];

impl EditorsPage {
    /// The variable chips under the Command row.
    pub fn variables(self) -> &'static [&'static str] {
        match self {
            EditorsPage::OpenIn => &OPEN_IN_VARIABLES,
            EditorsPage::Images => &IMAGE_VARIABLES,
        }
    }

    /// The config key of the default entry's label.
    pub fn default_key(self) -> &'static str {
        match self {
            EditorsPage::OpenIn => "ui.open_in_default",
            EditorsPage::Images => "ui.image_editor_default",
        }
    }

    /// The config key of the array (the status line names it on a failure).
    pub fn array_key(self) -> &'static str {
        match self {
            EditorsPage::OpenIn => "ui.open_in",
            EditorsPage::Images => "ui.image_editors",
        }
    }

    /// The status text after the array was written.
    pub fn saved_text(self) -> &'static str {
        match self {
            EditorsPage::OpenIn => t::SAVED.get(),
            EditorsPage::Images => images_t::SAVED.get(),
        }
    }

    /// Writes the whole array (`None`: the key's absence, the computed list
    /// again) to the config file at `path`.
    pub fn write_array(
        self,
        path: &Path,
        list: Option<&[OpenInEntry]>,
    ) -> gitpoulpi_config::Result<()> {
        match self {
            EditorsPage::OpenIn => set_open_in_in_file(path, list),
            EditorsPage::Images => set_image_editors_in_file(path, list),
        }
    }

    fn default_index(self, list: &[OpenInEntry], default: &str) -> usize {
        match self {
            EditorsPage::OpenIn => open_in::default_index(list, default),
            EditorsPage::Images => image_editors::default_index(list, default),
        }
    }

    fn validate(self, command: &str) -> Result<(), String> {
        match self {
            EditorsPage::OpenIn => open_in::validate(command).map_err(|e| e.to_string()),
            EditorsPage::Images => image_editors::validate(command).map_err(|e| e.to_string()),
        }
    }

    fn target(self, field: EditorField) -> Target {
        Target::Editor(self, field)
    }
}

/// The entry the rows edit: `index` clamped, `None` for an empty list.
pub fn selected(list: &[OpenInEntry], index: usize) -> Option<usize> {
    (!list.is_empty()).then(|| index.min(list.len() - 1))
}

/// The Add menu's presets for Open in: a placeholder first, then what was
/// detected, then this OS's presets by group (the ones this machine can use
/// first). Entries already in `have` are left out. `detecting`: the
/// background lookup has not answered.
pub fn open_in_presets(
    have: Vec<OpenInEntry>,
    detected: &open_in::Detected,
    detecting: bool,
    os: Os,
) -> Vec<(String, Option<OpenInEntry>)> {
    let placeholder = if detecting {
        t::DETECTING.get()
    } else {
        t::PRESET_PLACEHOLDER.get()
    };
    let mut out = vec![(placeholder.to_string(), None)];
    let mut seen = have;
    let mut push = |group: &str, entry: OpenInEntry, out: &mut Vec<_>| {
        if seen.contains(&entry) {
            return;
        }
        let text = format!(
            "{}: {}",
            crate::settings::choice_labels::open_in_group(group),
            entry.label
        );
        seen.push(entry.clone());
        out.push((text, Some(entry)));
    };
    for entry in open_in::effective_list(None, detected, os) {
        push("detected", entry, &mut out);
    }
    for preset in open_in::picker_order(os, detected) {
        push(preset.group, preset.entry(), &mut out);
    }
    out
}

/// The Add menu's presets for the Images editors: a placeholder first, then
/// this OS's presets, the detected ones first and marked. `detected` is
/// `None` until the lookup answered.
pub fn image_presets(
    have: Vec<OpenInEntry>,
    detected: Option<&image_editors::Detected>,
    os: Os,
) -> Vec<(String, Option<OpenInEntry>)> {
    let placeholder = if detected.is_none() {
        t::DETECTING.get()
    } else {
        t::PRESET_PLACEHOLDER.get()
    };
    let mut out = vec![(placeholder.to_string(), None)];
    let mut seen = have;
    let none = image_editors::Detected::default();
    let detected = detected.unwrap_or(&none);
    for preset in image_editors::picker_order(os, detected) {
        let entry = preset.entry();
        if seen.contains(&entry) {
            continue;
        }
        let mut text = String::new();
        if detected.has(preset.id) {
            text.push_str(t::GROUP_DETECTED.get());
            text.push_str(": ");
        }
        text.push_str(&entry.label);
        seen.push(entry.clone());
        out.push((text, Some(entry)));
    }
    out
}

/// The page-level rows after the page's plain rows: the default entry
/// (absent for an empty list) and Restore.
pub fn general_rows(page: EditorsPage, list: &[OpenInEntry], default: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if !list.is_empty() {
        let help = match page {
            EditorsPage::OpenIn => t::DEFAULT_ENTRY_HELP.get(),
            EditorsPage::Images => images_t::DEFAULT_ENTRY_HELP.get(),
        };
        rows.push(
            Row::global(
                t::DEFAULT_ENTRY.get(),
                page.default_key(),
                Control::Choice {
                    options: list.iter().map(|e| e.label.clone()).collect(),
                    index: page.default_index(list, default),
                },
            )
            .with_help(help),
        );
    }
    let help = match page {
        EditorsPage::OpenIn => t::RESTORE_HELP.get(),
        EditorsPage::Images => images_t::RESTORE_HELP.get(),
    };
    rows.push(
        Row::button(
            t::RESTORE.get(),
            Action::Editor(page, EditorButton::Restore),
        )
        .with_help(help),
    );
    rows
}

/// The rows of the entry at `index` (clamped), or the "no entries" heading.
pub fn item_rows(page: EditorsPage, list: &[OpenInEntry], index: usize) -> Vec<Row> {
    let Some(sel) = selected(list, index) else {
        return vec![Row::heading(t::HEADING_NO_ENTRIES.get())];
    };
    let entry = &list[sel];
    let (label_help, command_help, test, test_help) = match page {
        EditorsPage::OpenIn => (
            t::LABEL_HELP.get(),
            t::COMMAND_HELP.get(),
            t::TEST.get(),
            t::TEST_HELP.get(),
        ),
        EditorsPage::Images => (
            t::LABEL_HELP.get(),
            images_t::COMMAND_HELP.get(),
            images_t::TEST.get(),
            images_t::TEST_HELP.get(),
        ),
    };
    let mut rows = vec![
        Row::heading(&t::editing_entry(sel + 1, list.len())),
        Row::plain(
            t::LABEL.get(),
            Control::Text(entry.label.clone()),
            page.target(EditorField::Label),
        )
        .with_help(label_help),
        Row::plain(
            t::COMMAND.get(),
            Control::Text(entry.command.clone()),
            page.target(EditorField::Command),
        )
        .with_help(command_help),
    ];
    if page == EditorsPage::OpenIn {
        rows.push(
            Row::plain(
                t::WORKTREE.get(),
                Control::Toggle(entry.can_open_worktree()),
                page.target(EditorField::Worktree),
            )
            .with_help(t::WORKTREE_HELP.get()),
        );
    }
    rows.push(Row::plain(
        t::INSERT_VARIABLE.get(),
        Control::Chips(page.variables().iter().map(|v| v.to_string()).collect()),
        page.target(EditorField::Chips),
    ));
    rows.push(Row::button(test, Action::Editor(page, EditorButton::Test)).with_help(test_help));
    rows
}

/// The master list: one row per entry, the default one starred. `presets` is
/// the Add menu's presets (placeholder first, as the preset builders return
/// them); the menu ends with "Custom".
pub fn list_spec(
    page: EditorsPage,
    list: &[OpenInEntry],
    default: &str,
    presets: &[(String, Option<OpenInEntry>)],
) -> ListSpec {
    let default = page.default_index(list, default);
    let items = list
        .iter()
        .enumerate()
        .map(|(i, e)| ListItem {
            label: e.label.clone(),
            sub: None,
            mark: if i == default {
                Mark::Default
            } else {
                Mark::None
            },
            pristine: e.label == t::NEW_ENTRY_LABEL.get() && e.command.is_empty(),
            ..ListItem::default()
        })
        .collect();
    let mut menu: Vec<String> = presets.iter().skip(1).map(|(l, _)| l.clone()).collect();
    menu.push(t::ADD_CUSTOM.get().to_string());
    ListSpec {
        title: match page {
            EditorsPage::OpenIn => t::LIST_TITLE.get(),
            EditorsPage::Images => images_t::LIST_TITLE.get(),
        }
        .to_string(),
        items,
        add: AddKind::Menu(menu),
        reorder: true,
        ..ListSpec::default()
    }
}

/// What a writer changed. The frontend writes `list` as the whole array
/// ([`EditorsPage::write_array`]), then `default`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorEdit {
    pub list: Vec<OpenInEntry>,
    /// The selection after the edit, when it moved.
    pub selected: Option<usize>,
    /// The default entry's label to write, when it must change (empty: no
    /// default any more).
    pub default: Option<String>,
    /// The row focus goes back to the first selectable one (a removal).
    pub reset_field: bool,
    /// An added custom entry: focus its Command row.
    pub focus_command: bool,
}

impl EditorEdit {
    fn of(list: Vec<OpenInEntry>) -> Self {
        Self {
            list,
            selected: None,
            default: None,
            reset_field: false,
            focus_command: false,
        }
    }
}

/// `base`, `base (2)`, ... not yet used as a label in `list`.
fn unique_label(list: &[OpenInEntry], base: &str) -> String {
    let taken = |c: &str| list.iter().any(|e| e.label == c);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|c| !taken(c))
        .expect("the range is unbounded")
}

/// Appends `entry` (its label made unique) and selects it.
pub fn add(mut list: Vec<OpenInEntry>, mut entry: OpenInEntry) -> EditorEdit {
    entry.label = unique_label(&list, &entry.label);
    list.push(entry);
    let mut edit = EditorEdit::of(list);
    edit.selected = Some(edit.list.len() - 1);
    edit
}

/// Applies a list gesture. `presets` are the Add menu's presets (as the
/// preset builders return them); `default` is the default entry's label.
/// `None`: not a gesture of this page, nothing to write.
pub fn apply_op(
    mut list: Vec<OpenInEntry>,
    default: &str,
    presets: &[(String, Option<OpenInEntry>)],
    op: &ListOp,
) -> Option<EditorEdit> {
    let len = list.len();
    match *op {
        ListOp::Add(Some(pick)) => {
            match presets
                .iter()
                .skip(1)
                .nth(pick)
                .and_then(|(_, e)| e.clone())
            {
                Some(entry) => Some(add(list, entry)),
                None => {
                    let mut edit = add(list, OpenInEntry::new(t::NEW_ENTRY_LABEL.get(), ""));
                    edit.focus_command = true;
                    Some(edit)
                }
            }
        }
        ListOp::Remove(i) if i < len => {
            let removed = list.remove(i);
            let mut edit = EditorEdit::of(list);
            edit.selected = Some(i.min(len.saturating_sub(2)));
            edit.reset_field = true;
            if default == removed.label {
                edit.default = Some(String::new());
            }
            Some(edit)
        }
        ListOp::Move { from, to } if from < len && to < len => {
            let item = list.remove(from);
            list.insert(to, item);
            let mut edit = EditorEdit::of(list);
            edit.selected = Some(to);
            Some(edit)
        }
        _ => None,
    }
}

/// Commits a typed Label or Command of the entry at `index`. `Err(message)`:
/// refused (the message says why, the field keeps its text). `Ok(None)`:
/// nothing to write.
pub fn commit_text(
    page: EditorsPage,
    mut list: Vec<OpenInEntry>,
    index: usize,
    default: &str,
    field: EditorField,
    draft: &str,
) -> Result<Option<EditorEdit>, String> {
    let Some(sel) = selected(&list, index) else {
        return Ok(None);
    };
    let value = draft.trim();
    match field {
        EditorField::Label => {
            if value.is_empty() {
                return Err(t::LABEL_EMPTY.get().into());
            }
            if list
                .iter()
                .enumerate()
                .any(|(i, e)| i != sel && e.label == value)
            {
                return Err(t::label_taken(value));
            }
            if list[sel].label == value {
                return Ok(None);
            }
            let old = std::mem::replace(&mut list[sel].label, value.to_string());
            let mut edit = EditorEdit::of(list);
            if default == old {
                edit.default = Some(value.to_string());
            }
            Ok(Some(edit))
        }
        EditorField::Command => {
            if let Err(err) = page.validate(value) {
                return Err(t::command_invalid(err));
            }
            if list[sel].command == value {
                return Ok(None);
            }
            list[sel].command = value.to_string();
            Ok(Some(EditorEdit::of(list)))
        }
        _ => Ok(None),
    }
}

/// The "Can open a worktree" box of the entry at `index`.
pub fn set_worktree(mut list: Vec<OpenInEntry>, index: usize, value: bool) -> Option<EditorEdit> {
    let sel = selected(&list, index)?;
    list[sel].worktree = Some(value);
    Some(EditorEdit::of(list))
}

/// A variable chip: appended to the command of the entry at `index`.
pub fn insert_variable(
    page: EditorsPage,
    mut list: Vec<OpenInEntry>,
    index: usize,
    chip: usize,
) -> Option<EditorEdit> {
    let sel = selected(&list, index)?;
    let var = page.variables().get(chip)?;
    let command = &mut list[sel].command;
    if !command.is_empty() && !command.ends_with(' ') {
        command.push(' ');
    }
    command.push_str(var);
    Some(EditorEdit::of(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<OpenInEntry> {
        vec![
            OpenInEntry::new("One", "one ${cwd}"),
            OpenInEntry::new("Two", "two"),
        ]
    }

    #[test]
    fn add_makes_the_label_unique_and_selects_it() {
        let edit = add(entries(), OpenInEntry::new("One", "x"));
        assert_eq!(edit.list[2].label, "One (2)");
        assert_eq!(edit.selected, Some(2));
    }

    #[test]
    fn removing_the_default_clears_it_and_a_rename_follows_it() {
        let edit = apply_op(entries(), "Two", &[], &ListOp::Remove(1)).unwrap();
        assert_eq!(edit.default.as_deref(), Some(""));
        assert_eq!((edit.list.len(), edit.selected), (1, Some(0)));
        let edit = commit_text(
            EditorsPage::OpenIn,
            entries(),
            0,
            "One",
            EditorField::Label,
            " Uno ",
        )
        .unwrap()
        .unwrap();
        assert_eq!(edit.default.as_deref(), Some("Uno"));
        assert_eq!(edit.list[0].label, "Uno");
    }

    #[test]
    fn a_taken_or_empty_label_and_a_bad_command_are_refused() {
        let run =
            |field, text: &str| commit_text(EditorsPage::Images, entries(), 0, "", field, text);
        assert_eq!(
            run(EditorField::Label, " "),
            Err(t::LABEL_EMPTY.get().into())
        );
        assert_eq!(run(EditorField::Label, "Two"), Err(t::label_taken("Two")));
        assert!(run(EditorField::Command, "").is_err());
        assert_eq!(run(EditorField::Label, "One"), Ok(None));
    }

    #[test]
    fn a_chip_is_appended_after_a_space_and_the_custom_add_focuses_the_command() {
        let edit = insert_variable(EditorsPage::Images, entries(), 1, 1).unwrap();
        assert_eq!(edit.list[1].command, "two ${dir}");
        assert!(insert_variable(EditorsPage::Images, entries(), 1, 9).is_none());
        let edit = apply_op(entries(), "", &[("p".into(), None)], &ListOp::Add(Some(0))).unwrap();
        assert!(edit.focus_command);
        assert_eq!(edit.list[2].label, t::NEW_ENTRY_LABEL.get());
    }

    #[test]
    fn open_in_has_a_worktree_row_and_images_has_not() {
        let has = |page| {
            item_rows(page, &entries(), 0)
                .iter()
                .any(|r| r.target == Target::Editor(page, EditorField::Worktree))
        };
        assert!(has(EditorsPage::OpenIn));
        assert!(!has(EditorsPage::Images));
        assert_eq!(item_rows(EditorsPage::OpenIn, &[], 0).len(), 1);
    }
}
