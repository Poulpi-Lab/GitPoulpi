//! The web addresses typed in a commit message. The text of a commit is untrusted (a bot or a stranger
//! wrote it), so an address never opens by itself: "Open Link in Message..." lists them and asks about the
//! chosen one first. Only `http` and `https` are offered. The scanner is the terminal UI's rule (its
//! `message_links.rs`), restated here until that copy moves into a shared crate.

/// What ends an address: whitespace and the characters that quote or close one.
fn is_stop(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '<' | '>' | '"' | '`' | '\'' | '[' | ']' | '{' | '}')
}

/// Length of `http://` or `https://` at `at` (any case), else `None`.
fn scheme_at(chars: &[char], at: usize) -> Option<usize> {
    ["https://", "http://"].into_iter().find_map(|scheme| {
        let n = scheme.len();
        (at + n <= chars.len()
            && chars[at..at + n]
                .iter()
                .zip(scheme.chars())
                .all(|(c, s)| c.to_ascii_lowercase() == s))
        .then_some(n)
    })
}

/// Cuts the sentence's own punctuation, and a closing bracket nobody opened, off the end of an address.
fn trim_tail(chars: &[char], start: usize, mut end: usize) -> usize {
    while end > start {
        let last = chars[end - 1];
        let opened = chars[start..end].iter().filter(|c| **c == '(').count();
        let closed = chars[start..end].iter().filter(|c| **c == ')').count();
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"')
            || (last == ')' && closed > opened)
        {
            end -= 1;
        } else {
            break;
        }
    }
    end
}

/// The web addresses in `text`, in order, each once.
pub fn find(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    for (start, end) in spans(text) {
        let url: String = chars[start..end].iter().collect();
        if !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

/// Where each web address of `text` sits, in characters (`start..end`), in order.
pub fn spans(text: &str) -> Vec<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let Some(scheme) = scheme_at(&chars, i) else {
            i += 1;
            continue;
        };
        // A scheme inside a word (`xhttps://`) is not an address.
        if i > 0 && chars[i - 1].is_alphanumeric() {
            i += 1;
            continue;
        }
        let mut end = i + scheme;
        while end < chars.len() && !is_stop(chars[end]) {
            end += 1;
        }
        end = trim_tail(&chars, i, end);
        if end > i + scheme {
            out.push((i, end));
            i = end;
        } else {
            i += scheme;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_lose_their_sentence_punctuation_and_are_listed_once() {
        let found = find(
            "Fix (see https://example.com/a_(b)). Also http://x.org/p?q=1, and https://example.com/a_(b) \
             again; not xhttps://nope.test or ftp://old.test.",
        );
        assert_eq!(
            found,
            ["https://example.com/a_(b)", "http://x.org/p?q=1"],
            "{found:?}"
        );
    }

    #[test]
    fn a_markdown_link_gives_its_target_only() {
        assert_eq!(find("[docs](https://d.test/x) now"), ["https://d.test/x"]);
        assert!(find("nothing here, only ftp://a.b and https://").is_empty());
    }
}
