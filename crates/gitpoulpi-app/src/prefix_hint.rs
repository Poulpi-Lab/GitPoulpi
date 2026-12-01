//! What a pending `Ctrl+G` / `Ctrl+N` prefix shows, shared by every frontend: the status line's hint row
//! (every following key with its short name, from the keymap) and the badges `Ctrl+N` hands the sub-panes.

use crate::keymap;

/// The footer line while a prefix is pending (`Ctrl+G: s=stage ...`):
/// the effective prefix, then each bound key with its short name. AI keys
/// only appear while AI is on; an unbound action is left out.
pub fn prefix_hint(km: &keymap::Keymap, ctx: keymap::Ctx, ai_on: bool) -> String {
    use gitpoulpi_i18n::{msg::footer_hint as h, M};
    use keymap::Action as A;
    let (prefix, items): (A, &[(A, M, bool)]) = match ctx {
        keymap::Ctx::NavPrefix => (
            A::GlobalNavPrefix,
            &[
                (A::NavCollapseLeft, h::COLLAPSE_REFS, false),
                (A::NavCollapseRight, h::COLLAPSE_STATUS, false),
            ],
        ),
        _ => (
            A::GlobalGitPrefix,
            &[
                (A::GitStageFile, h::STAGE, false),
                (A::GitUnstageFile, h::UNSTAGE, false),
                (A::GitStageAll, h::STAGE_ALL, false),
                (A::GitDiscardAll, h::DISCARD_ALL, false),
                (A::GitCompose, h::COMMIT, false),
                (A::GitAiCommitMessage, h::AI_MESSAGE, true),
                (A::GitAiExplain, h::AI_EXPLAIN, true),
                (A::GitPull, h::PULL, false),
                (A::GitPush, h::PUSH, false),
                (A::GitPushTags, h::PUSH_ALL_TAGS, false),
                (A::GitOpenLinkedPr, h::OPEN_PR, false),
                (A::GitFetchAll, h::FETCH, false),
                (A::GitNewBranch, h::BRANCH, false),
                (A::GitNewTag, h::TAG, false),
                (A::GitStashPush, h::STASH, false),
                (A::GitStashMessage, h::STASH_WITH_MESSAGE, false),
                (A::GitStashPop, h::POP, false),
                (A::GitDeleteRef, h::DELETE, false),
            ],
        ),
    };
    let mut parts: Vec<String> = Vec::new();
    let mut add = |action: A, name: M, ai: bool| {
        let key = km.shown_key(action);
        if !key.is_empty() && (!ai || ai_on) {
            parts.push(format!("{key}={}", name.get()));
        }
    };
    for (action, name, ai) in items {
        add(*action, *name, *ai);
    }
    let mut line = h::lead(km.shown(prefix));
    if ctx == keymap::Ctx::NavPrefix {
        let mut items = nav_hint_items(km);
        items.extend(Some(nav_help_item(km, false)).filter(|i| !i.is_empty()));
        line.push_str(&items.join("  "));
        line.push_str("  ");
        line.push_str(h::ESC_CANCEL.get());
    } else {
        line.push_str(&parts.join(" "));
        line.push_str("  ");
        line.push_str(h::ESC_CANCEL.get());
    }
    line
}

/// Every action of the Ctrl+N mode that is bound, as `key=name`, the most
/// useful first: the collapse keys, the sub-pane badge, the dialogs (theme,
/// language, Settings, tabs, Activity, jobs, updates, About), the graph looks,
/// then the pane resizing keys. The help key is left to [`nav_help_item`].
pub fn nav_hint_items(km: &keymap::Keymap) -> Vec<String> {
    use gitpoulpi_i18n::msg::footer_hint as h;
    use keymap::Action as A;
    let items = std::cell::RefCell::new(Vec::new());
    let push = |action: A, name: &str| {
        let key = km.shown_key(action);
        if !key.is_empty() {
            items.borrow_mut().push(format!("{key}={name}"));
        }
    };
    let push_raw = |item: String| items.borrow_mut().push(item);
    push(A::NavCollapseLeft, h::COLLAPSE_REFS.get());
    push(A::NavCollapseRight, h::COLLAPSE_STATUS.get());
    push_raw(format!("<badge>={}", h::FOCUS_SUBPANE.get()));
    push(A::NavChangeTheme, h::THEME.get());
    push(A::NavChangeLanguage, h::LANGUAGE.get());
    push(A::NavOpenSettings, h::SETTINGS.get());
    push(A::NavSelectTab, h::SELECT_TAB.get());
    push(A::NavOpenActivityLog, h::ACTIVITY.get());
    push(A::NavShowJobs, h::JOBS.get());
    push(A::NavShowUpdates, h::UPDATES.get());
    push(A::NavOpenAbout, h::ABOUT.get());
    push(A::NavChangeGraphColorTheme, h::GRAPH_COLORS.get());
    push(A::NavToggleGraphRowTints, h::ROW_TINTS.get());
    push(A::NavOpenGlobalLog, h::GLOBAL_LOG.get());
    push(A::NavGrowSection, h::RESIZE_SECTION.get());
    push(A::NavGrowMessage, h::RESIZE_MESSAGE.get());
    push(A::NavRefsWider, h::RESIZE_REFS.get());
    push(A::NavStatusWider, h::RESIZE_STATUS.get());
    items.into_inner()
}

/// The closing item of the Ctrl+N hint: `?=help`, or with `truncated` the
/// `?=all keys` that says the line left some out. Empty when help is unbound.
pub fn nav_help_item(km: &keymap::Keymap, truncated: bool) -> String {
    use gitpoulpi_i18n::msg::footer_hint as h;
    let key = km.shown_key(keymap::Action::NavToggleHelp);
    if key.is_empty() {
        String::new()
    } else if truncated {
        h::all_keys(key)
    } else {
        format!("{key}={}", h::HELP.get())
    }
}

/// Badge characters, in the order they're handed out: `1`-`9` first, then
/// `a`, `b`, `c`, ... - letters if there are more than nine focusable
/// panes in one frame. `l`, `,`, `?`, `q`, `t` are skipped because
/// `navigation_key_action`/Normal mode already gives them a fixed meaning;
/// handing one out as a badge would make `Ctrl+N l` ambiguous between
/// "open the language picker" and "focus whatever got badge l".
pub fn navigation_badge_char(index: usize) -> char {
    // Never a character some `nav_prefix` binding uses (`Ctrl+N l` must
    // not be ambiguous with badge `l`), computed from the effective
    // keymap; `q` stays reserved for Normal mode. Digits first, then
    // letters; past the end the letters wrap.
    let taken = keymap::current().nav_prefix_chars();
    let free = |c: &char| *c != 'q' && !taken.contains(c);
    let digits: Vec<char> = ('1'..='9').filter(free).collect();
    let letters: Vec<char> = ('a'..='z').filter(free).collect();
    if let Some(c) = digits.get(index) {
        return *c;
    }
    letters[(index - digits.len()) % letters.len()]
}

/// Assigns a badge character to each item of `targets`, in order --
/// `navigation_badge_char` applied positionally. Pure and separate from
/// any `Rect` so it can be unit-tested without a frame.
pub fn assign_navigation_badges<T: Copy>(targets: &[T]) -> Vec<(char, T)> {
    targets
        .iter()
        .enumerate()
        .map(|(i, t)| (navigation_badge_char(i), *t))
        .collect()
}

/// The most rows the pending-prefix hint may take before the last one is clipped.
pub const MAX_HINT_ROWS: usize = 4;

fn display_width(s: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(s)
}

/// `text` word-wrapped to `width` columns, so no key hint is cut off at the right edge: it carries on the
/// next row instead.
pub fn wrap_hint(text: &str, width: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match rows.last_mut() {
            Some(row) if display_width(row) + 1 + display_width(word) <= width => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_string()),
        }
    }
    rows
}

/// The rows of the `Ctrl+G` / `Ctrl+N` hint wrapped to `width` columns, at most [`MAX_HINT_ROWS`]: the
/// terminal UI's footer rows. `Ctrl+N` drops its least useful items for a closing `?=all keys` instead of
/// being cut mid-word.
pub fn prefix_hint_rows(
    km: &keymap::Keymap,
    ctx: keymap::Ctx,
    ai_on: bool,
    width: usize,
) -> Vec<String> {
    let width = width.max(1);
    if ctx == keymap::Ctx::NavPrefix {
        return nav_hint_rows(km, width);
    }
    let mut rows = wrap_hint(&prefix_hint(km, ctx, ai_on), width);
    rows.truncate(MAX_HINT_ROWS);
    rows
}

/// The `Ctrl+N` hint in at most [`MAX_HINT_ROWS`] rows of `width`: every bound action while they fit, else
/// the first ones (the most useful come first) and a closing `?=all keys` where the help key lists the rest.
pub fn nav_hint_rows(km: &keymap::Keymap, width: usize) -> Vec<String> {
    use gitpoulpi_i18n::msg::footer_hint as h;
    let items = nav_hint_items(km);
    let lead = h::lead(km.shown(keymap::Action::GlobalNavPrefix));
    let build = |n: usize| {
        let truncated = n < items.len();
        let mut parts: Vec<String> = items[..n].to_vec();
        let help = nav_help_item(km, truncated);
        if !help.is_empty() {
            parts.push(help);
        }
        parts.push(h::ESC_CANCEL.get().to_string());
        wrap_hint(&format!("{lead}{}", parts.join("  ")), width)
    };
    for n in (0..=items.len()).rev() {
        let rows = build(n);
        if rows.len() <= MAX_HINT_ROWS {
            return rows;
        }
    }
    let mut rows = build(0);
    rows.truncate(MAX_HINT_ROWS);
    rows
}
