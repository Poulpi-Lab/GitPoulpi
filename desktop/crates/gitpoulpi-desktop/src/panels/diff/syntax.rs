//! Syntax colours of the diff, computed lazily and in bounded time.
//!
//! A diff of tens of thousands of lines must not be highlighted up front (syntect costs about 0.2 ms a
//! line), so the colours are produced only for the rows the list asks to paint, and only for as long as
//! the frame's budget lasts: a row that did not get its colours is painted plain and the pane repaints
//! until every visible row has them. The text of a file is followed on two streams, the old side (context
//! and removed lines) and the new side (context and added lines), because each side is valid code on its
//! own and an added line next to a removed one is not.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitpoulpi_app::diff::{StyledSpan, SyntaxStyle};
use gitpoulpi_app::highlight::{Highlight, Run};

/// How long one frame may spend highlighting before the rest is painted plain.
const FRAME_BUDGET: Duration = Duration::from_millis(8);
/// A pause this long between two lookups starts a new frame (the rows of one frame ask back to back).
const FRAME_GAP: Duration = Duration::from_millis(3);
/// Every lookup may take this long at least, so a busy frame still moves the colours forward.
const MIN_BUDGET: Duration = Duration::from_millis(1);

struct Stream {
    text: Vec<String>,
    hl: Highlight,
}

struct Inner {
    streams: [Stream; 2],
    frame_start: Instant,
    last_ask: Instant,
    /// A lookup in the current frame was left without its colours.
    missed: bool,
}

/// The two streams of one file and their highlighters.
pub struct Syntax {
    inner: Mutex<Inner>,
    /// A repaint was already asked for and has not happened yet.
    scheduled: AtomicBool,
}

impl std::fmt::Debug for Syntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Syntax")
    }
}

impl Syntax {
    /// `None` for a file with no grammar (plain text, nothing to colour).
    pub fn new(path: &Path, old: Vec<String>, new: Vec<String>) -> Option<Syntax> {
        let first = new.first().or(old.first()).cloned().unwrap_or_default();
        let make = |text: Vec<String>| Stream {
            hl: Highlight::for_file(path, &first, crate::theme::syntax::theme_source),
            text,
        };
        let probe = Highlight::for_file(path, &first, crate::theme::syntax::theme_source);
        if probe.name() == gitpoulpi_i18n::msg::editor::PLAIN_TEXT.get() {
            return None;
        }
        let now = Instant::now()
            .checked_sub(FRAME_GAP * 2)
            .unwrap_or_else(Instant::now);
        Some(Syntax {
            inner: Mutex::new(Inner {
                streams: [make(old), make(new)],
                frame_start: now,
                last_ask: now,
                missed: false,
            }),
            scheduled: AtomicBool::new(false),
        })
    }

    /// The runs of line `idx` of stream `side` (0 old, 1 new); `None` while they are not computed (the
    /// frame's budget is spent) or when the grammar leaves the line plain.
    pub fn runs(&self, side: u8, idx: usize) -> Option<Vec<Run>> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if now.duration_since(inner.last_ask) > FRAME_GAP {
            inner.frame_start = now;
            inner.missed = false;
        }
        inner.last_ask = now;
        let spent = now.duration_since(inner.frame_start);
        let budget = FRAME_BUDGET.saturating_sub(spent).max(MIN_BUDGET);
        let stream = &mut inner.streams[usize::from(side.min(1))];
        let Stream { text, hl } = stream;
        let count = text.len();
        let done = hl.advance_window(
            |i| text.get(i).map_or("", String::as_str),
            count,
            idx,
            idx + 1,
            budget,
        );
        let runs = hl.line(idx).map(<[Run]>::to_vec);
        if !done || runs.is_none() {
            inner.missed = true;
        }
        runs
    }

    /// Some lookup of the frame went without colours: paint again.
    pub fn pending(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).missed
    }

    /// Whether the caller should schedule a repaint now: colours are missing and none is scheduled yet.
    pub fn request_repaint(&self) -> bool {
        self.pending() && !self.scheduled.swap(true, Ordering::AcqRel)
    }

    /// The scheduled repaint is about to happen.
    pub fn repaint_done(&self) {
        self.scheduled.store(false, Ordering::Release);
    }
}

/// `spans` (the text of a line, cut along the changed words) cut again along `runs` (byte lengths over
/// the same text), each piece carrying its syntax style on top of the span's own role.
pub fn apply_runs(spans: &[StyledSpan], runs: &[Run]) -> Vec<StyledSpan> {
    let mut out = Vec::with_capacity(spans.len() + runs.len());
    let mut runs = runs.iter().map(|r| (r.len, r.style)).collect::<Vec<_>>();
    runs.reverse();
    let mut left: Option<(usize, Option<SyntaxStyle>)> = runs.pop();
    for span in spans {
        let mut rest = span.text.as_str();
        while !rest.is_empty() {
            let Some((len, style)) = left else {
                out.push(StyledSpan {
                    text: rest.to_string(),
                    ..span.clone()
                });
                break;
            };
            let mut take = len.min(rest.len());
            while take < rest.len() && !rest.is_char_boundary(take) {
                take += 1;
            }
            if take == 0 {
                left = runs.pop();
                continue;
            }
            out.push(StyledSpan {
                text: rest[..take].to_string(),
                syntax: style,
                ..span.clone()
            });
            rest = &rest[take..];
            let remaining = len.saturating_sub(take);
            left = if remaining == 0 {
                runs.pop()
            } else {
                Some((remaining, style))
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::diff::{DiffRole, Rgb};

    fn style(r: u8) -> Option<SyntaxStyle> {
        Some(SyntaxStyle {
            fg: Rgb(r, 0, 0),
            bold: false,
            italic: false,
            underline: false,
        })
    }

    #[test]
    fn runs_cut_across_the_changed_word_spans() {
        let spans = vec![
            StyledSpan::new("let ", DiffRole::Add),
            StyledSpan {
                emph: true,
                ..StyledSpan::new("total = 1", DiffRole::Add)
            },
        ];
        let runs = [
            Run {
                len: 3,
                style: style(1),
            },
            Run {
                len: 7,
                style: style(2),
            },
            Run {
                len: 3,
                style: None,
            },
        ];
        let out = apply_runs(&spans, &runs);
        let texts: Vec<&str> = out.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["let", " ", "total ", "= 1"]);
        assert!(out[2].emph && out[3].emph && !out[0].emph);
        assert_eq!(out[0].syntax, style(1));
        assert_eq!(out[1].syntax, style(2));
        assert_eq!(out[3].syntax, None);
        let joined: String = out.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, "let total = 1");
    }

    #[test]
    fn a_rust_line_gets_colours_and_plain_text_gets_none() {
        let syn = Syntax::new(
            Path::new("a.rs"),
            vec![],
            vec!["fn main() { let a = 1; }".to_string()],
        )
        .expect("rust has a grammar");
        // The first lookup may spend its budget on loading the grammar; the colours arrive on a later one.
        let runs = (0..200)
            .find_map(|_| {
                syn.runs(1, 0).or_else(|| {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    None
                })
            })
            .expect("colours");
        assert!(runs.iter().any(|r| r.style.is_some()));
        assert!(Syntax::new(Path::new("notes.unknowntype"), vec![], vec!["x".into()]).is_none());
    }
}
