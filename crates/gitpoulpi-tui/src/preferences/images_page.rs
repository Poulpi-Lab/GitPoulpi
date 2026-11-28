//! The Images page: the viewer settings (a few plain rows, placed by
//! `pages::IMAGES`) and the editor list behind the image view's "Edit in"
//! combobox (`[[ui.image_editors]]`, `ui.image_editor_default`).
//!
//! The editor list is the Open in page's, over the image editors catalog
//! (`gitpoulpi_config::image_editors`): the list on screen is
//! `config.ui.image_editors` when the file has one, else what this machine has
//! installed (found by the background lookup `image_editor::install` starts).
//! The first edit turns that into a real `[[ui.image_editors]]` array and
//! every edit rewrites the whole array. It reuses the Open in page's
//! `OpenInTarget` / `OpenInButton` row kinds under its own `Target` /
//! `PrefAction` variants.

use super::list_editor::{ListOp, ListSpec};
use super::*;
use gitpoulpi_app::settings::lists::editors::{self as shared_editors, EditorEdit, EditorsPage};
use gitpoulpi_config::image_editors::{self, Detected};
use gitpoulpi_config::open_in::{OpenInEntry, Os};
use gitpoulpi_i18n::msg::{
    settings_images as t, settings_open_in as open_in_t, settings_screen as screen,
};
use model::{OpenInButton, OpenInTarget};

/// The variable chips under the Command row.
pub(super) use shared_editors::IMAGE_VARIABLES;

/// The picture the Test button opens: a 4x4 RGBA PNG.
const SAMPLE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x08, 0x06, 0x00, 0x00, 0x00, 0xa9, 0xf1, 0x9e,
    0x7e, 0x00, 0x00, 0x00, 0x29, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x15, 0xc8, 0xa1, 0x01, 0x00,
    0x30, 0x0c, 0xc3, 0xb0, 0x3c, 0x99, 0xff, 0x86, 0xfd, 0x64, 0xe6, 0x02, 0x11, 0x25, 0x79, 0xab,
    0xd0, 0x94, 0xd4, 0x10, 0x5a, 0x2f, 0x30, 0x84, 0xc6, 0xc5, 0x0c, 0xa1, 0xe9, 0x03, 0xf7, 0xd4,
    0x29, 0xe1, 0x93, 0x9e, 0x4c, 0xd9, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42,
    0x60, 0x82,
];

impl PreferencesState {
    /// What the machine has: the page's own (tests), else the shared lookup.
    /// Until it answers only the OS default app is known.
    fn images_detected(&self) -> Option<&Detected> {
        self.image_detected
            .get()
            .or(crate::image_editor::detected_ready())
    }

    /// The background lookup has not answered yet. Starts it (a no-op once
    /// started) when the page is the one being shown.
    pub(super) fn images_detecting(&self) -> bool {
        if self.current_section() != PrefSection::Images {
            return false;
        }
        if self.images_detected().is_none() {
            crate::image_editor::install(&self.config.ui);
        }
        self.images_detected().is_none()
    }

    /// The list the page edits: the saved one, else the computed one.
    pub(super) fn images_list(&self) -> Vec<OpenInEntry> {
        if let Some(list) = &self.config.ui.image_editors {
            return list.clone();
        }
        match self.image_detected.get() {
            Some(found) => image_editors::effective_list(found, Os::current()),
            None => crate::image_editor::effective_entries_ready(&self.config.ui),
        }
    }

    fn images_selected(&self, list: &[OpenInEntry]) -> Option<usize> {
        shared_editors::selected(list, self.image_index)
    }

    /// The Add preset options: a placeholder, then the presets of this OS,
    /// the detected ones first and marked. Entries already listed are left out.
    pub(super) fn images_preset_options(&self) -> Vec<(String, Option<OpenInEntry>)> {
        shared_editors::image_presets(self.images_list(), self.images_detected(), Os::current())
    }

    /// Images > General: the viewer, the default editor, Restore.
    pub(super) fn images_general_fields(&self) -> Vec<Field> {
        self.images_general_fields_for(crate::build_features::IMAGE_VIEW)
    }

    /// The page with or without the viewer rows (`viewer` is whether the
    /// build has `image-view`).
    pub(super) fn images_general_fields_for(&self, viewer: bool) -> Vec<Field> {
        let list = self.images_list();
        let mut fields = self.picked(if viewer {
            pages::IMAGES
        } else {
            pages::IMAGES_EDITORS_ONLY
        });
        fields.extend(
            shared_editors::general_rows(
                EditorsPage::Images,
                &list,
                &self.config.ui.image_editor_default,
            )
            .into_iter()
            .map(Field::from),
        );
        fields
    }

    /// Images > the list tab: the rows of the selected editor.
    pub(super) fn images_item_fields(&self) -> Vec<Field> {
        shared_editors::item_rows(EditorsPage::Images, &self.images_list(), self.image_index)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    /// The master list: one row per editor, the default one starred.
    pub(super) fn images_list_spec(&self) -> ListSpec {
        shared_editors::list_spec(
            EditorsPage::Images,
            &self.images_list(),
            &self.config.ui.image_editor_default,
            &self.images_preset_options(),
        )
    }

    /// Applies one list gesture to the editors.
    pub(super) fn images_op(&mut self, op: ListOp) {
        let presets = self.images_preset_options();
        let edit = shared_editors::apply_op(
            self.images_list(),
            &self.config.ui.image_editor_default,
            &presets,
            &op,
        );
        if let Some(edit) = edit {
            self.images_commit_edit(edit);
        }
    }

    // -- persisting -----------------------------------------------------

    /// Writes `config.ui.image_editors` (the whole array, or the key's
    /// absence) and republishes the live list.
    fn write_image_editors(&mut self) {
        let Some(path) = self.config_file() else {
            self.message = Some(screen::NO_CONFIG_DIR.get().into());
            return;
        };
        match EditorsPage::Images.write_array(&path, self.config.ui.image_editors.as_deref()) {
            Ok(()) => self.message = Some(t::SAVED.get().into()),
            Err(err) => self.message = Some(format!("ui.image_editors: {err}")),
        }
        crate::image_editor::install(&self.config.ui);
    }

    /// Writes what an edit changed: the whole array, then the default.
    fn images_commit_edit(&mut self, edit: EditorEdit) {
        if let Some(selected) = edit.selected {
            self.image_index = selected;
        }
        self.config.ui.image_editors = Some(edit.list);
        self.write_image_editors();
        if let Some(default) = edit.default {
            self.write_global("ui.image_editor_default", &default);
        }
        if edit.reset_field {
            self.field = self.first_selectable();
        }
        if edit.focus_command {
            self.focus_detail_target(|t| matches!(t, Target::ImageEditor(OpenInTarget::Command)));
        }
    }

    /// Commits a typed Label or Command. `false`: refused (the message says
    /// why, the field keeps its text).
    pub(super) fn images_commit_text(&mut self, target: OpenInTarget, draft: &str) -> bool {
        match shared_editors::commit_text(
            EditorsPage::Images,
            self.images_list(),
            self.image_index,
            &self.config.ui.image_editor_default,
            target,
            draft,
        ) {
            Ok(edit) => {
                if let Some(edit) = edit {
                    self.images_commit_edit(edit);
                }
                true
            }
            Err(message) => {
                self.message = Some(message);
                false
            }
        }
    }

    /// A variable chip: appended to the selected editor's command.
    pub(super) fn images_insert_variable(&mut self, chip: usize) {
        let edit = shared_editors::insert_variable(
            EditorsPage::Images,
            self.images_list(),
            self.image_index,
            chip,
        );
        if let Some(edit) = edit {
            self.images_commit_edit(edit);
        }
    }

    pub(super) fn images_button(&mut self, button: OpenInButton) {
        let list = self.images_list();
        let sel = self.images_selected(&list);
        match (button, sel) {
            (OpenInButton::Restore, _) => {
                self.config.ui.image_editors = None;
                self.image_index = 0;
                self.write_image_editors();
                if !self.config.ui.image_editor_default.is_empty() {
                    self.write_global("ui.image_editor_default", "");
                }
            }
            (OpenInButton::Test, Some(i)) => {
                let label = list[i].label.clone();
                crate::image_editor::install(&self.config.ui);
                let sample = crate::image_editor::materialise(
                    SAMPLE_PNG,
                    "settings-test",
                    "gitpoulpi-sample.png",
                );
                self.message = Some(match sample {
                    Ok(path) => match crate::image_editor::run(i, &path) {
                        Ok(_) => t::tested(&label),
                        Err(err) => crate::activity_log::report_problem_clear(
                            crate::activity_log::ProblemSource::Tool,
                            &open_in_t::test_failed(&label, err),
                        ),
                    },
                    Err(err) => crate::activity_log::report_problem_clear(
                        crate::activity_log::ProblemSource::Tool,
                        &open_in_t::test_failed(&label, err),
                    ),
                });
            }
            _ => {}
        }
    }
}
