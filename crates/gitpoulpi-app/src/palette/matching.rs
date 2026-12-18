use super::families::{families, settings_listed};
use super::{
    sequences, unavailable_reason, PaletteCommand, PaletteContext, PaletteEntry, PALETTE_COMMANDS,
};
use gitpoulpi_i18n::msg;

/// One row of the filtered list the popup shows.
pub struct PaletteMatch {
    pub entry: &'static PaletteEntry,
    pub unavailable: Option<&'static str>,
}

/// Score `label` against `query`, higher is better, `None` for no match.
///
/// The ranking is `gitpoulpi_core::fuzzy` (shared with the workspace search):
/// tier 1 is the query verbatim *after* the `Category: ` prefix, tier 2
/// verbatim anywhere, tier 3 the characters in order but apart; within a
/// tier an earlier position and a shorter label win.
pub fn score(label: &str, query: &str) -> Option<i32> {
    gitpoulpi_core::fuzzy::score(label, query, gitpoulpi_core::fuzzy::Anchor::AfterCategory)
}

/// [`score`] over an already lower-cased label (the palette caches these).
pub fn score_lower(lower: &str, query: &str) -> Option<i32> {
    gitpoulpi_core::fuzzy::score_lower(lower, query, gitpoulpi_core::fuzzy::Anchor::AfterCategory)
}

/// One entry's searchable text: the label in the current language and, when
/// that differs, in English, both lower-cased once.
struct Haystack {
    current: String,
    english: Option<String>,
}

/// Extra English words a command is found by, whatever the language: the
/// screen was called "Preferences" before the UI word became "Settings", and
/// people still type it.
fn search_alias(command: &PaletteCommand) -> &'static str {
    match command {
        PaletteCommand::OpenPreferences => "preferences",
        // The command was `Git: Set Upstream...`: the old name still finds it.
        PaletteCommand::SetUpstream => "git: set upstream", // i18n-english
        _ => "",
    }
}

struct HaystackCache {
    key: (u64, u8, bool, bool, u64, [(usize, usize); 4]),
    rows: Vec<Haystack>,
}

thread_local! {
    static HAYSTACKS: std::cell::RefCell<Option<HaystackCache>> =
        const { std::cell::RefCell::new(None) };
}

/// The entry lists the palette searches, read once per call: the generated
/// families (flow, jobs, sequences) can change between two reads, so the
/// haystacks and the rows they index are both built from this one snapshot.
#[derive(Clone, Copy)]
struct Lists {
    settings: &'static [PaletteEntry],
    flow: &'static [PaletteEntry],
    jobs: &'static [PaletteEntry],
    seq: &'static [PaletteEntry],
}

impl Lists {
    fn now(seq: &'static [PaletteEntry]) -> Self {
        Self {
            settings: crate::settings::palette_rows::entries(),
            flow: (families().flow_entries)(),
            jobs: (families().jobs_entries)(),
            seq,
        }
    }

    fn iter(self) -> impl Iterator<Item = &'static PaletteEntry> {
        PALETTE_COMMANDS
            .iter()
            .chain(self.settings)
            .chain(self.flow)
            .chain(self.jobs)
            .chain(self.seq)
    }

    /// Where each list lives and how long it is: a list that changed is a new key.
    fn shape(self) -> [(usize, usize); 4] {
        [self.settings, self.flow, self.jobs, self.seq].map(|l| (l.as_ptr() as usize, l.len()))
    }
}

/// Runs `f` over the per-entry haystacks, built once per language epoch
/// (a switch of language, git vocabulary or host) rather than per keystroke.
/// The key also holds the resolved language and vocabulary bits, so a test's
/// thread-local overrides can never reuse another thread state's text, and
/// the shape of every entry list, so the haystacks always index `lists`.
fn with_haystacks<R>(lists: Lists, f: impl FnOnce(&[Haystack]) -> R) -> R {
    let key = (
        gitpoulpi_i18n::epoch(),
        gitpoulpi_i18n::current() as u8,
        gitpoulpi_i18n::git_terms_translated(),
        gitpoulpi_i18n::merge_terms(),
        (families().flow_signature)() ^ (families().jobs_signature)(),
        lists.shape(),
    );
    HAYSTACKS.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().is_none_or(|c| c.key != key) {
            let rows = lists
                .iter()
                .map(|e| {
                    let current = e.display_label().to_lowercase();
                    let en = e.english().to_lowercase();
                    let alias = search_alias(&e.command);
                    let english = if alias.is_empty() {
                        (!en.is_empty() && !current.contains(&en)).then_some(en)
                    } else {
                        Some(format!("{en} {alias}"))
                    };
                    Haystack { current, english }
                })
                .collect();
            *slot = Some(HaystackCache { key, rows });
        }
        f(&slot.as_ref().expect("filled above").rows)
    })
}

/// The palette's filtered, ranked rows for `query` in the given context.
///
/// Unavailable commands are kept (grayed out by the caller) rather than
/// filtered out, but they sort after available ones at equal relevance so
/// the thing you can actually run lands under the cursor first.
pub fn palette_matches(query: &str, ctx: PaletteContext) -> Vec<PaletteMatch> {
    // A sequence added outside the window: before anything is keyed on it.
    sequences::sync();
    let query = query.trim().to_lowercase();
    let reason_of = |e: &PaletteEntry| {
        // On Home the missing repository is the real reason, whatever
        // selection-based reason the command would otherwise give.
        (ctx.in_repository_management && needs_repository(e.english()))
            .then_some(msg::palette::WHY_NEEDS_REPOSITORY.get())
            .or_else(|| unavailable_reason(e.command, ctx))
    };
    let prefixes = crate::settings::palette_rows::prefixes();
    // One snapshot per call: the rows and the haystacks must be the same list.
    let lists = Lists::now(sequences::entries());
    let mut scored: Vec<(i32, bool, usize, &'static PaletteEntry)> =
        with_haystacks(lists, |rows| {
            lists
                .iter()
                .enumerate()
                .filter(|(_, e)| settings_listed(e, &query, prefixes))
                .filter(|(_, e)| ctx.ai_enabled || !e.command.needs_ai())
                // A command of a feature this build lacks is not offered at all.
                .filter(|(_, e)| {
                    crate::features::offered(e.requires)
                        && crate::features::offered(super::command_requires(&e.command))
                })
                // Turned off, "Edit: Undo" and "Edit: Redo" are not offered.
                .filter(|(_, e)| {
                    !(matches!(
                        e.command,
                        PaletteCommand::Undo
                            | PaletteCommand::Redo
                            | PaletteCommand::UndoHistory
                            | PaletteCommand::ReflogHead
                            | PaletteCommand::LostCommits
                            | PaletteCommand::UndoOffer
                            | PaletteCommand::UndoSequence
                            | PaletteCommand::Safety(_)
                    ) && ctx.undo == crate::palette::vocab::undo::Avail::Off)
                })
                .filter_map(|(i, e)| {
                    // A query finds the entry by its label in either language.
                    let h = rows.get(i)?;
                    let a = score_lower(&h.current, &query);
                    let b = h.english.as_deref().and_then(|en| score_lower(en, &query));
                    // A generated settings label is long: a scattered subsequence
                    // match on one is noise, so a setting must contain the query (tier 1 or 2).
                    a.max(b)
                        .filter(|s| {
                            !matches!(e.command, PaletteCommand::Setting(_))
                                || *s > 10_000
                                || query.is_empty()
                        })
                        .map(|s| {
                            // A setting ranks below every catalogue command that
                            // matches as well as it does: "graph color theme"
                            // must keep landing on the command, not its setting.
                            let s = if matches!(e.command, PaletteCommand::Setting(_))
                                && !query.is_empty()
                            {
                                s - 12_000
                            } else {
                                s
                            };
                            (s, reason_of(e).is_some(), i, e)
                        })
                })
                .collect()
        });
    // Available before unavailable, then by score, then by catalogue order
    // so the grouping stays stable and predictable for an empty query.
    scored.sort_by_key(|(s, unavailable, i, _)| (*unavailable, -*s, *i));
    scored
        .into_iter()
        .map(|(_, _, _, entry)| PaletteMatch {
            entry,
            unavailable: reason_of(entry),
        })
        .collect()
}

/// The total in the palette title (`Command Palette (shown/total)`): every
/// row the palette lists for an empty query when nothing in the window hides
/// one, the generated families (flow, jobs, sequences) and the `Settings: ...`
/// rows included, the choice rows and the commands of a feature this build
/// lacks left out. The window only removes rows (AI off, undo off), so what an
/// empty query shows never exceeds it. `keep` drops the entries a frontend
/// never lists (the desktop's terminal-only commands).
pub fn palette_total(keep: impl Fn(&PaletteEntry) -> bool) -> usize {
    sequences::sync();
    let prefixes = crate::settings::palette_rows::prefixes();
    Lists::now(sequences::entries())
        .iter()
        .filter(|e| settings_listed(e, "", prefixes))
        .filter(|e| {
            crate::features::offered(e.requires)
                && crate::features::offered(super::command_requires(&e.command))
        })
        .filter(|e| keep(e))
        .count()
}

/// Whether a command acts on an open repository (its graph, refs, working
/// tree or remotes). On the Home tab there is none, so these are grayed
/// out with "needs an open repository" rather than offered as live.
pub fn needs_repository(label: &str) -> bool {
    let (category, rest) = label.split_once(':').unwrap_or((label, ""));
    // i18n-scan: off
    match category {
        "Navigation" | "Refs" | "Git" | "Edit" | "Commit" | "Commit Details" | "Diff"
        | "Working Changes" | "Files" | "File" | "Copy" | "Composer" | "LFS" | "Remote"
        | "Pull Requests" | "Merge Requests" | "Issues" | "Flow" => true,
        "Integrations" => {
            !(rest.contains("Connect Integration") || rest.contains("Review security check"))
        }
        "Repository" => rest.contains("SSH & Credentials") || rest.contains("Sparse Checkout"),
        _ => false,
    }
    // i18n-scan: on
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list that grows between two calls (a job appearing, a sequence
    /// added) gets fresh haystacks: one per entry it now has, never the
    /// shorter cached set (an out-of-bounds index in the palette before).
    #[test]
    fn the_haystacks_follow_a_list_that_changed_length() {
        let short = Lists {
            seq: &PALETTE_COMMANDS[..2],
            ..Lists::now(&[])
        };
        let long = Lists {
            seq: &PALETTE_COMMANDS[..5],
            ..short
        };
        let n = with_haystacks(short, |rows| rows.len());
        assert_eq!(n, short.iter().count());
        let n = with_haystacks(long, |rows| rows.len());
        assert_eq!(n, long.iter().count());
    }
}
