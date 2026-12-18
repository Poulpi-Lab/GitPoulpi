//! Small pure helpers shared by the panels.

pub mod bar_fit;
pub mod caret;
pub mod drag_copy;
pub mod flat_input;
pub mod focus_mark;
pub mod grab;
pub mod info_hint;
pub mod md_alerts;
pub mod pane_cache;
pub mod patch;
pub mod path_label;
pub mod render_count;
pub mod select_text;
pub mod side_wheel;
pub mod splitter;
pub mod step_timer;
pub mod tip;
pub mod titled_frame;

#[cfg(test)]
mod tests {
    /// The `[workspace.package]` version of the Cargo manifest at `rel` (from this crate's folder).
    fn workspace_version(rel: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let doc: toml::Table = text
            .parse()
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        doc["workspace"]["package"]["version"]
            .as_str()
            .unwrap_or_else(|| panic!("{}: no workspace.package.version", path.display()))
            .to_string()
    }

    /// The release bump edits the root manifest; the desktop workspace has its own and once stayed on the
    /// old version. The window's version chip, the About box and the update check read this one.
    #[test]
    fn the_desktop_workspace_version_equals_the_root_workspace_version() {
        assert_eq!(
            workspace_version("../../Cargo.toml"),
            workspace_version("../../../Cargo.toml"),
            "desktop/Cargo.toml's [workspace.package] version must equal the root Cargo.toml's"
        );
    }
}
