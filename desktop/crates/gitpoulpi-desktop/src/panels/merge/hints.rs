//! The key-hint row under the merge editor, as the terminal UI's `fit_hints`: the effective key of each
//! action (never a typed label) and a catalog word, whole segments only, as many as the room (in cells)
//! holds. A note (saving, a hint after a pick replaced a typed edit) takes the row's place.

use gitpoulpi_app::keymap::{self, Action};
use gitpoulpi_i18n::msg::merge as tr;

fn cells(s: &str) -> usize {
    s.chars().count()
}

/// The key hints that fit `width` cells. `in_output`: the keyboard is in the Output pane.
pub fn fit_hints(width: usize, in_output: bool) -> String {
    let km = keymap::current();
    let keys = |actions: &[Action]| -> String {
        actions
            .iter()
            .map(|a| km.shown(*a))
            .filter(|k| !k.is_empty())
            .collect::<Vec<_>>()
            .join("/")
    };
    let esc = "Esc".to_string();
    let mut segments: Vec<(String, &str)> = if in_output {
        vec![
            (keys(&[Action::MergeNextPane]), tr::HINT_PANE.get()),
            (keys(&[Action::MergeNextConflict]), tr::HINT_NEXT.get()),
            (keys(&[Action::MergeUndo]), tr::HINT_UNDO.get()),
            (keys(&[Action::MergeSaveResolve]), tr::HINT_SAVE.get()),
            (esc, tr::HINT_BACK.get()),
        ]
    } else {
        vec![
            (keys(&[Action::MergeToggleLine]), tr::HINT_LINE.get()),
            (keys(&[Action::MergeToggleChunk]), tr::HINT_CHUNK.get()),
            (
                keys(&[
                    Action::MergeTakeA,
                    Action::MergeTakeB,
                    Action::MergeTakeBoth,
                ]),
                tr::HINT_TAKE.get(),
            ),
            (keys(&[Action::MergeSwapOrder]), tr::HINT_ORDER.get()),
            (keys(&[Action::MergeNextConflict]), tr::HINT_NEXT.get()),
            (keys(&[Action::MergeNextPane]), tr::HINT_PANE.get()),
            (keys(&[Action::MergeSaveResolve]), tr::HINT_SAVE.get()),
            (esc, tr::HINT_CLOSE.get()),
        ]
    };
    segments.retain(|(k, _)| !k.is_empty());
    let mut out = String::new();
    for (key, word) in segments {
        let part = format!("{key} {word}");
        let need = cells(&out) + cells(&part) + if out.is_empty() { 0 } else { 3 };
        if need > width {
            break;
        }
        if !out.is_empty() {
            out.push_str(" \u{b7} ");
        }
        out.push_str(&part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_segments_fit_the_room_and_the_pane_changes_them() {
        let wide = fit_hints(400, false);
        assert!(wide.contains(tr::HINT_CLOSE.get()), "{wide}");
        assert!(wide.contains(tr::HINT_TAKE.get()), "{wide}");
        let narrow = fit_hints(30, false);
        assert!(narrow.chars().count() <= 30, "{narrow}");
        assert!(!narrow.contains(tr::HINT_CLOSE.get()));
        let out = fit_hints(400, true);
        assert!(out.contains(tr::HINT_BACK.get()) && out.contains(tr::HINT_UNDO.get()));
        assert!(!out.contains(tr::HINT_CHUNK.get()));
    }
}
