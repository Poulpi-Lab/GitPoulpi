//! The "Edit in" image editors: the runner behind the image view's
//! "Edit in" combobox, the palette entries and the context menus.
//!
//! The list comes from `ui.image_editors` (see
//! `gitpoulpi_config::image_editors`); while that key is absent it is what the
//! machine has installed, found by a background lookup started by [`install`]
//! that reuses the `PATH` listing "Open in" uses. Nothing here waits for it:
//! until it is done the list holds only the OS default app.
//!
//! Neither showing an image nor launching an editor changes the repository, so
//! there is no journal entry and the Undo button is unaffected. An image that
//! is not the working-tree file is handed over as a read-only temp copy
//! ([`materialise`]), so an editor can not write into the repository.
//!
//! The image view's "Edit in" header combobox (`image_view::edit_in`), the
//! palette and the context menus call [`entries`], [`default_index`] and
//! [`run`].
// Without the `image-view` feature the header, the palette and the menus are
// stubs and nothing asks for the list.
#![cfg_attr(not(feature = "image-view"), allow(dead_code))]

use std::path::Path;
use std::sync::Mutex;

use gitpoulpi_config::image_editors::{self, Detected};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_config::os_apps;
use gitpoulpi_config::{OpenInEntry, UiConfig};

use crate::tab_dir::{self, Warmable};

#[derive(Debug, Clone, Default)]
struct State {
    /// `ui.image_editors` when the file has it; `None` = computed.
    explicit: Option<Vec<OpenInEntry>>,
    default_label: String,
}

static STATE: Mutex<State> = Mutex::new(State {
    explicit: None,
    default_label: String::new(),
});
static DETECTED: Warmable<Detected> = Warmable::new();

fn detect_machine() -> Detected {
    let lookup = crate::repo_menu::path_lookup();
    image_editors::detect(&|k| std::env::var(k).ok(), Os::current(), &lookup, &|p| {
        Path::new(p).exists()
    })
}

/// Publishes the live settings and starts the background detection (no-op once
/// started). Never blocks.
pub(crate) fn install(ui: &UiConfig) {
    DETECTED.warm(detect_machine);
    let state = State {
        explicit: ui.image_editors.clone(),
        default_label: ui.image_editor_default.clone(),
    };
    if let Ok(mut s) = STATE.lock() {
        *s = state;
    }
}

fn state() -> State {
    STATE
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

/// What is known while the lookup runs: the OS default app, always there.
fn default_app_only(os: Os) -> Detected {
    let ids = image_editors::presets_for(os)
        .into_iter()
        .filter(|p| p.id.starts_with("default-"))
        .map(|p| p.id)
        .collect();
    Detected { ids }
}

fn computed(os: Os, detected: Option<&Detected>) -> Vec<OpenInEntry> {
    match detected {
        Some(d) => image_editors::effective_list(d, os),
        None => image_editors::effective_list(&default_app_only(os), os),
    }
}

/// The detection result, if the background lookup has finished. The Settings
/// page asks this one, so it never waits on the input thread.
pub(crate) fn detected_ready() -> Option<&'static Detected> {
    DETECTED.get()
}

/// The effective list for `ui` without waiting for detection.
pub(crate) fn effective_entries_ready(ui: &UiConfig) -> Vec<OpenInEntry> {
    match &ui.image_editors {
        Some(list) => list.clone(),
        None => computed(Os::current(), detected_ready()),
    }
}

fn current_entries() -> Vec<OpenInEntry> {
    match state().explicit {
        Some(list) => list,
        None => computed(Os::current(), detected_ready()),
    }
}

/// The editors for the file called `name`: the configured or detected ones,
/// then the applications the OS registers for its type that are not already in
/// the list (`open_with`, found in the background; none until it is done).
/// An empty `name` is "no file": the list alone.
fn current_entries_for(name: &str) -> Vec<OpenInEntry> {
    let own = current_entries();
    if name.is_empty() {
        return own;
    }
    let apps = crate::open_with::ready_apps(name);
    os_apps::merge_after(&own, &apps)
}

/// The labels of the editors, in order.
#[cfg(test)]
pub(crate) fn entries() -> Vec<String> {
    entries_for("")
}

/// [`entries`] for the file called `name`, OS applications included.
pub(crate) fn entries_for(name: &str) -> Vec<String> {
    current_entries_for(name)
        .into_iter()
        .map(|e| e.label)
        .collect()
}

/// The index of the default editor (`ui.image_editor_default`, else the first).
#[cfg(test)]
pub(crate) fn default_index() -> usize {
    default_index_for("")
}

/// [`default_index`] for the file called `name`; the OS applications come
/// after the configured ones, so the index of a configured default is stable.
pub(crate) fn default_index_for(name: &str) -> usize {
    image_editors::default_index(&current_entries_for(name), &state().default_label)
}

// ------------------------------------------------------------------ the runner
// The launch and the temp copies are shared with every frontend
// (`gitpoulpi_link::image_editor`); this window adds its list and its starter.

pub(crate) use gitpoulpi_link::image_editor::{clean_temp, materialise};

/// Runs editor `index` on `file` (absolute): the status line's answer at once
/// ("Opening in <label>..."). Errors known before spawning come back as `Err`;
/// an editor that fails within 1.5 s reports through
/// `external_tools::take_late_errors`. Never waits.
pub(crate) fn run(index: usize, file: &Path) -> Result<String, String> {
    run_list(&current_entries_for(&file_name_of(file)), index, file)
}

fn file_name_of(file: &Path) -> String {
    file.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Runs entry `index` of `entries` on `file` (the same launch as [`run`]; the
/// binary view's "Open in" list goes through it).
pub(crate) fn run_list(
    entries: &[OpenInEntry],
    index: usize,
    file: &Path,
) -> Result<String, String> {
    // The facts are read from the `.git` files (microseconds, no git call);
    // a temp copy is in no repository and gets empty ones.
    gitpoulpi_link::image_editor::run(
        entries,
        index,
        file,
        &tab_dir::repo_info,
        crate::external_tools::report_late_error,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The editor statics are process-wide: tests that publish them take turns.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn turn() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ui_with(list: Option<Vec<OpenInEntry>>, default: &str) -> UiConfig {
        UiConfig {
            image_editors: list,
            image_editor_default: default.to_string(),
            ..UiConfig::default()
        }
    }

    fn gimp() -> Vec<OpenInEntry> {
        vec![
            OpenInEntry::new("GIMP", "gimp ${file}"),
            OpenInEntry::new("Tool", "tool --dir ${dir} --name ${name} ${file}"),
        ]
    }

    #[test]
    fn an_explicit_list_is_the_list_and_the_default_label_picks_the_index() {
        let _turn = turn();
        install(&ui_with(Some(gimp()), "Tool"));
        assert_eq!(entries(), vec!["GIMP", "Tool"]);
        assert_eq!(default_index(), 1);
        install(&ui_with(Some(gimp()), "gone"));
        assert_eq!(default_index(), 0, "a stale label falls back quietly");
        install(&ui_with(Some(vec![]), ""));
        assert!(
            entries().is_empty(),
            "Some(vec![]) is a deliberately empty list"
        );
    }

    #[test]
    fn an_absent_list_is_computed_and_never_empty_while_detection_runs() {
        let _turn = turn();
        install(&ui_with(None, ""));
        let list = entries();
        assert!(!list.is_empty(), "at least the OS default app");
        assert!(list.iter().any(|l| l == "Default app"));
        // The Settings view of it agrees on the explicit/computed split.
        assert_eq!(effective_entries_ready(&ui_with(Some(gimp()), "")), gimp());
        assert!(!effective_entries_ready(&ui_with(None, "")).is_empty());
    }

    #[test]
    fn the_os_apps_of_the_type_follow_the_configured_ones_without_duplicates() {
        let _turn = turn();
        crate::open_with::tests::install_fake();
        crate::open_with::tests::wait_ready("p.fakepng");
        // The user's own list wins: their `gimp` hides the OS's GIMP.
        install(&ui_with(Some(gimp()), "Tool"));
        assert_eq!(entries_for("p.fakepng"), vec!["GIMP", "Tool", "Fake Krita"]);
        assert_eq!(entries_for("p.other"), vec!["GIMP", "Tool"]);
        assert_eq!(entries_for(""), vec!["GIMP", "Tool"]);
        assert_eq!(default_index_for("p.fakepng"), 1, "the configured default");
        // An explicit empty list still gets the OS's apps for a file.
        install(&ui_with(Some(vec![]), ""));
        assert_eq!(
            entries_for("p.fakepng"),
            vec!["GNU Image Manipulation Program", "Fake Krita"]
        );
        assert!(entries_for("").is_empty());
    }

    #[test]
    fn the_until_detected_list_is_the_default_app_of_this_os() {
        for os in [Os::Linux, Os::Windows, Os::Macos] {
            let list = computed(os, None);
            assert_eq!(list.len(), 1, "{os:?}");
            assert_eq!(list[0].label, "Default app");
        }
    }
}
