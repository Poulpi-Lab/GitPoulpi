//! The workspace switcher as plain data: what the tab bar's chip says and
//! the rows of its dropdown ("No workspace", every workspace, "Manage
//! workspaces..."), and what a picked row asks for.
//!
//! A frontend keeps the entries and the active id (re-read after anything
//! that changed `workspaces.toml` or the active workspace) and draws these.

use gitpoulpi_i18n::msg::workspaces as m;

/// One workspace as the switcher lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitcherEntry {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
}

/// What a pick in the dropdown asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Move the window to this workspace (`None` = no workspace).
    Switch(Option<String>),
    /// "Manage workspaces...": the Home tab's Workspaces page.
    Manage,
}

/// The value of the "No workspace" row.
pub const NONE_VALUE: &str = "";
/// The value of the "Manage workspaces..." row.
pub const MANAGE_VALUE: &str = "\u{1}manage";

/// One row of the dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitcherRow {
    pub label: String,
    /// Opaque: give it to [`pick_of`] when the row is chosen.
    pub value: String,
    /// The workspace's color name (the swatch); `None` for the two fixed rows.
    pub color: Option<String>,
    /// A workspace row (it carries a swatch, even without a color name).
    pub workspace: bool,
}

/// The rows: "No workspace", the workspaces in file order, "Manage
/// workspaces...".
pub fn rows(entries: &[SwitcherEntry]) -> Vec<SwitcherRow> {
    let fixed = |label: String, value: &str| SwitcherRow {
        label,
        value: value.to_string(),
        color: None,
        workspace: false,
    };
    let mut out = vec![fixed(m::COMBO_NONE.get().to_string(), NONE_VALUE)];
    out.extend(entries.iter().map(|e| SwitcherRow {
        label: e.name.clone(),
        value: e.id.clone(),
        color: e.color.clone(),
        workspace: true,
    }));
    out.push(fixed(m::COMBO_MANAGE.get().to_string(), MANAGE_VALUE));
    out
}

/// What choosing the row with `value` asks for.
pub fn pick_of(value: &str) -> Pick {
    match value {
        MANAGE_VALUE => Pick::Manage,
        NONE_VALUE => Pick::Switch(None),
        id => Pick::Switch(Some(id.to_string())),
    }
}

/// Worth drawing: a workspace exists or one is active. With none it would be
/// a permanent "No workspace" that can only lead to the Home page.
pub fn visible(entries: &[SwitcherEntry], active: Option<&str>) -> bool {
    !entries.is_empty() || active.is_some()
}

/// What the chip shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipLook {
    /// The workspace's color name, when it has one.
    pub color: Option<String>,
    /// The workspace's name, or "No workspace".
    pub label: String,
    /// No workspace is active: the label is dimmed.
    pub none: bool,
}

/// The chip, or `None` when it is not worth drawing ([`visible`]).
pub fn look(entries: &[SwitcherEntry], active: Option<&str>) -> Option<ChipLook> {
    if !visible(entries, active) {
        return None;
    }
    Some(
        match entries.iter().find(|e| Some(e.id.as_str()) == active) {
            Some(e) => ChipLook {
                color: e.color.clone(),
                label: e.name.clone(),
                none: false,
            },
            None => ChipLook {
                color: None,
                label: m::CHIP_NONE.get().to_string(),
                none: true,
            },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, color: Option<&str>) -> SwitcherEntry {
        SwitcherEntry {
            id: id.into(),
            name: name.into(),
            color: color.map(str::to_string),
        }
    }

    #[test]
    fn the_chip_is_hidden_until_a_workspace_exists_then_names_the_active_one() {
        assert_eq!(look(&[], None), None);
        let all = [entry("acme", "Acme", Some("green"))];
        let none = look(&all, None).unwrap();
        assert!(none.none && none.label == "No workspace" && none.color.is_none());
        let on = look(&all, Some("acme")).unwrap();
        assert!(!on.none);
        assert_eq!(on.label, "Acme");
        assert_eq!(on.color.as_deref(), Some("green"));
        // Active but gone from the file: still drawn, as "No workspace".
        assert!(look(&[], Some("gone")).unwrap().none);
    }

    #[test]
    fn the_rows_are_none_the_workspaces_and_manage_and_a_pick_maps_back() {
        let all = [
            entry("acme", "Acme", None),
            entry("home", "Home lab", Some("blue")),
        ];
        let rows = rows(&all);
        assert_eq!(rows.len(), 4);
        assert!(!rows[0].workspace && !rows[3].workspace);
        assert_eq!(rows[2].label, "Home lab");
        assert_eq!(rows[2].color.as_deref(), Some("blue"));
        assert_eq!(pick_of(&rows[0].value), Pick::Switch(None));
        assert_eq!(pick_of(&rows[2].value), Pick::Switch(Some("home".into())));
        assert_eq!(pick_of(&rows[3].value), Pick::Manage);
    }
}
