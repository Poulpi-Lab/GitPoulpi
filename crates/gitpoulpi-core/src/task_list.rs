//! The task items of a Markdown text (`- [ ] write the docs`) and how to tick
//! or untick one without touching anything else in the text.
//!
//! Items are found by the same Markdown parser, with the same options, that
//! the terminal UI draws the text with ([`parser_options`]), so item `N` here
//! is the `N`th box on screen: `-`, `*` and `+` bullets, ordered lists, nested
//! lists and lists inside quotes count, a `[ ]` inside a code block, a fenced
//! block, inline code or a paragraph does not.
//!
//! A toggle changes the one character between the brackets and nothing else,
//! so toggling the same item twice gives the text back (an `[X]` comes back
//! as `[x]`).
//!
//! Writing it back to a host is the caller's business; [`locate`] is the
//! safety check before it: the item must still be at the same index with the
//! same text (and, when given, the same state), else someone changed the text
//! in the meantime and nothing must be overwritten.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser};

/// The parser options every reader of a task list uses (the terminal UI's
/// Markdown renderer too): another set could see another list structure,
/// and item `N` would not be the `N`th box on screen.
pub fn parser_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
}

/// One task item of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskItem {
    /// Its place among the text's items, from 0, in reading order.
    pub index: usize,
    pub checked: bool,
    /// What follows the box on its line, trimmed (the item's own words, as
    /// written: Markdown included).
    pub text: String,
    /// The byte range of the box (`[ ]`, `[x]` or `[X]`) in the text.
    pub marker: Range<usize>,
    /// The line of the box, from 1.
    pub line: usize,
}

/// The box at `at` of `text`, when there is one there.
fn box_at(text: &str, at: usize) -> Option<(Range<usize>, bool)> {
    let bytes = text.as_bytes();
    if bytes.get(at) != Some(&b'[') || bytes.get(at + 2) != Some(&b']') {
        return None;
    }
    let checked = match bytes.get(at + 1)? {
        b' ' => false,
        b'x' | b'X' => true,
        _ => return None,
    };
    Some((at..at + 3, checked))
}

/// The task items of `text`, in reading order.
pub fn items(text: &str) -> Vec<TaskItem> {
    let mut out = Vec::new();
    for (event, range) in Parser::new_ext(text, parser_options()).into_offset_iter() {
        let Event::TaskListMarker(checked) = event else {
            continue;
        };
        // The parser's range is the box itself; look for it from the range's
        // start so a version that reports a wider range still lands on it.
        let start = range.start;
        let end = range.end.max(start + 3).min(text.len());
        let Some((marker, _)) = (start..end)
            .filter(|i| text.is_char_boundary(*i))
            .find_map(|i| box_at(text, i))
        else {
            continue;
        };
        let line_end = text[marker.end..]
            .find('\n')
            .map_or(text.len(), |n| marker.end + n);
        out.push(TaskItem {
            index: out.len(),
            checked,
            text: text[marker.end..line_end].trim().to_string(),
            line: text[..marker.start].matches('\n').count() + 1,
            marker,
        });
    }
    out
}

/// `text` with item `index` set to `checked`, or `None` when there is no
/// such item. An item already in that state gives the text back unchanged.
pub fn set(text: &str, index: usize, checked: bool) -> Option<String> {
    let item = items(text).into_iter().nth(index)?;
    if item.checked == checked {
        return Some(text.to_string());
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..item.marker.start + 1]);
    out.push(if checked { 'x' } else { ' ' });
    out.push_str(&text[item.marker.end - 1..]);
    Some(out)
}

/// `text` with item `index` ticked if it was not, unticked if it was.
pub fn toggle(text: &str, index: usize) -> Option<String> {
    let item = items(text).into_iter().nth(index)?;
    set(text, index, !item.checked)
}

/// Why the item to change is not the one the user saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// The text has no item `index` any more (`count` items now).
    Gone { count: usize },
    /// Item `index` says something else, or was ticked or unticked by
    /// someone else.
    Changed { now: TaskItem },
}

/// Words compared without their spacing (a host may rewrite line ends).
fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// Item `index` of `text`, when it still says `expected_text` and (when
/// given) is still `expected_checked`.
pub fn locate(
    text: &str,
    index: usize,
    expected_text: &str,
    expected_checked: Option<bool>,
) -> Result<TaskItem, Mismatch> {
    let all = items(text);
    let count = all.len();
    let Some(item) = all.into_iter().nth(index) else {
        return Err(Mismatch::Gone { count });
    };
    let state_ok = expected_checked.is_none_or(|c| c == item.checked);
    if same_words(&item.text, expected_text) && state_ok {
        Ok(item)
    } else {
        Err(Mismatch::Changed { now: item })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(text: &str) -> Vec<(bool, String)> {
        items(text)
            .into_iter()
            .map(|i| (i.checked, i.text))
            .collect()
    }

    #[test]
    fn every_bullet_and_nesting_level_counts_in_reading_order() {
        let text = "Intro\n\n- [ ] dash\n* [x] star\n+ [X] plus\n  - [ ] nested\n    1. [ ] ordered inside\n\n> - [ ] in a quote\n";
        assert_eq!(
            states(text),
            [
                (false, "dash".to_string()),
                (true, "star".to_string()),
                (true, "plus".to_string()),
                (false, "nested".to_string()),
                (false, "ordered inside".to_string()),
                (false, "in a quote".to_string()),
            ]
        );
        let lines: Vec<usize> = items(text).iter().map(|i| i.line).collect();
        assert_eq!(lines, [3, 4, 5, 6, 7, 9]);
    }

    #[test]
    fn code_blocks_fences_inline_code_and_paragraphs_hold_no_items() {
        let text = "```\n- [ ] fenced\n```\n\n~~~md\n- [x] tilde fence\n~~~\n\n    - [ ] indented code\n\nA [ ] in a sentence and `- [ ] code`.\n\n- [ ] the only one\n- not a task [ ]\n";
        assert_eq!(states(text), [(false, "the only one".to_string())]);
    }

    #[test]
    fn a_toggle_changes_one_character_and_twice_gives_the_text_back() {
        let text = "- [ ] one\r\n- [x] two\r\n\n```\n- [ ] code\n```\n- [ ] three";
        let once = toggle(text, 1).unwrap();
        assert_eq!(once, text.replacen("[x] two", "[ ] two", 1));
        assert_eq!(toggle(&once, 1).unwrap(), text);
        let last = toggle(text, 2).unwrap();
        assert!(last.ends_with("- [x] three"), "{last}");
        assert!(last.contains("- [ ] code"), "the fenced box stays: {last}");
        assert_eq!(toggle(text, 3), None);
        // Setting the state it already has changes nothing.
        assert_eq!(set(text, 1, true).unwrap(), text);
        // A capital X unticks, and comes back as a small one.
        assert_eq!(toggle("- [X] a", 0).unwrap(), "- [ ] a");
    }

    #[test]
    fn multibyte_text_around_the_box_is_kept() {
        let text = "- [ ] caf\u{e9} \u{4e2d}\u{6587}\n- [ ] \u{1F600} smile";
        let out = set(text, 1, true).unwrap();
        assert_eq!(
            out,
            "- [ ] caf\u{e9} \u{4e2d}\u{6587}\n- [x] \u{1F600} smile"
        );
        assert_eq!(items(text)[0].text, "caf\u{e9} \u{4e2d}\u{6587}");
    }

    #[test]
    fn locate_refuses_an_item_that_moved_changed_or_was_ticked_meanwhile() {
        let text = "- [ ] write docs\n- [ ] ship";
        assert_eq!(locate(text, 1, "ship", Some(false)).unwrap().index, 1);
        // Spacing differences do not count.
        assert!(locate("- [ ]  write   docs", 0, "write docs", None).is_ok());
        // Someone inserted an item above: index 1 says something else now.
        let inserted = "- [ ] review\n- [ ] write docs\n- [ ] ship";
        assert!(matches!(
            locate(inserted, 1, "ship", Some(false)),
            Err(Mismatch::Changed { now }) if now.text == "write docs"
        ));
        // Someone ticked it already.
        assert!(matches!(
            locate("- [ ] write docs\n- [x] ship", 1, "ship", Some(false)),
            Err(Mismatch::Changed { .. })
        ));
        // The item is gone.
        assert_eq!(
            locate("- [ ] write docs", 1, "ship", None),
            Err(Mismatch::Gone { count: 1 })
        );
    }
}
