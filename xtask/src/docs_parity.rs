//! `cargo run -p xtask -- docs-parity`: where a translated user guide
//! (`docs/user/<lang>/*.md`) lags behind the English one (`docs/user/*.md`).
//!
//! Report only: it writes one Markdown gap list per language and prints a
//! summary, and exits 0 whatever it finds. Matching heading and table-row
//! counts prove little (a translation can keep every row and still drop half
//! a sentence), so the check goes one level down:
//!
//! 1. Each page is cut into units: headings, paragraphs, list items, table
//!    rows and fenced code blocks. Regions between `<!-- name:begin -->` and
//!    `<!-- name:end -->` are generated in every language and skipped.
//! 2. Sections (a heading and its units) are aligned by order and heading
//!    level, then the units of each section pair by a sequence alignment
//!    (same kind, shared literals, expected length), so a missing bullet does
//!    not shift every comparison after it. Translations reorder and merge:
//!    a unit or section moved elsewhere is found by its literals or paired
//!    with the leftovers, and an English paragraph joined to a neighbour
//!    shares that neighbour's partner when it is long enough for both.
//! 3. Each English unit is compared with its counterpart (plus any
//!    unaligned translated unit next to it, for a paragraph split in two):
//!    code spans, link targets, numbers, Latin words the language keeps,
//!    images, text length against the language's usual ratio, and sentence
//!    count.
//!
//! What a language keeps is learned from its own pages, not listed: a code
//! span, number or link that its translators mostly translate is not asked
//! for; a span of plain words (a palette command, a label, `<language>`) is
//! asked for only when the language keeps it somewhere; and a Latin word
//! counts as kept when nearly every translated unit whose English has it has
//! it too (`GitHub`, `commit` in Chinese, `LFS`). A literal also counts as
//! present when it appears elsewhere in the same translated section as often
//! as in the English one, and missing spans are forgiven when the
//! translated unit has as many spans of its own (they were translated).
//!
//! "Gaps" are units with a strong signal (missing unit, code span or link,
//! image, text under half the usual length) or two weaker ones; "possible"
//! are units with one weak signal (a missing number, two or more missing
//! kept words, a short text, fewer sentences): often a free rewording.
//!
//! Tuned on zh-CN once its reviewer had brought it level: what is left
//! there is the false-positive floor (mostly sentence counts).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const LANGS: [&str; 16] = [
    "cs", "de", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt-BR", "pt-PT", "ru", "sv", "tr", "uk",
    "zh-CN",
];

const HELP: &str = "\
Usage: cargo run -p xtask -- docs-parity [--lang <code>]... [--page <file.md>]...
                                         [--out <dir>] [--docs <dir>] [--no-possible]

Compares every translated user guide (docs/user/<lang>/*.md) with the English
one (docs/user/*.md) section by section and unit by unit (paragraph, list item,
table row, code block) and writes <out>/<lang>.md: per page, each English unit
the translation seems to lack or shorten, with the reasons and the English
text. Report only: always exits 0.

  --lang <code>   only this language (repeatable, or comma-separated);
                  default: all 16.
  --page <name>   only this page (repeatable), e.g. --page settings.md.
  --out <dir>     where the reports go (default: target/docs-parity).
  --docs <dir>    the docs/user tree to read (default: the workspace's), for
                  instance an older revision unpacked with `git archive`.
  --no-possible   leave the single-weak-signal units out of the reports.";

pub fn run(args: &[String]) -> Result<i32, String> {
    let mut langs: Vec<String> = Vec::new();
    let mut pages: Vec<String> = Vec::new();
    let root = crate::perf::workspace_root();
    let mut out = root.join("target").join("docs-parity");
    let mut docs = root.join("docs").join("user");
    let mut with_possible = true;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |name: &str| {
            rest.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value\n\n{HELP}"))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(0);
            }
            "--lang" => langs.extend(value("--lang")?.split(',').map(str::to_string)),
            "--page" => pages.push(value("--page")?),
            "--out" => out = PathBuf::from(value("--out")?),
            "--docs" => docs = PathBuf::from(value("--docs")?),
            "--no-possible" => with_possible = false,
            other => return Err(format!("unknown option '{other}'\n\n{HELP}")),
        }
    }
    if langs.is_empty() {
        langs = LANGS.iter().map(|l| l.to_string()).collect();
    }
    for lang in &langs {
        if !LANGS.contains(&lang.as_str()) {
            return Err(format!(
                "unknown language '{lang}' (one of {})",
                LANGS.join(" ")
            ));
        }
    }
    let english = english_pages(&docs, &pages)?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;

    println!(
        "{:<7} {:>6} {:>6} {:>9}  report",
        "lang", "pages", "gaps", "possible"
    );
    for lang in &langs {
        let report = check_language(&docs, lang, &english);
        let path = out.join(format!("{lang}.md"));
        std::fs::write(&path, report.markdown(lang, with_possible))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "{:<7} {:>6} {:>6} {:>9}  {}",
            lang,
            report.pages_with_gaps(),
            report.count(Level::Gap),
            report.count(Level::Possible),
            path.display()
        );
    }
    Ok(0)
}

fn english_pages(docs: &Path, only: &[String]) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let dir = std::fs::read_dir(docs).map_err(|e| format!("{}: {e}", docs.display()))?;
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".md")
            && entry.path().is_file()
            && (only.is_empty() || only.contains(&name))
        {
            names.push(name);
        }
    }
    names.sort();
    if names.is_empty() {
        return Err(format!("no English page found in {}", docs.display()));
    }
    Ok(names)
}

// ---- units --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Heading(u8),
    Para,
    Item,
    Row,
    Code,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Heading(_) => "heading",
            Kind::Para => "paragraph",
            Kind::Item => "list item",
            Kind::Row => "table row",
            Kind::Code => "code block",
        }
    }
}

/// A comparable token: what must survive translation.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Tok {
    Code(String),
    Link(String),
    Num(String),
    Word(String),
}

impl Tok {
    fn describe(&self) -> String {
        match self {
            Tok::Code(s) => format!("code `{s}`"),
            Tok::Link(s) => format!("link `{s}`"),
            Tok::Num(s) => format!("number {s}"),
            Tok::Word(s) => format!("word \"{s}\""),
        }
    }
}

#[derive(Debug)]
struct Unit {
    kind: Kind,
    /// 1-based line of the unit's first line.
    line: usize,
    raw: String,
    toks: HashSet<Tok>,
    /// Non-blank characters of the prose (code spans and link targets out).
    len: usize,
    sentences: usize,
    images: usize,
    code_lines: usize,
}

fn parse(text: &str) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut lines = text.lines().enumerate().peekable();
    let mut current: Option<(Kind, usize, Vec<String>)> = None;
    let mut skipping_region = false;
    let mut first_content = true;

    fn flush(current: &mut Option<(Kind, usize, Vec<String>)>, units: &mut Vec<Unit>) {
        if let Some((kind, line, body)) = current.take() {
            units.push(make_unit(kind, line, &body));
        }
    }

    while let Some((idx, line)) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("<!--") {
            flush(&mut current, &mut units);
            if trimmed.contains(":begin") {
                skipping_region = true;
            } else if trimmed.contains(":end") {
                skipping_region = false;
            }
            continue;
        }
        if skipping_region {
            continue;
        }
        // The language bar on the first line differs on purpose.
        if first_content && !trimmed.is_empty() {
            first_content = false;
            if trimmed.contains(" · ") && trimmed.contains("](") {
                continue;
            }
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            flush(&mut current, &mut units);
            let fence: String = trimmed
                .chars()
                .take_while(|c| *c == '`' || *c == '~')
                .collect();
            let mut body = vec![line.to_string()];
            for (_, l) in lines.by_ref() {
                body.push(l.to_string());
                if l.trim_start().starts_with(&fence) {
                    break;
                }
            }
            units.push(make_unit(Kind::Code, idx + 1, &body));
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut current, &mut units);
            continue;
        }
        if let Some(level) = heading_level(trimmed) {
            flush(&mut current, &mut units);
            units.push(make_unit(
                Kind::Heading(level),
                idx + 1,
                &[line.to_string()],
            ));
            continue;
        }
        if trimmed.starts_with('|') {
            flush(&mut current, &mut units);
            let separator = trimmed.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
            if !separator {
                units.push(make_unit(Kind::Row, idx + 1, &[line.to_string()]));
            }
            continue;
        }
        if is_list_item(trimmed) {
            flush(&mut current, &mut units);
            current = Some((Kind::Item, idx + 1, vec![line.to_string()]));
            continue;
        }
        match &mut current {
            Some((_, _, body)) => body.push(line.to_string()),
            None => current = Some((Kind::Para, idx + 1, vec![line.to_string()])),
        }
    }
    flush(&mut current, &mut units);
    units
}

fn heading_level(line: &str) -> Option<u8> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    (1..=6)
        .contains(&hashes)
        .then(|| line[hashes..].starts_with(' '))
        .filter(|ok| *ok)
        .map(|_| hashes as u8)
}

fn is_list_item(line: &str) -> bool {
    let mut chars = line.chars();
    match chars.next() {
        Some('-' | '*' | '+') => chars.next() == Some(' '),
        Some(c) if c.is_ascii_digit() => {
            let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
            rest.starts_with(". ") || rest.starts_with(") ")
        }
        _ => false,
    }
}

fn make_unit(kind: Kind, line: usize, body: &[String]) -> Unit {
    let raw = body.join("\n");
    let mut toks = HashSet::new();
    if kind == Kind::Code {
        // Keys, flags, paths, numbers: tokens with a mark that prose lacks.
        // Comment lines are translated and skipped.
        let mut code_lines = 0;
        for l in body.iter().skip(1) {
            let t = l.trim();
            if t.starts_with("```") || t.starts_with("~~~") {
                continue;
            }
            code_lines += 1;
            if t.starts_with('#') || t.starts_with("//") {
                continue;
            }
            let code = t.split(" #").next().unwrap_or(t);
            for word in code.split(|c: char| c.is_whitespace() || "\"'`,;()[]{}".contains(c)) {
                // A mock-up's words ("Push:", "sent.") are translated; keys,
                // flags, paths and values are not.
                let word = word.trim_end_matches(['.', ':', ',', '!', '?']);
                let inner_dot = word.trim_start_matches('.').contains('.');
                if word.chars().any(|c| c.is_ascii_alphanumeric())
                    && (word
                        .chars()
                        .any(|c| "_=/".contains(c) || c.is_ascii_digit())
                        || word.starts_with('-')
                        || inner_dot)
                    && word.is_ascii()
                {
                    toks.insert(Tok::Code(word.to_string()));
                }
            }
        }
        return Unit {
            kind,
            line,
            raw,
            toks,
            len: 0,
            sentences: 0,
            images: 0,
            code_lines,
        };
    }

    let text = body.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    let images = text.matches("![").count() + text.matches("<img").count();
    let mut prose = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            let ticks = chars[i..].iter().take_while(|c| **c == '`').count();
            let close = (i + ticks..chars.len()).find(|&j| {
                chars[j..].iter().take_while(|c| **c == '`').count() == ticks
                    && (j == 0 || chars[j - 1] != '`')
            });
            if let Some(j) = close {
                let span: String = chars[i + ticks..j].iter().collect();
                let span = span.trim().to_string();
                if !span.is_empty() {
                    // "4…" and "4..." are the same span.
                    toks.insert(Tok::Code(span.replace('…', "...")));
                }
                // A code span reads as one word in a sentence.
                prose.push('x');
                i = j + ticks;
                continue;
            }
        }
        if c == ']' && chars.get(i + 1) == Some(&'(') {
            if let Some(end) = (i + 2..chars.len()).find(|&j| chars[j] == ')') {
                let target: String = chars[i + 2..end].iter().collect();
                let target = target.split_whitespace().next().unwrap_or("");
                // Anchors follow translated headings; the page part is stable.
                let file = target.split('#').next().unwrap_or("");
                if !file.is_empty() {
                    let file = file.trim_end_matches('/');
                    let file = file.rsplit('/').next().unwrap_or(file);
                    toks.insert(Tok::Link(file.to_string()));
                }
                i = end + 1;
                continue;
            }
        }
        if c == '<' {
            // Inline HTML (`<img ...>`, `<br>`): not prose.
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '>') {
                let tag: String = chars[i + 1..end].iter().collect();
                if tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') {
                    if let Some(src) = tag.split("src=\"").nth(1) {
                        let src = src.split('"').next().unwrap_or("");
                        let file = src.rsplit('/').next().unwrap_or(src);
                        toks.insert(Tok::Link(file.to_string()));
                    }
                    i = end + 1;
                    continue;
                }
            }
        }
        prose.push(c);
        i += 1;
    }

    // Numbers and Latin words come from the prose only.
    let mut num = String::new();
    let mut word = String::new();
    for (prose_pos, c) in prose
        .char_indices()
        .chain(std::iter::once((prose.len(), ' ')))
    {
        if c.is_ascii_digit() {
            num.push(c);
        } else if !num.is_empty() {
            let n = std::mem::take(&mut num);
            // "10 million" reads "1000 万", "3-way" reads "三方": the digits
            // of such a number are not expected to survive.
            let after: String = prose[prose_pos..].chars().take(9).collect();
            if ![" million", " billion", " thousand", "-way"]
                .iter()
                .any(|w| after.starts_with(w))
            {
                toks.insert(Tok::Num(n));
            }
        }
        if c.is_ascii_alphabetic() {
            word.push(c.to_ascii_lowercase());
        } else if !word.is_empty() {
            let w = std::mem::take(&mut word);
            if w.len() >= 2 {
                toks.insert(Tok::Word(w));
            }
        }
    }

    let stripped: String = prose
        .chars()
        .filter(|c| !c.is_whitespace() && !"*_|#>[]()!".contains(*c))
        .collect();
    Unit {
        kind,
        line,
        raw,
        toks,
        len: stripped.chars().count(),
        sentences: count_sentences(&prose),
        images,
        code_lines: 0,
    }
}

fn count_sentences(prose: &str) -> usize {
    let chars: Vec<char> = prose.chars().collect();
    let mut count = 0;
    for (i, c) in chars.iter().enumerate() {
        match c {
            '。' | '！' | '？' => count += 1,
            '.' | '!' | '?' => {
                let next = chars.get(i + 1).copied();
                let prev = if i > 0 { chars[i - 1] } else { ' ' };
                let ends = next.is_none_or(|n| n.is_whitespace() || n == '*' || n == ')');
                // "e.g.", "...", "2.41" and an ellipsis do not end a sentence.
                let abbrev = i >= 2 && chars[i - 2] == '.';
                if ends && !abbrev && prev != '.' && prev.is_alphanumeric()
                    || ends && matches!(prev, ')' | '*' | '"' | '»' | '“' | '”' | 'x')
                {
                    count += 1;
                }
            }
            _ => {}
        }
    }
    count.max(1)
}

// ---- sections and alignment -----------------------------------------------

struct Section {
    heading: Option<usize>,
    units: Vec<usize>,
}

fn sections(units: &[Unit]) -> Vec<Section> {
    let mut out = vec![Section {
        heading: None,
        units: Vec::new(),
    }];
    for (i, u) in units.iter().enumerate() {
        if let Kind::Heading(_) = u.kind {
            out.push(Section {
                heading: Some(i),
                units: vec![i],
            });
        } else {
            out.last_mut().expect("one section at least").units.push(i);
        }
    }
    out
}

/// Needleman-Wunsch with free gaps: a pair is taken only when its score is
/// positive. Returns, for each left item, its right partner.
fn align(n: usize, m: usize, score: impl Fn(usize, usize) -> Option<f64>) -> Vec<Option<usize>> {
    let mut dp = vec![vec![0.0f64; m + 1]; n + 1];
    let mut back = vec![vec![0u8; m + 1]; n + 1];
    for row in back.iter_mut().skip(1) {
        row[0] = 1;
    }
    for cell in back[0].iter_mut().skip(1) {
        *cell = 2;
    }
    for i in 1..=n {
        for j in 1..=m {
            let (mut best, mut how) = (dp[i - 1][j], 1u8);
            if dp[i][j - 1] > best {
                (best, how) = (dp[i][j - 1], 2);
            }
            if let Some(s) = score(i - 1, j - 1).filter(|s| *s > 0.0) {
                if dp[i - 1][j - 1] + s > best {
                    (best, how) = (dp[i - 1][j - 1] + s, 3);
                }
            }
            dp[i][j] = best;
            back[i][j] = how;
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        match back[i][j] {
            3 => {
                out[i - 1] = Some(j - 1);
                i -= 1;
                j -= 1;
            }
            1 => i -= 1,
            _ => j -= 1,
        }
    }
    out
}

fn jaccard(a: &HashSet<Tok>, b: &HashSet<Tok>) -> f64 {
    let strong = |t: &&Tok| !matches!(t, Tok::Word(_));
    let a: HashSet<&Tok> = a.iter().filter(strong).collect();
    let b: HashSet<&Tok> = b.iter().filter(strong).collect();
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / a.union(&b).count() as f64
}

fn unit_score(e: &Unit, t: &Unit, ratio: f64) -> Option<f64> {
    if e.kind != t.kind {
        return None;
    }
    let length = if e.kind == Kind::Code {
        let (a, b) = (e.code_lines.max(1) as f64, t.code_lines.max(1) as f64);
        1.0 - (a / b).ln().abs().min(1.0)
    } else if e.len > 0 && t.len > 0 {
        1.0 - ((t.len as f64 / e.len as f64) / ratio).ln().abs().min(1.0)
    } else {
        0.0
    };
    Some(0.4 + 2.0 * jaccard(&e.toks, &t.toks) + length)
}

struct Page {
    units: Vec<Unit>,
    sections: Vec<Section>,
}

impl Page {
    fn new(text: &str) -> Page {
        let units = parse(text);
        let sections = sections(&units);
        Page { units, sections }
    }
}

/// The aligned units of one page: for each English unit, its translated
/// partner, and the window of translated units it is compared with.
struct PageAlignment {
    /// English section -> translated section.
    sections: Vec<Option<usize>>,
    /// English unit -> translated unit.
    units: Vec<Option<usize>>,
    /// English unit -> translated units it is compared with.
    windows: Vec<Vec<usize>>,
}

fn align_page(en: &Page, tr: &Page, ratio: f64) -> PageAlignment {
    let mut sections = align(en.sections.len(), tr.sections.len(), |i, j| {
        let (a, b) = (&en.sections[i], &tr.sections[j]);
        match (a.heading, b.heading) {
            (None, None) => Some(10.0),
            (Some(x), Some(y)) if en.units[x].kind == tr.units[y].kind => {
                let size = (a.units.len() as f64 / b.units.len() as f64)
                    .ln()
                    .abs()
                    .min(1.0);
                Some(1.0 + 2.0 * jaccard(&en.units[x].toks, &tr.units[y].toks) + 0.5 * (1.0 - size))
            }
            _ => None,
        }
    });
    // A section the translation moved elsewhere in the page: the leftovers
    // pair up by heading level, in order.
    let mut free: Vec<usize> = (0..tr.sections.len())
        .filter(|j| !sections.contains(&Some(*j)))
        .collect();
    for i in 0..en.sections.len() {
        let Some(h) = en.sections[i].heading else {
            continue;
        };
        if sections[i].is_some() {
            continue;
        }
        let level = en.units[h].kind;
        let found = free.iter().position(|j| {
            tr.sections[*j]
                .heading
                .is_some_and(|th| tr.units[th].kind == level)
        });
        if let Some(pos) = found {
            sections[i] = Some(free.remove(pos));
        }
    }
    let mut units = vec![None; en.units.len()];
    let mut taken = vec![false; tr.units.len()];
    for (si, sj) in sections.iter().enumerate() {
        let Some(sj) = sj else { continue };
        let (ea, ta) = (&en.sections[si].units, &tr.sections[*sj].units);
        let local = align(ea.len(), ta.len(), |i, j| {
            unit_score(&en.units[ea[i]], &tr.units[ta[j]], ratio)
        });
        for (i, j) in local.iter().enumerate() {
            if let Some(j) = *j {
                units[ea[i]] = Some(ta[j]);
                taken[ta[j]] = true;
            }
        }
    }
    // A unit the translation moved (a reordered table row, a picture put
    // before the paragraph instead of after) is found by its literals
    // anywhere in the page.
    for (i, e) in en.units.iter().enumerate() {
        if units[i].is_some() {
            continue;
        }
        let best = tr
            .units
            .iter()
            .enumerate()
            .filter(|(j, t)| !taken[*j] && t.kind == e.kind)
            .map(|(j, t)| (j, jaccard(&e.toks, &t.toks)))
            .filter(|(_, score)| *score >= 0.3)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((j, _)) = best {
            units[i] = Some(j);
            taken[j] = true;
        }
    }
    // Items reordered inside a section without shared literals: the
    // leftovers of both sides pair up in order, and the checks below say
    // whether the pair really matches.
    for (si, sj) in sections.iter().enumerate() {
        let Some(sj) = sj else { continue };
        let left: Vec<usize> = en.sections[si]
            .units
            .iter()
            .copied()
            .filter(|i| units[*i].is_none())
            .collect();
        let mut right: Vec<usize> = tr.sections[*sj]
            .units
            .iter()
            .copied()
            .filter(|j| !taken[*j])
            .collect();
        for i in left {
            if let Some(pos) = right
                .iter()
                .position(|j| tr.units[*j].kind == en.units[i].kind)
            {
                let j = right.remove(pos);
                units[i] = Some(j);
                taken[j] = true;
            }
        }
    }
    // English paragraphs the translation joined into one: the extra one
    // shares the partner of a nearby unit of its section when that partner
    // is long enough for all of them.
    let section_of: Vec<usize> = {
        let mut v = vec![0; en.units.len()];
        for (si, sec) in en.sections.iter().enumerate() {
            for u in &sec.units {
                v[*u] = si;
            }
        }
        v
    };
    for i in 0..en.units.len() {
        let e = &en.units[i];
        if units[i].is_some() || matches!(e.kind, Kind::Code | Kind::Heading(_)) {
            continue;
        }
        let near = (1..=3)
            .flat_map(|d| [i.checked_sub(d), Some(i + d)])
            .flatten();
        for n in near {
            let (Some(neighbour), Some(j)) = (en.units.get(n), units.get(n).copied().flatten())
            else {
                continue;
            };
            if neighbour.kind != e.kind || section_of[n] != section_of[i] {
                continue;
            }
            let t = &tr.units[j];
            let mapped: usize = (0..en.units.len())
                .filter(|k| units[*k] == Some(j))
                .map(|k| en.units[k].len)
                .sum();
            let wanted = (mapped + e.len) as f64 * ratio;
            // Most of its literals are there (a placeholder may be translated).
            let literals: Vec<&Tok> = e
                .toks
                .iter()
                .filter(|t| match t {
                    Tok::Code(s) => !looks_like_prose(s),
                    Tok::Link(_) => true,
                    _ => false,
                })
                .collect();
            let found = literals.iter().filter(|tok| t.toks.contains(**tok)).count();
            let literals_in = found * 3 >= literals.len() * 2;
            if t.len as f64 >= 0.8 * wanted && literals_in {
                units[i] = Some(j);
                break;
            }
        }
    }
    // Each English unit is compared with its partner plus the unaligned
    // translated units right next to it (a paragraph split in two).
    let mut windows = vec![Vec::new(); en.units.len()];
    for (i, j) in units.iter().enumerate() {
        let Some(j) = *j else { continue };
        let mut window = vec![j];
        let mut k = j;
        while k > 0 && !taken[k - 1] && !matches!(tr.units[k - 1].kind, Kind::Heading(_)) {
            k -= 1;
            window.push(k);
        }
        let mut k = j + 1;
        while k < tr.units.len() && !taken[k] && !matches!(tr.units[k].kind, Kind::Heading(_)) {
            window.push(k);
            k += 1;
        }
        windows[i] = window;
    }
    PageAlignment {
        sections,
        units,
        windows,
    }
}

// ---- per-language check -----------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Gap,
    Possible,
}

struct Finding {
    level: Level,
    en_line: usize,
    tr_line: Option<usize>,
    kind: Kind,
    reasons: Vec<String>,
    excerpt: String,
}

struct PageReport {
    name: String,
    note: Option<String>,
    findings: Vec<Finding>,
}

struct LanguageReport {
    ratio: f64,
    kept_words: usize,
    pages: Vec<PageReport>,
}

impl LanguageReport {
    fn count(&self, level: Level) -> usize {
        self.pages
            .iter()
            .map(|p| {
                p.findings.iter().filter(|f| f.level == level).count()
                    + usize::from(level == Level::Gap && p.note.is_some())
            })
            .sum()
    }

    fn pages_with_gaps(&self) -> usize {
        self.pages
            .iter()
            .filter(|p| p.note.is_some() || p.findings.iter().any(|f| f.level == Level::Gap))
            .count()
    }

    fn markdown(&self, lang: &str, with_possible: bool) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "# User guide parity: {lang}\n");
        let _ = writeln!(
            s,
            "Generated by `cargo run -p xtask -- docs-parity --lang {lang}`. Each entry is an \
             English unit (docs/user/<page>, line L) that docs/user/{lang}/<page> seems to lack \
             or shorten, with the reasons. **Gap**: a strong signal (missing unit, literal or \
             image, text far shorter than usual) or two weaker ones. **Possible**: one weak \
             signal, often a free rewording.\n"
        );
        let _ = writeln!(
            s,
            "Usual length ratio {lang}/en: {:.2}; Latin words this language keeps: {}.\n",
            self.ratio, self.kept_words
        );
        let _ = writeln!(s, "| Page | Gaps | Possible |\n|---|---|---|");
        for p in &self.pages {
            let gaps = p.findings.iter().filter(|f| f.level == Level::Gap).count()
                + usize::from(p.note.is_some());
            let possible = p
                .findings
                .iter()
                .filter(|f| f.level == Level::Possible)
                .count();
            if gaps + possible > 0 {
                let _ = writeln!(s, "| {} | {gaps} | {possible} |", p.name);
            }
        }
        let _ = writeln!(
            s,
            "| **Total** | **{}** | **{}** |\n",
            self.count(Level::Gap),
            self.count(Level::Possible)
        );
        for p in &self.pages {
            let shown: Vec<&Finding> = p
                .findings
                .iter()
                .filter(|f| with_possible || f.level == Level::Gap)
                .collect();
            if shown.is_empty() && p.note.is_none() {
                continue;
            }
            let _ = writeln!(s, "## {}\n", p.name);
            if let Some(note) = &p.note {
                let _ = writeln!(s, "- **Gap** - {note}\n");
            }
            for f in shown {
                let level = match f.level {
                    Level::Gap => "Gap",
                    Level::Possible => "Possible",
                };
                let tr = match f.tr_line {
                    Some(l) => format!("{lang} L{l}"),
                    None => format!("no {lang} counterpart"),
                };
                let _ = writeln!(
                    s,
                    "- **{level}** - en L{} ({tr}), {}: {}\n",
                    f.en_line,
                    f.kind.label(),
                    f.reasons.join("; ")
                );
                for line in f.excerpt.lines() {
                    let _ = writeln!(s, "  > {line}");
                }
                s.push('\n');
            }
        }
        s
    }
}

/// How a language treats each token, learned from its aligned units.
#[derive(Default)]
struct Kept {
    /// token -> (English units having it, of which the translation has it)
    seen: HashMap<Tok, (usize, usize)>,
    /// Every code span anywhere in the translated pages.
    corpus_spans: HashSet<String>,
}

impl Kept {
    fn rate(&self, tok: &Tok) -> Option<(usize, f64)> {
        self.seen
            .get(tok)
            .map(|(n, k)| (*n, *k as f64 / (*n).max(1) as f64))
    }

    /// Whether a missing `tok` means missing text.
    fn expected(&self, tok: &Tok) -> bool {
        let rate = self.rate(tok);
        match tok {
            Tok::Word(_) => matches!(rate, Some((n, r)) if n >= 3 && r >= 0.9),
            Tok::Code(s) => {
                if matches!(rate, Some((n, r)) if n >= 3 && r < 0.5) {
                    return false;
                }
                // A span of UI words (a palette command, a label, a
                // placeholder) is translated in most languages: only asked
                // for when this language keeps it, somewhere and mostly.
                !looks_like_prose(s)
                    || self.corpus_spans.contains(s)
                        && !matches!(rate, Some((n, r)) if n >= 2 && r < 0.5)
            }
            Tok::Num(_) | Tok::Link(_) => !matches!(rate, Some((n, r)) if n >= 3 && r < 0.5),
        }
    }
}

fn looks_like_prose(span: &str) -> bool {
    // "Settings", "restore", "<language>", "✦ Name with AI",
    // "Activity Log: Clear the Application Log", "Fit All Columns...".
    let core = span
        .trim_start_matches("✦ ")
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches("...")
        .trim_end_matches('…');
    core.chars().any(char::is_alphabetic)
        && core
            .chars()
            .all(|c| c.is_alphabetic() || " :,'&()?!-".contains(c))
        && !core.starts_with('-')
}

fn window_toks<'a>(tr: &'a Page, window: &[usize]) -> HashSet<&'a Tok> {
    window
        .iter()
        .flat_map(|j| tr.units[*j].toks.iter())
        .collect()
}

fn check_language(docs: &Path, lang: &str, english: &[String]) -> LanguageReport {
    let mut loaded: Vec<(String, Page, Option<Page>)> = Vec::new();
    for name in english {
        let en = std::fs::read_to_string(docs.join(name)).unwrap_or_default();
        let tr = std::fs::read_to_string(docs.join(lang).join(name)).ok();
        loaded.push((name.clone(), Page::new(&en), tr.as_deref().map(Page::new)));
    }

    // The language's usual length ratio: median over pages.
    let mut ratios: Vec<f64> = loaded
        .iter()
        .filter_map(|(_, en, tr)| {
            let tr = tr.as_ref()?;
            let a: usize = en.units.iter().map(|u| u.len).sum();
            let b: usize = tr.units.iter().map(|u| u.len).sum();
            (a > 500).then(|| b as f64 / a as f64)
        })
        .collect();
    ratios.sort_by(|a, b| a.total_cmp(b));
    let ratio = ratios.get(ratios.len() / 2).copied().unwrap_or(1.0);

    let alignments: Vec<Option<PageAlignment>> = loaded
        .iter()
        .map(|(_, en, tr)| tr.as_ref().map(|tr| align_page(en, tr, ratio)))
        .collect();

    // Learn what the language keeps.
    let mut kept = Kept::default();
    for ((_, en, tr), al) in loaded.iter().zip(&alignments) {
        let (Some(tr), Some(al)) = (tr, al) else {
            continue;
        };
        for u in &tr.units {
            for t in &u.toks {
                if let Tok::Code(s) = t {
                    kept.corpus_spans.insert(s.clone());
                }
            }
        }
        for (i, e) in en.units.iter().enumerate() {
            if al.units[i].is_none() {
                continue;
            }
            let w = window_toks(tr, &al.windows[i]);
            for t in &e.toks {
                let entry = kept.seen.entry(t.clone()).or_default();
                entry.0 += 1;
                if w.contains(t) {
                    entry.1 += 1;
                }
            }
        }
    }
    let kept_words = kept
        .seen
        .keys()
        .filter(|t| matches!(t, Tok::Word(_)) && kept.expected(t))
        .count();

    let mut pages = Vec::new();
    for ((name, en, tr), al) in loaded.iter().zip(&alignments) {
        let (Some(tr), Some(al)) = (tr, al) else {
            pages.push(PageReport {
                name: name.clone(),
                note: Some(format!("docs/user/{lang}/{name} does not exist")),
                findings: Vec::new(),
            });
            continue;
        };
        pages.push(check_page(name, en, tr, al, &kept, ratio));
    }
    LanguageReport {
        ratio,
        kept_words,
        pages,
    }
}

fn check_page(
    name: &str,
    en: &Page,
    tr: &Page,
    al: &PageAlignment,
    kept: &Kept,
    ratio: f64,
) -> PageReport {
    let mut findings = Vec::new();
    let en_images: usize = en.units.iter().map(|u| u.images).sum();
    let tr_images: usize = tr.units.iter().map(|u| u.images).sum();
    let en_headings = en.sections.len() - 1;
    let tr_headings = tr.sections.len() - 1;
    let mut notes = Vec::new();
    if en_headings != tr_headings {
        notes.push(format!(
            "{en_headings} headings in English, {tr_headings} here"
        ));
    }
    if en_images > tr_images {
        notes.push(format!("{en_images} images in English, {tr_images} here"));
    }

    for (si, sec) in en.sections.iter().enumerate() {
        let Some(sj) = al.sections[si] else {
            let heading = sec
                .heading
                .map(|h| en.units[h].raw.clone())
                .unwrap_or_default();
            let excerpt: Vec<&str> = sec
                .units
                .iter()
                .map(|u| en.units[*u].raw.as_str())
                .collect();
            findings.push(Finding {
                level: Level::Gap,
                en_line: sec.heading.map_or(1, |h| en.units[h].line),
                tr_line: None,
                kind: Kind::Heading(0),
                reasons: vec![format!(
                    "whole section missing ({} units): {heading}",
                    sec.units.len()
                )],
                excerpt: truncate(&excerpt.join("\n\n"), 900),
            });
            continue;
        };
        // How many units of each section have a token: a literal that moved
        // to another unit of the same section is not missing.
        let en_count = presence(en, &sec.units);
        let tr_count = presence(tr, &tr.sections[sj].units);

        for &ui in &sec.units {
            let e = &en.units[ui];
            let Some(tj) = al.units[ui] else {
                if e.len < 4 && e.toks.is_empty() && e.kind != Kind::Code {
                    continue;
                }
                findings.push(Finding {
                    level: Level::Gap,
                    en_line: e.line,
                    tr_line: None,
                    kind: e.kind,
                    reasons: vec![format!("{} missing", e.kind.label())],
                    excerpt: truncate(&e.raw, 700),
                });
                continue;
            };
            let window = &al.windows[ui];
            let w = window_toks(tr, window);
            let mut strong = Vec::new();
            let mut weak = Vec::new();

            let mut missing: Vec<&Tok> = e
                .toks
                .iter()
                .filter(|t| !w.contains(t) && kept.expected(t))
                .filter(|t| tr_count.get(t).copied().unwrap_or(0) < en_count[t])
                .filter(|t| match t {
                    // The span may sit in prose form ("Ctrl+K" in a table cell).
                    Tok::Code(s) => !window.iter().any(|j| tr.units[*j].raw.contains(s.as_str())),
                    _ => true,
                })
                .collect();
            // A translated span (a UI label, a placeholder) shows up as a span
            // the English lacks: as many such spans as missing ones means the
            // spans were translated, not dropped.
            let extra_spans = w
                .iter()
                .filter(|t| matches!(t, Tok::Code(_)) && !e.toks.contains(*t))
                .count();
            let missing_spans = missing.iter().filter(|t| matches!(t, Tok::Code(_))).count();
            if missing_spans <= extra_spans {
                missing.retain(|t| !matches!(t, Tok::Code(_)));
            }
            missing.sort();
            let words: Vec<String> = missing
                .iter()
                .filter(|t| matches!(t, Tok::Word(_)))
                .map(|t| t.describe())
                .collect();
            let literals: Vec<String> = missing
                .iter()
                .filter(|t| matches!(t, Tok::Code(_) | Tok::Link(_)))
                .map(|t| t.describe())
                .collect();
            if !literals.is_empty() {
                strong.push(format!("missing {}", literals.join(", ")));
            }
            let numbers: Vec<String> = missing
                .iter()
                .filter(|t| matches!(t, Tok::Num(_)))
                .map(|t| t.describe())
                .collect();
            if !numbers.is_empty() {
                weak.push(format!("missing {}", numbers.join(", ")));
            }
            // One word alone is often a free rewording ("commit ids" as a
            // noun); several are a weak signal, never enough on their own.
            if words.len() >= 2 {
                weak.push(format!("missing kept {}", words.join(", ")));
            }

            // A picture moved to the next paragraph is still there.
            let t_images: usize = window.iter().map(|j| tr.units[*j].images).sum();
            if e.images > t_images && section_images(tr, sj) < section_images(en, si) {
                strong.push(format!("{} image(s) in English, {t_images} here", e.images));
            }

            if e.kind == Kind::Code {
                let lines: usize = window.iter().map(|j| tr.units[*j].code_lines).sum();
                if lines < e.code_lines {
                    weak.push(format!(
                        "{} code lines in English, {lines} here",
                        e.code_lines
                    ));
                }
            } else if e.len >= 60 {
                let t_len: usize = window.iter().map(|j| tr.units[*j].len).sum();
                let r = t_len as f64 / e.len as f64 / ratio;
                let t_sent: usize = window.iter().map(|j| tr.units[*j].sentences).sum();
                let fewer = e.sentences >= 2 && t_sent < e.sentences;
                if r < 0.5 && e.len >= 100 {
                    strong.push(format!("text {:.0}% of the usual length", r * 100.0));
                } else if r < 0.6 && e.len >= 80 {
                    weak.push(format!("text {:.0}% of the usual length", r * 100.0));
                }
                if fewer && (r < 0.85 || t_sent + 2 <= e.sentences) {
                    weak.push(format!(
                        "{} sentences in English, {t_sent} here",
                        e.sentences
                    ));
                }
            }

            let level = if !strong.is_empty() || weak.len() >= 2 {
                Level::Gap
            } else if !weak.is_empty() {
                Level::Possible
            } else {
                continue;
            };
            strong.extend(weak);
            findings.push(Finding {
                level,
                en_line: e.line,
                tr_line: Some(tr.units[tj].line),
                kind: e.kind,
                reasons: strong,
                excerpt: truncate(&e.raw, 700),
            });
        }
    }
    findings.sort_by_key(|f| (f.level, f.en_line));
    PageReport {
        name: name.to_string(),
        note: (!notes.is_empty()).then(|| notes.join("; ")),
        findings,
    }
}

fn section_images(page: &Page, section: usize) -> usize {
    page.sections[section]
        .units
        .iter()
        .map(|u| page.units[*u].images)
        .sum()
}

fn presence<'a>(page: &'a Page, units: &[usize]) -> HashMap<&'a Tok, usize> {
    let mut counts: HashMap<&Tok, usize> = HashMap::new();
    for u in units {
        for t in &page.units[*u].toks {
            *counts.entry(t).or_default() += 1;
        }
    }
    counts
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut s: String = text.chars().take(max).collect();
    s.push_str(" [...]");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_split_on_items_rows_and_fences() {
        let page = Page::new(
            "**English** · [Français](fr/x.md)\n\n# Title\n\nOne `a_b` line\nwrapped.\n\n\
             - item 1\n  more\n- item 2\n\n| k | v |\n|---|---|\n| `x` | 3 |\n\n```toml\nkey = 1\n```\n",
        );
        let kinds: Vec<Kind> = page.units.iter().map(|u| u.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Heading(1),
                Kind::Para,
                Kind::Item,
                Kind::Item,
                Kind::Row,
                Kind::Row,
                Kind::Code
            ]
        );
        assert!(page.units[1].toks.contains(&Tok::Code("a_b".into())));
        assert!(page.units[5].toks.contains(&Tok::Num("3".into())));
        assert_eq!(page.sections.len(), 2);
    }

    #[test]
    fn a_dropped_sentence_and_span_is_a_gap() {
        let en = Page::new(
            "# T\n\nFirst sentence here with `alpha_one` in it. Second sentence adds \
             `beta.two` and more words to make it long enough to be measured.\n\n- other\n",
        );
        let tr = Page::new("# T\n\nPremière phrase ici avec `alpha_one` dedans.\n\n- autre\n");
        let al = align_page(&en, &tr, 1.0);
        let report = check_page("x.md", &en, &tr, &al, &Kept::default(), 1.0);
        let gap = report
            .findings
            .iter()
            .find(|f| f.level == Level::Gap)
            .expect("a gap");
        assert!(
            gap.reasons.iter().any(|r| r.contains("beta.two")),
            "{:?}",
            gap.reasons
        );
    }

    #[test]
    fn a_missing_bullet_does_not_shift_the_others() {
        let en = Page::new("# T\n\n- `a` one\n- `b` two\n- `c` three\n");
        let tr = Page::new("# T\n\n- `a` un\n- `c` trois\n");
        let al = align_page(&en, &tr, 1.0);
        let report = check_page("x.md", &en, &tr, &al, &Kept::default(), 1.0);
        let lines: Vec<usize> = report.findings.iter().map(|f| f.en_line).collect();
        assert_eq!(lines, [4]);
    }
}
