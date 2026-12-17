//! The Limits row of the AI page: the conflict size limit, its warning while
//! very large, and where "Open setting" of the "too large" dialog lands.

use super::*;

fn global_state(dir: &Path) -> PreferencesState {
    let mut state = state(dir);
    state.config.ai.enabled = true;
    state
}

const LABEL: &str = "Largest conflict to send (bytes)";

#[test]
fn the_limit_row_shows_todays_value_and_writes_config_toml() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = global_state(dir.path());
    let fields = state.fields();
    let row = fields.iter().find(|f| f.label == LABEL).expect("the row");
    assert!(matches!(row.control, Control::Number { value: 40_000, .. }));
    assert!(row.warning.is_none());

    select_in(&mut state, "Limits", LABEL);
    state.activate();
    for _ in 0..6 {
        state.on_key(key(KeyCode::Backspace));
    }
    type_text(&mut state, "90000");
    state.on_key(key(KeyCode::Enter));
    assert!(
        file(dir.path()).contains("conflict_bytes = 90000"),
        "{}",
        file(dir.path())
    );
    assert_eq!(state.config.ai.limits.conflict_bytes, 90_000);
}

#[test]
fn a_very_large_limit_is_flagged_in_red() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = global_state(dir.path());
    state.config.ai.limits.conflict_bytes = 5_000_000;
    let fields = state.fields();
    let row = fields.iter().find(|f| f.label == LABEL).expect("the row");
    assert!(
        row.warning
            .as_deref()
            .is_some_and(|w| w.contains("fails at the provider")),
        "{:?}",
        row.warning
    );
}

#[test]
fn open_setting_lands_on_the_limit_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = global_state(dir.path());
    state.focus = PrefFocus::Sections;
    state.field = 0;
    state
        .show_page(None, Some(crate::guide_dialog::CONFLICT_LIMIT_KEY))
        .expect("the key has a row");
    assert_eq!(
        PrefSection::ALL[state.section],
        PrefSection::Ai,
        "the AI page"
    );
    assert_eq!(state.fields()[state.field].label, LABEL);
}

/// One row per cap, in the order of `AiLimits::KEYS`, each with today's value.
#[test]
fn every_cap_has_a_row_with_todays_default() {
    let dir = tempfile::tempdir().unwrap();
    let state = global_state(dir.path());
    let fields = state.fields();
    let labels = [
        ("Largest conflict to send (bytes)", 40_000),
        ("Largest diff to send (bytes)", 200_000),
        ("Largest file diff in a review (bytes)", 200_000),
        ("Largest review description (bytes)", 200_000),
        (
            "Largest list of existing comments in a review (bytes)",
            200_000,
        ),
        ("Largest context file in a review (bytes)", 200_000),
        ("Largest context in a review, all files (bytes)", 200_000),
        ("Largest conversation to send for a reply (bytes)", 49_152),
        ("Largest repository file for a reply (bytes)", 8_192),
        ("Largest repository map for a reply (bytes)", 6_144),
        ("Most search hits per term for a reply", 20),
        ("Most search terms for a reply", 8),
    ];
    let heading = fields
        .iter()
        .position(|f| f.label == "Limits")
        .expect("the heading");
    for (i, (label, value)) in labels.iter().enumerate() {
        // The note about the checkboxes sits between the heading and the rows.
        let row = &fields[heading + 2 + i];
        assert_eq!(row.label, *label);
        assert!(
            matches!(row.control, Control::Number { value: v, .. } if v == *value),
            "{label}: {:?}",
            row.control
        );
        assert!(row.warning.is_none(), "{label}");
    }
}

/// "Open setting" of the truncation dialog names the key of the first limit
/// listed: every key lands on its own row.
#[test]
fn open_setting_lands_on_every_limit_row() {
    for key in gitpoulpi_config::AiLimits::KEYS {
        let dir = tempfile::tempdir().unwrap();
        let mut state = global_state(dir.path());
        state.focus = PrefFocus::Sections;
        state.field = 0;
        state
            .show_page(None, Some(key))
            .unwrap_or_else(|_| panic!("{key} has a row"));
        let row = &state.fields()[state.field];
        let index = gitpoulpi_config::AiLimits::KEYS
            .iter()
            .position(|k| *k == key)
            .unwrap();
        // The row after the heading and its note, `index` further down.
        let fields = state.fields();
        let heading = fields.iter().position(|f| f.label == "Limits").unwrap();
        assert_eq!(
            row.label,
            fields[heading + 2 + index].label,
            "{key} lands on its own row"
        );
    }
}

/// Editing a cap writes `config.toml`; a very large one is flagged red.
#[test]
fn a_cap_is_written_to_config_toml_and_a_huge_one_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = global_state(dir.path());
    select_in(&mut state, "Limits", "Largest diff to send (bytes)");
    state.activate();
    for _ in 0..6 {
        state.on_key(key(KeyCode::Backspace));
    }
    type_text(&mut state, "90000");
    state.on_key(key(KeyCode::Enter));
    assert!(
        file(dir.path()).contains("diff_bytes = 90000"),
        "{}",
        file(dir.path())
    );
    assert_eq!(state.config.ai.limits.diff_bytes, 90_000);
    state.config.ai.limits.review_context_bytes = 5_000_000;
    let fields = state.fields();
    let row = fields
        .iter()
        .find(|f| f.label == "Largest context in a review, all files (bytes)")
        .unwrap();
    assert!(row.warning.is_some());
}

const DIFF: &str = "Largest diff to send (bytes)";

fn select_diff(dir: &Path) -> PreferencesState {
    let mut state = global_state(dir);
    select_in(&mut state, "Limits", DIFF);
    state
}

/// Every cap has its checkbox, ticked by default, writing its own key.
#[test]
fn every_cap_has_a_checkbox_ticked_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let state = global_state(dir.path());
    let fields = state.fields();
    let heading = fields.iter().position(|f| f.label == "Limits").unwrap();
    for (i, switch) in gitpoulpi_config::AiLimits::ENABLED_KEYS.iter().enumerate() {
        let row = &fields[heading + 2 + i];
        let sw = row.control.number_switch().expect("a checkbox");
        assert!(sw.on, "{switch}");
        assert_eq!(sw.key, *switch);
    }
    let screen = draw(&mut select_diff(dir.path()), 120, 60);
    let line = screen.lines().find(|l| l.contains(DIFF)).unwrap();
    assert!(
        line.contains("[x]  200000"),
        "the box after the checkbox: {line}"
    );
}

/// Space unticks the checkbox: the switch key is written, the number is kept,
/// Enter no longer opens the box; Space again ticks it and Enter types.
#[test]
fn space_toggles_the_checkbox_and_keeps_the_number() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = select_diff(dir.path());
    state.on_key(key(KeyCode::Char(' ')));
    assert!(state.edit.is_none(), "Space does not open the number");
    assert!(!state.config.ai.limits.diff_bytes_enabled);
    assert_eq!(state.config.ai.limits.diff_bytes, 200_000, "number kept");
    let stored = file(dir.path());
    assert!(stored.contains("diff_bytes_enabled = false"), "{stored}");
    let row = state.fields()[state.field].control.clone();
    assert!(row.number_is_off());
    assert!(matches!(row, Control::Number { value: 200_000, .. }));
    // Greyed: Enter does not type in it.
    state.on_key(key(KeyCode::Enter));
    assert!(state.edit.is_none(), "an off box is not typed in");
    let screen = draw(&mut state, 120, 60);
    let line = screen.lines().find(|l| l.contains(DIFF)).unwrap();
    assert!(line.contains("[ ]  200000"), "{line}");
    // Back on: the same number, and Enter types again.
    state.on_key(key(KeyCode::Char(' ')));
    assert!(state.config.ai.limits.diff_bytes_enabled);
    assert!(file(dir.path()).contains("diff_bytes_enabled = true"));
    state.on_key(key(KeyCode::Enter));
    assert!(state.edit.is_some(), "on again: Enter types the number");
}

/// The mouse: a click on the checkbox toggles it, a click on a greyed box
/// does nothing, a click on a box that is on types in it.
#[test]
fn a_click_on_the_checkbox_toggles_it_and_a_greyed_box_ignores_clicks() {
    use crate::preferences::number_switch::{PART_NUMBER, PART_SWITCH};
    use crossterm::event::{MouseButton, MouseEventKind};
    let dir = tempfile::tempdir().unwrap();
    let mut state = select_diff(dir.path());
    let index = state.field;
    let rect = |state: &mut PreferencesState, part: usize| {
        draw(state, 120, 60);
        state
            .btn_rects
            .iter()
            .find(|(_, f, p)| *f == index && *p == part)
            .map(|(r, _, _)| *r)
    };
    let check = rect(&mut state, PART_SWITCH).unwrap();
    let number = rect(&mut state, PART_NUMBER).unwrap();
    assert_eq!(number.x, check.x + 4, "the box just after the checkbox");
    let down = MouseEventKind::Down(MouseButton::Left);
    state.on_mouse(down, check.x + 1, check.y);
    assert_eq!(state.field, index);
    assert!(!state.config.ai.limits.diff_bytes_enabled, "unticked");
    assert!(state.edit.is_none());
    assert!(
        rect(&mut state, PART_NUMBER).is_none(),
        "a greyed box is no target"
    );
    state.on_mouse(down, number.x + 2, number.y);
    assert!(state.edit.is_none(), "a click on a greyed box does nothing");
    let check = rect(&mut state, PART_SWITCH).unwrap();
    state.on_mouse(down, check.x + 1, check.y);
    assert!(state.config.ai.limits.diff_bytes_enabled, "ticked again");
    let number = rect(&mut state, PART_NUMBER).unwrap();
    state.on_mouse(down, number.x + 2, number.y);
    assert!(
        state.edit.is_some(),
        "a click on a box that is on types in it"
    );
}
