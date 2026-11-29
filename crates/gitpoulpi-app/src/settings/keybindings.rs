//! The Keyboard Shortcuts page as data: its two filters (context and "show"),
//! the search, and the conflicts of the effective keymap, which of the
//! registry's actions it lists and why.
//!
//! A frontend draws the list and the capture popup with its own widgets and
//! asks this module which actions to list ([`visible`]), what the two filter
//! dropdowns offer ([`context_options`], [`show_options`]) and which actions a
//! given one clashes with ([`clashing_with`]). Saving a rebinding goes through
//! `gitpoulpi_config`'s `[keybindings]` writers (`set_keybinding_in_file`,
//! `reset_keybinding_in_file`, `reset_all_keybindings_in_file`), then the
//! frontend rebuilds the keymap with `Keymap::from_config` and installs it.

mod capture;
pub use capture::{chord_error_text, Btn, Capture, CaptureKey, CaptureStep, KeyKind};

use crate::keymap::conflict::{Conflict, Level};
use crate::keymap::{Action, Ctx, Keymap, ACTIONS};
use gitpoulpi_i18n::msg::keys_page as msg;

/// The "show" filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    All,
    Modified,
    Problems,
}

impl Show {
    pub const ALL: [Show; 3] = [Show::All, Show::Modified, Show::Problems];

    /// The stable word of the filter (what a dropdown stores).
    pub fn slug(self) -> &'static str {
        match self {
            Show::All => "all",
            Show::Modified => "modified",
            Show::Problems => "problems",
        }
    }

    /// The filter a stored word names (`all` for none or an unknown word).
    pub fn from_slug(slug: Option<&str>) -> Show {
        match slug {
            Some("modified") => Show::Modified,
            Some("problems") => Show::Problems,
            _ => Show::All,
        }
    }

    /// The label in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Show::All => msg::SHOW_ALL.get(),
            Show::Modified => msg::SHOW_MODIFIED.get(),
            Show::Problems => msg::SHOW_PROBLEMS.get(),
        }
    }
}

/// The "Show" dropdown's options as (label, stored word).
pub fn show_options() -> Vec<(&'static str, &'static str)> {
    Show::ALL.iter().map(|s| (s.label(), s.slug())).collect()
}

/// The context dropdown's options as (label, stored word): "All contexts"
/// (`all`), then every context in the registry's order.
pub fn context_options() -> Vec<(&'static str, &'static str)> {
    let mut options = vec![(msg::ALL_CONTEXTS.get(), "all")];
    options.extend(Ctx::ALL.iter().map(|c| (c.title().get(), c.name())));
    options
}

/// The context a stored word names (`None`: all contexts).
pub fn context_from_slug(slug: Option<&str>) -> Option<Ctx> {
    let value = slug?;
    Ctx::ALL.iter().copied().find(|c| c.name() == value)
}

/// The worst level (errors before warnings) of the conflicts `action` takes
/// part in, notes excluded; `None` when it has none.
pub fn problem_level(conflicts: &[Conflict], action: Action) -> Option<Level> {
    conflicts
        .iter()
        .filter(|c| (c.action == action || c.other == Some(action)) && c.level != Level::Info)
        .map(|c| c.level)
        .min()
}

/// The actions `action` clashes with (errors and warnings, not notes).
pub fn clashing_with(conflicts: &[Conflict], action: Action) -> Vec<Action> {
    let mut out = Vec::new();
    for c in conflicts.iter().filter(|c| c.level != Level::Info) {
        let other = if c.action == action {
            c.other
        } else if c.other == Some(action) {
            Some(c.action)
        } else {
            None
        };
        if let Some(o) = other.filter(|o| !out.contains(o)) {
            out.push(o);
        }
    }
    out
}

/// Whether `def` matches the search words: each must occur in the label, the
/// id or one of its chords (case-insensitively), so `ctrl+g` finds everything
/// under the prefix and `stage selected` finds the action. The label is read
/// in the current language and in English, so the English words keep working.
pub fn matches_query(query: &str, def: &crate::keymap::action::ActionDef, km: &Keymap) -> bool {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return true;
    }
    let chords: Vec<String> = km
        .labels(def.action)
        .into_iter()
        .chain(km.chords_of(def.action).iter().map(|c| c.to_string()))
        .collect();
    let hay = format!(
        "{} {} {} {}",
        def.display_label(),
        def.english_label(),
        def.config_id(),
        chords.join(" ")
    )
    .to_lowercase();
    words.iter().all(|w| hay.contains(w))
}

/// What the page lists.
#[derive(Debug, Clone, Copy)]
pub struct Filter<'a> {
    /// The search words.
    pub query: &'a str,
    /// One context, or all.
    pub context: Option<Ctx>,
    pub show: Show,
    /// "Show conflicts of ...": only this action and the ones it clashes with.
    pub conflicts_of: Option<Action>,
}

/// The `ACTIONS` indices that pass the filters, grouped by context in the
/// registry's context order. `conflicts` is `km.conflicts()` (kept by the
/// frontend: it only changes when the keymap does).
pub fn visible(km: &Keymap, conflicts: &[Conflict], filter: &Filter) -> Vec<usize> {
    if let Some(action) = filter.conflicts_of {
        let parties = clashing_with(conflicts, action);
        return ACTIONS
            .iter()
            .enumerate()
            .filter(|(_, d)| d.built() && (d.action == action || parties.contains(&d.action)))
            .map(|(i, _)| i)
            .collect();
    }
    let mut out = Vec::new();
    for ctx in Ctx::ALL {
        if filter.context.is_some_and(|c| c != *ctx) {
            continue;
        }
        for (index, def) in ACTIONS
            .iter()
            .enumerate()
            .filter(|(_, d)| d.ctx == *ctx && d.built())
        {
            let keep = match filter.show {
                Show::All => true,
                Show::Modified => km.is_modified(def.action),
                Show::Problems => problem_level(conflicts, def.action).is_some(),
            };
            if keep && matches_query(filter.query, def, km) {
                out.push(index);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(show: Show) -> Filter<'static> {
        Filter {
            query: "",
            context: None,
            show,
            conflicts_of: None,
        }
    }

    #[test]
    fn the_filters_round_trip_their_stored_words() {
        for show in Show::ALL {
            assert_eq!(Show::from_slug(Some(show.slug())), show);
        }
        assert_eq!(Show::from_slug(None), Show::All);
        assert_eq!(Show::from_slug(Some("nonsense")), Show::All);
        let options = context_options();
        assert_eq!(options[0].1, "all");
        assert_eq!(options.len(), Ctx::ALL.len() + 1);
        for ctx in Ctx::ALL {
            assert_eq!(context_from_slug(Some(ctx.name())), Some(*ctx));
        }
        assert_eq!(context_from_slug(Some("all")), None);
    }

    #[test]
    fn the_default_keymap_lists_every_built_action_and_no_modified_one() {
        let km = Keymap::defaults();
        let conflicts = km.conflicts();
        let all = visible(&km, &conflicts, &filter(Show::All));
        assert_eq!(all.len(), ACTIONS.iter().filter(|d| d.built()).count());
        assert!(visible(&km, &conflicts, &filter(Show::Modified)).is_empty());
    }

    #[test]
    fn the_search_and_the_context_narrow_the_list() {
        let km = Keymap::defaults();
        let conflicts = km.conflicts();
        let everything = visible(&km, &conflicts, &filter(Show::All));
        let first = ACTIONS[everything[0]].ctx;
        let one = visible(
            &km,
            &conflicts,
            &Filter {
                context: Some(first),
                ..filter(Show::All)
            },
        );
        assert!(!one.is_empty() && one.len() < everything.len());
        assert!(one.iter().all(|i| ACTIONS[*i].ctx == first));
        let id = ACTIONS[everything[0]].config_id();
        let found = visible(
            &km,
            &conflicts,
            &Filter {
                query: id,
                ..filter(Show::All)
            },
        );
        assert!(found.contains(&everything[0]));
        assert!(found.len() < everything.len());
    }

    #[test]
    fn conflicts_of_lists_the_action_and_its_clashing_parties() {
        let a = ACTIONS[0].action;
        let b = ACTIONS[1].action;
        let conflicts = vec![Conflict {
            level: Level::Error,
            ctx: ACTIONS[0].ctx,
            action: a,
            other: Some(b),
            chord: crate::keymap::KeyChord::parse("ctrl+k").unwrap(),
            message: String::new(),
        }];
        assert_eq!(clashing_with(&conflicts, a), [b]);
        assert_eq!(clashing_with(&conflicts, b), [a]);
        assert_eq!(problem_level(&conflicts, a), Some(Level::Error));
        let km = Keymap::defaults();
        let shown = visible(
            &km,
            &conflicts,
            &Filter {
                conflicts_of: Some(a),
                ..filter(Show::All)
            },
        );
        assert_eq!(shown, [0, 1]);
        let notes = vec![Conflict {
            level: Level::Info,
            ..conflicts[0].clone()
        }];
        assert!(clashing_with(&notes, a).is_empty());
        assert_eq!(problem_level(&notes, a), None);
    }
}
