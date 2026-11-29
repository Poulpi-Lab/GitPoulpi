//! The question the Flow dialog asks before a repository's committed
//! workflow hooks run: "This repository's workflow runs these commands on
//! your machine. Trust them?". The pure parts, shared by the frontends: the
//! answers, the lines of the commands pane (shown verbatim, control
//! characters spelled out) and the wrapping rules.

use gitpoulpi_core::workflow::HookInfo;
use gitpoulpi_i18n::msg::flow_hook_trust as msg;
use unicode_width::UnicodeWidthStr;

fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// What the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// "Trust and run".
    Trust,
    /// "Run without hooks".
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Heading,
    Phase,
    Command,
    Blank,
}

/// A control character is shown as `\x1b`, never sent to the terminal:
/// a command must not be able to repaint the screen it is judged on.
pub fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => out.push_str("    "),
            c if c.is_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn push_hooks(lines: &mut Vec<(LineKind, String)>, heading: &str, hooks: &[(String, String)]) {
    lines.push((LineKind::Heading, heading.to_string()));
    for (phase, command) in hooks {
        lines.push((LineKind::Phase, visible(phase)));
        for (i, line) in command.split('\n').enumerate() {
            let prefix = if i == 0 { "$ " } else { "  " };
            lines.push((LineKind::Command, format!("{prefix}{}", visible(line))));
        }
    }
}

/// Cuts `text` into pieces of at most `width` columns, anywhere (a command
/// is shown whole, never truncated).
pub fn wrap_hard(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = vec![String::new()];
    let mut used = 0usize;
    for ch in text.chars() {
        let w = display_width(&ch.to_string());
        if used > 0 && used + w > width {
            out.push(String::new());
            used = 0;
        }
        if let Some(last) = out.last_mut() {
            last.push(ch);
        }
        used += w;
    }
    out
}

/// Greedy word wrap on spaces, by display width.
pub fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && display_width(&line) + 1 + display_width(word) > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// The pane's lines: what the repository wants to run now and, when the file
/// changed since it was trusted, the list trusted before.
pub fn hook_lines(
    now: &[(String, String)],
    previous: Option<&[HookInfo]>,
) -> Vec<(LineKind, String)> {
    let mut lines = Vec::new();
    push_hooks(&mut lines, msg::COMMANDS_HEADING.get(), now);
    if let Some(old) = previous {
        lines.push((LineKind::Blank, String::new()));
        let old: Vec<(String, String)> = old
            .iter()
            .map(|h| (h.phase.clone(), h.command.clone()))
            .collect();
        push_hooks(&mut lines, msg::PREVIOUS_HEADING.get(), &old);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_character_is_spelled_out_and_a_tab_becomes_spaces() {
        assert_eq!(visible("a\x1b[2Jb\tc"), "a\\x1b[2Jb    c");
    }

    #[test]
    fn hard_wrap_never_drops_a_character_and_words_wrap_on_spaces() {
        let cut = wrap_hard("abcdefghij", 4);
        assert_eq!(cut, ["abcd", "efgh", "ij"]);
        assert_eq!(wrap_words("one two three", 7), ["one two", "three"]);
    }

    #[test]
    fn the_previous_list_follows_the_current_one_when_the_hooks_changed() {
        let now = vec![("pre-start".to_string(), "make\ntest".to_string())];
        let old = vec![HookInfo {
            phase: "pre-start".into(),
            command: "old".into(),
            personal: false,
        }];
        let plain = hook_lines(&now, None);
        assert_eq!(plain.len(), 4, "heading, phase, two command lines");
        assert!(plain
            .iter()
            .any(|(k, t)| *k == LineKind::Command && t == "$ make"));
        assert!(plain
            .iter()
            .any(|(k, t)| *k == LineKind::Command && t == "  test"));
        let changed = hook_lines(&now, Some(&old));
        assert!(changed.iter().any(|(k, _)| *k == LineKind::Blank));
        assert!(changed.len() > plain.len());
    }
}
