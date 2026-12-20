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

    /// crates.io: every shared crate the published package depends on is asked at the release version (the
    /// published manifest keeps only the `version`), so a version bump must touch these lines too. A path
    /// dev-dependency without a version is dropped from the package and needs none.
    #[test]
    fn the_shared_crates_are_asked_at_the_workspace_version() {
        let version = workspace_version("../../Cargo.toml");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let doc: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let mut tables = vec![doc.get("dependencies"), doc.get("build-dependencies")];
        if let Some(targets) = doc.get("target").and_then(|t| t.as_table()) {
            tables.extend(targets.values().map(|t| t.get("dependencies")));
        }
        let mut checked = 0;
        for (name, spec) in tables
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_table())
            .flatten()
        {
            if spec.get("path").is_none() {
                continue;
            }
            let req = spec.get("version").and_then(|v| v.as_str()).unwrap_or("");
            assert_eq!(
                req, version,
                "desktop/crates/gitpoulpi-desktop/Cargo.toml: {name} must carry `version = \"{version}\"` next to its path"
            );
            checked += 1;
        }
        assert!(checked > 0, "no path dependency found");
    }

    /// The files of the repository this crate compiles in have a copy inside the crate (a package cannot read
    /// outside its folder); the original is the one people edit.
    #[test]
    fn the_embedded_copies_match_their_originals() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (original, copy) in [
            ("../../../CHANGELOG.md", "CHANGELOG.md"),
            ("../../THIRD-PARTY-NOTICES.md", "THIRD-PARTY-NOTICES.md"),
        ] {
            let a = std::fs::read(dir.join(original)).unwrap();
            let b = std::fs::read(dir.join(copy)).unwrap();
            assert!(
                a == b,
                "desktop/crates/gitpoulpi-desktop/{copy} differs from {original} (from the crate): copy it again"
            );
        }
    }
}
