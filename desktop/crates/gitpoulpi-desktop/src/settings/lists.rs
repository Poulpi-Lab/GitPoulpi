//! The master-detail pages: Profiles, Open in and the Images editors. What the list shows, the rows
//! beside it and the whole-array writes, over the shared `gitpoulpi_app::settings::lists`. Pure (a
//! configuration in, rows and what to write out), so the rules are tested without a window.

use std::path::Path;
use std::sync::OnceLock;

use gitpoulpi_app::settings::lists::editors::{self, EditorEdit, EditorField, EditorsPage};
use gitpoulpi_app::settings::lists::profiles::{self, ProfileSlot};
use gitpoulpi_app::settings::lists::{ListOp, ListSpec};
use gitpoulpi_app::settings::{Page, Row, Target};
use gitpoulpi_config::open_in::{self, OpenInEntry, Os};
use gitpoulpi_config::{image_editors, Config};

/// The pages that are a list with the selected item's rows beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    Profiles,
    OpenIn,
    Images,
    /// The branching workflow of the repository (a draft kept by the view, `workflow_page`).
    Workflow,
    /// The named action sequences (`sequences_page`).
    Sequences,
    /// The AI profiles (`ai_page`).
    Ai,
}

impl ListKind {
    pub fn of(page: Page) -> Option<Self> {
        match page {
            Page::Profiles => Some(Self::Profiles),
            Page::OpenIn => Some(Self::OpenIn),
            Page::Images => Some(Self::Images),
            Page::Workflow => Some(Self::Workflow),
            Page::Sequences => Some(Self::Sequences),
            Page::Ai => Some(Self::Ai),
            _ => None,
        }
    }

    pub fn page(self) -> Page {
        match self {
            Self::Profiles => Page::Profiles,
            Self::OpenIn => Page::OpenIn,
            Self::Images => Page::Images,
            Self::Workflow => Page::Workflow,
            Self::Sequences => Page::Sequences,
            Self::Ai => Page::Ai,
        }
    }

    pub fn editors(self) -> Option<EditorsPage> {
        match self {
            Self::OpenIn => Some(EditorsPage::OpenIn),
            Self::Images => Some(EditorsPage::Images),
            _ => None,
        }
    }

    /// A page whose list and rows come from state the view keeps (a draft, a selection) and that
    /// writes through its own module, not through `build` and `apply_op` of this file.
    pub fn is_state_page(self) -> bool {
        matches!(self, Self::Workflow | Self::Sequences | Self::Ai)
    }
}

/// The master list of a page with the selection and what its Add menu offers.
#[derive(Debug, Clone, PartialEq)]
pub struct ListPane {
    pub kind: ListKind,
    pub spec: ListSpec,
    /// The selected item (clamped to the list).
    pub selected: usize,
    /// The Add menu's presets as the shared builders return them (placeholder first); empty for a
    /// plain Add.
    pub presets: Vec<(String, Option<OpenInEntry>)>,
}

/// A page built from the configuration: its page-level rows, the list and the selected item's rows.
pub struct Built {
    pub general: Vec<Row>,
    pub pane: ListPane,
    pub detail: Vec<Row>,
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let f = dir.join(program);
            f.is_file() || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
        })
    })
}

fn open_in_detected() -> &'static open_in::Detected {
    static DETECTED: OnceLock<open_in::Detected> = OnceLock::new();
    DETECTED.get_or_init(|| open_in::detect(&|k| std::env::var(k).ok(), Os::current(), &on_path))
}

fn image_detected() -> &'static image_editors::Detected {
    static DETECTED: OnceLock<image_editors::Detected> = OnceLock::new();
    DETECTED.get_or_init(|| {
        image_editors::detect(&|k| std::env::var(k).ok(), Os::current(), &on_path, &|p| {
            Path::new(p).exists()
        })
    })
}

/// The entries the page edits: the saved array, else the computed list the app shows while the key is
/// absent. The first edit turns it into a real array.
pub fn editor_list(page: EditorsPage, config: &Config) -> Vec<OpenInEntry> {
    match page {
        EditorsPage::OpenIn => config
            .ui
            .open_in
            .clone()
            .unwrap_or_else(|| open_in::effective_list(None, open_in_detected(), Os::current())),
        EditorsPage::Images => config
            .ui
            .image_editors
            .clone()
            .unwrap_or_else(|| image_editors::effective_list(image_detected(), Os::current())),
    }
}

/// The default entry's label of an editor list.
pub fn editor_default(page: EditorsPage, config: &Config) -> String {
    match page {
        EditorsPage::OpenIn => config.ui.open_in_default.clone(),
        EditorsPage::Images => config.ui.image_editor_default.clone(),
    }
}

fn presets(page: EditorsPage, list: &[OpenInEntry]) -> Vec<(String, Option<OpenInEntry>)> {
    match page {
        EditorsPage::OpenIn => {
            editors::open_in_presets(list.to_vec(), open_in_detected(), false, Os::current())
        }
        EditorsPage::Images => {
            editors::image_presets(list.to_vec(), Some(image_detected()), Os::current())
        }
    }
}

/// Builds the page `kind` with item `selected` selected.
pub fn build(kind: ListKind, config: &Config, selected: usize) -> Built {
    match kind.editors() {
        None if kind.is_state_page() => Built {
            general: Vec::new(),
            pane: ListPane {
                kind,
                spec: ListSpec::default(),
                selected: 0,
                presets: Vec::new(),
            },
            detail: Vec::new(),
        },
        None => {
            let list = &config.profiles;
            let at = selected.min(list.len().saturating_sub(1));
            let active = &config.general.active_profile;
            Built {
                general: profiles::general_rows(list, active),
                pane: ListPane {
                    kind,
                    spec: profiles::list_spec(list, active),
                    selected: at,
                    presets: Vec::new(),
                },
                detail: profiles::detail_rows(list, at),
            }
        }
        Some(page) => {
            let list = editor_list(page, config);
            let default = editor_default(page, config);
            let at = editors::selected(&list, selected).unwrap_or(0);
            let presets = presets(page, &list);
            Built {
                general: editors::general_rows(page, &list, &default),
                pane: ListPane {
                    kind,
                    spec: editors::list_spec(page, &list, &default, &presets),
                    selected: at,
                    presets,
                },
                detail: editors::item_rows(page, &list, at),
            }
        }
    }
}

/// What a list gesture wants written, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The selection after it.
    pub selected: usize,
    /// The whole array to write.
    pub write: ArrayWrite,
    /// Then these single keys (`general.active_profile`, the default entry).
    pub keys: Vec<(String, String)>,
}

/// An array of `config.toml` to write whole.
#[derive(Debug, Clone, PartialEq)]
pub enum ArrayWrite {
    Profiles(Vec<gitpoulpi_config::Profile>),
    Editors(EditorsPage, Option<Vec<OpenInEntry>>),
}

impl ArrayWrite {
    /// Writes the array to the config file at `path`.
    pub fn run(&self, path: &Path) -> gitpoulpi_config::Result<()> {
        match self {
            Self::Profiles(list) => gitpoulpi_config::set_list_in_file(path, "profiles", list),
            Self::Editors(page, list) => page.write_array(path, list.as_deref()),
        }
    }
}

fn of_editors(page: EditorsPage, edit: EditorEdit, current: usize) -> Outcome {
    let mut keys = Vec::new();
    if let Some(default) = edit.default {
        keys.push((page.default_key().to_string(), default));
    }
    Outcome {
        selected: edit.selected.unwrap_or(current),
        write: ArrayWrite::Editors(page, Some(edit.list)),
        keys,
    }
}

/// Applies a list gesture. `None`: nothing changes.
pub fn apply_op(kind: ListKind, config: &Config, pane: &ListPane, op: &ListOp) -> Option<Outcome> {
    match kind.editors() {
        None if kind.is_state_page() => None,
        None => {
            let mut list = config.profiles.clone();
            let edit = profiles::apply_op(&mut list, &config.general.active_profile, op)?;
            Some(Outcome {
                selected: edit.selected,
                write: ArrayWrite::Profiles(list),
                keys: edit
                    .clear_active
                    .then(|| ("general.active_profile".to_string(), String::new()))
                    .into_iter()
                    .collect(),
            })
        }
        Some(page) => {
            let list = editor_list(page, config);
            let edit = editors::apply_op(list, &editor_default(page, config), &pane.presets, op)?;
            Some(of_editors(page, edit, pane.selected))
        }
    }
}

/// A typed text of the selected item's rows. `Err` is why it was refused; `Ok(None)` nothing changed.
pub fn commit_text(
    config: &Config,
    target: Target,
    selected: usize,
    draft: &str,
) -> Result<Option<Outcome>, String> {
    match target {
        Target::Profile(i, slot) => {
            let mut list = config.profiles.clone();
            if !profiles::set_slot(&mut list, i, slot, draft) || list == config.profiles {
                return Ok(None);
            }
            Ok(Some(Outcome {
                selected: i,
                write: ArrayWrite::Profiles(list),
                keys: Vec::new(),
            }))
        }
        Target::Editor(page, field @ (EditorField::Label | EditorField::Command)) => {
            let edit = editors::commit_text(
                page,
                editor_list(page, config),
                selected,
                &editor_default(page, config),
                field,
                draft,
            )?;
            Ok(edit.map(|e| of_editors(page, e, selected)))
        }
        _ => Ok(None),
    }
}

/// The "Can open a worktree" box.
pub fn set_worktree(config: &Config, selected: usize, value: bool) -> Option<Outcome> {
    let edit = editors::set_worktree(editor_list(EditorsPage::OpenIn, config), selected, value)?;
    Some(of_editors(EditorsPage::OpenIn, edit, selected))
}

/// A variable chip appended to the command.
pub fn insert_variable(
    page: EditorsPage,
    config: &Config,
    selected: usize,
    chip: usize,
) -> Option<Outcome> {
    let edit = editors::insert_variable(page, editor_list(page, config), selected, chip)?;
    Some(of_editors(page, edit, selected))
}

/// "Restore the detected list": the array's absence, and no default.
pub fn restore(page: EditorsPage) -> Outcome {
    Outcome {
        selected: 0,
        write: ArrayWrite::Editors(page, None),
        keys: vec![(page.default_key().to_string(), String::new())],
    }
}

/// Whether profile text rows hold a slot of `slot` kind (the id row is the key of the item).
pub fn is_profile_id(slot: ProfileSlot) -> bool {
    slot == ProfileSlot::Id
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::Profile;

    fn config() -> Config {
        let mut c = Config {
            profiles: vec![Profile::new("a", "A"), Profile::new("b", "B")],
            ..Config::default()
        };
        c.general.active_profile = "b".into();
        c
    }

    #[test]
    fn the_profiles_page_lists_the_profiles_and_the_selected_ones_rows() {
        let built = build(ListKind::Profiles, &config(), 1);
        assert_eq!(built.pane.spec.items.len(), 2);
        assert_eq!(built.pane.selected, 1);
        assert!(built
            .detail
            .iter()
            .any(|r| r.target == Target::Profile(1, ProfileSlot::Name)));
        // A selection past the end is clamped.
        assert_eq!(build(ListKind::Profiles, &config(), 9).pane.selected, 1);
    }

    #[test]
    fn a_move_and_a_removal_say_what_to_write() {
        let c = config();
        let pane = build(ListKind::Profiles, &c, 0).pane;
        let out = apply_op(
            ListKind::Profiles,
            &c,
            &pane,
            &ListOp::Move { from: 0, to: 1 },
        )
        .unwrap();
        match &out.write {
            ArrayWrite::Profiles(list) => assert_eq!(list[1].id, "a"),
            other => panic!("{other:?}"),
        }
        assert_eq!(out.selected, 1);
        let out = apply_op(ListKind::Profiles, &c, &pane, &ListOp::Remove(1)).unwrap();
        assert_eq!(
            out.keys,
            vec![("general.active_profile".to_string(), String::new())]
        );
    }

    #[test]
    fn a_typed_profile_text_changes_only_that_profile() {
        let c = config();
        let out = commit_text(&c, Target::Profile(0, ProfileSlot::Name), 0, " Work ")
            .unwrap()
            .unwrap();
        match out.write {
            ArrayWrite::Profiles(list) => {
                assert_eq!(
                    (list[0].name.as_str(), list[1].name.as_str()),
                    ("Work", "B")
                )
            }
            other => panic!("{other:?}"),
        }
        // The same text again writes nothing.
        assert!(
            commit_text(&c, Target::Profile(0, ProfileSlot::Name), 0, "A")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn an_editor_list_edit_turns_the_computed_list_into_an_array() {
        let mut c = Config::default();
        c.ui.open_in = Some(vec![
            OpenInEntry::new("One", "one ${cwd}"),
            OpenInEntry::new("Two", "two"),
        ]);
        let pane = build(ListKind::OpenIn, &c, 0).pane;
        let out = apply_op(ListKind::OpenIn, &c, &pane, &ListOp::Remove(0)).unwrap();
        match out.write {
            ArrayWrite::Editors(EditorsPage::OpenIn, Some(list)) => assert_eq!(list.len(), 1),
            other => panic!("{other:?}"),
        }
        assert!(commit_text(
            &c,
            Target::Editor(EditorsPage::OpenIn, EditorField::Label),
            0,
            "Two"
        )
        .is_err());
        let r = restore(EditorsPage::Images);
        assert_eq!(r.write, ArrayWrite::Editors(EditorsPage::Images, None));
    }
}
