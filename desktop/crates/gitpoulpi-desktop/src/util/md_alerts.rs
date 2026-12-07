//! GitHub alert blocks (`> [!NOTE]`, TIP, IMPORTANT, WARNING, CAUTION) as the terminal UI shows them: the
//! quote opens with its label in bold ("Note", "Tip", ...) on a line of its own, then the quoted text
//! (`md_render::blocks::alert_label`). The desktop's Markdown view knows no alerts and would show the
//! literal `[!NOTE]`, so the marker line is rewritten into the label before the text is rendered.

use std::borrow::Cow;

use gitpoulpi_i18n::msg::md_render as m;

/// The label of a marker line's kind (`NOTE` -> "Note"), in the interface language.
fn label(kind: &str) -> Option<&'static str> {
    Some(
        match kind.to_ascii_uppercase().as_str() {
            "NOTE" => m::ALERT_NOTE,
            "TIP" => m::ALERT_TIP,
            "IMPORTANT" => m::ALERT_IMPORTANT,
            "WARNING" => m::ALERT_WARNING,
            "CAUTION" => m::ALERT_CAUTION,
            _ => return None,
        }
        .get(),
    )
}

/// `(prefix, kind)` when `line` is a quote line holding only an alert marker: `> [!NOTE]` (up to three
/// spaces before the `>`).
fn marker(line: &str) -> Option<(&str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line[indent..].strip_prefix('>')?;
    let body = rest.trim();
    let kind = body.strip_prefix("[!")?.strip_suffix(']')?;
    let prefix_len = indent + 1;
    Some((&line[..prefix_len], kind))
}

fn is_quote(line: &str) -> bool {
    line.trim_start_matches(' ').starts_with('>')
}

/// A fence line (```` ``` ```` or `~~~`), which turns code on or off.
fn fence(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if t.starts_with("```") {
        Some("```")
    } else if t.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

/// `text` with every alert marker that opens a quote replaced by its bold label on a line of its own.
/// Text with none comes back borrowed.
pub fn labelled(text: &str) -> Cow<'_, str> {
    if !text.contains("[!") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut changed = false;
    let mut code: Option<&str> = None;
    let mut prev_quote = false;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        let eol = &line[bare.len()..];
        if let Some(f) = fence(bare) {
            code = match code {
                Some(open) if open == f => None,
                None => Some(f),
                other => other,
            };
        }
        let opens_quote = code.is_none() && !prev_quote;
        match marker(bare).filter(|_| opens_quote) {
            Some((prefix, kind)) if label(kind).is_some() => {
                let name = label(kind).unwrap_or_default();
                out.push_str(&format!("{prefix} **{name}**\n{prefix}"));
                out.push_str(if eol.is_empty() { "" } else { eol });
                changed = true;
            }
            _ => out.push_str(line),
        }
        prev_quote = code.is_none() && is_quote(bare);
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_that_opens_a_quote_becomes_its_bold_label() {
        let text = "Intro\n\n> [!WARNING]\n> Mind the gap.\n";
        assert_eq!(
            labelled(text),
            "Intro\n\n> **Warning**\n>\n> Mind the gap.\n"
        );
        assert_eq!(labelled("> [!note]\n> x"), "> **Note**\n>\n> x");
        for (kind, label) in [
            ("TIP", "Tip"),
            ("IMPORTANT", "Important"),
            ("CAUTION", "Caution"),
        ] {
            assert!(labelled(&format!("> [!{kind}]\n> x")).starts_with(&format!("> **{label}**")));
        }
    }

    #[test]
    fn other_text_is_left_alone() {
        // Not the first line of the quote, inside code, an unknown kind, plain text.
        for text in [
            "> first\n> [!NOTE]\n",
            "```\n> [!NOTE]\n```\n",
            "> [!OTHER]\n> x\n",
            "see [!NOTE] here",
            "no alert",
        ] {
            assert!(matches!(labelled(text), Cow::Borrowed(_)), "{text}");
        }
    }
}
