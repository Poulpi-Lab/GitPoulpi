//! Word wrap by display cells, the one every help text, dialog and notice of
//! the terminal UI goes through.
//!
//! A line breaks at a space, or between two characters when one of them is
//! Chinese or Japanese (those languages put no space between words). Korean
//! does, so its words stay whole like Latin ones. Closing punctuation never
//! starts a line and an opening bracket never ends one, unless there is no
//! other place to cut. A word wider than the line is cut at the column, so no
//! line is ever wider than asked and no character is ever dropped: only the
//! blanks a line breaks at are left out.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// `text` in lines of at most `width` cells. Runs of blanks and line breaks
/// count as one space (a no-break space stays inside its word); an empty text
/// has no line, and width 0 (nothing measured yet) wraps nothing.
pub fn wrap_words(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    wrap_hanging(text, width, width)
}

/// [`wrap_words`] for a text whose own spacing means something (a name, two
/// spaces, a remark): blanks inside a line stay as they are.
pub fn wrap_spaced(text: &str, width: usize) -> Vec<String> {
    ranges(text, width, width)
        .into_iter()
        .map(|r| text[r].to_string())
        .collect()
}

/// [`wrap_words`] with `first` cells on the first line and `rest` on the others.
pub fn wrap_hanging(text: &str, first: usize, rest: usize) -> Vec<String> {
    let text = one_spaced(text);
    ranges(&text, first, rest)
        .into_iter()
        .map(|r| text[r].to_string())
        .collect()
}

/// At most `max` lines of [`wrap_words`]. When there are more, the last one
/// is filled and ends in an ellipsis: a cut text says that it is cut.
pub fn wrap_at_most(text: &str, width: usize, max: usize) -> Vec<String> {
    let text = one_spaced(text);
    let width = width.max(1);
    let mut lines = ranges(&text, width, width);
    let cut = lines.len() > max;
    lines.truncate(max);
    let mut out: Vec<String> = lines.iter().map(|r| text[r.clone()].to_string()).collect();
    if let (true, Some(range), Some(last)) = (cut, lines.last(), out.last_mut()) {
        last.clear();
        let mut used = 1;
        for glyph in text[range.start..].graphemes(true) {
            used += glyph.width();
            if used > width {
                break;
            }
            last.push_str(glyph);
        }
        last.truncate(last.trim_end().len());
        last.push('\u{2026}');
    }
    out
}

/// `text` with every run of blanks as one space and none at the ends.
pub fn one_spaced(text: &str) -> String {
    text.split(is_blank_char)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The byte range of each line of `text`, which is one line itself (see
/// [`one_spaced`]). What lies between two ranges is the blanks the line broke
/// at, and nothing when it broke between two characters.
pub fn ranges(text: &str, first: usize, rest: usize) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut limit = first.max(1);
    let glyphs: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
    let n = glyphs.len();
    let at = |i: usize| glyphs.get(i).map_or(text.len(), |g| g.0);
    let blank = |i: usize| glyphs[i].1.chars().all(is_blank_char);

    let mut start = 0;
    while start < n && blank(start) {
        start += 1;
    }
    let mut used = 0;
    // The last allowed break of the line: where it ends, where the next starts.
    let mut brk: Option<(usize, usize)> = None;
    // The last glyph that is not a blank.
    let mut prev: Option<usize> = None;
    let mut i = start;
    while i < n {
        let w = glyphs[i].1.width();
        if blank(i) {
            used += w;
            i += 1;
            continue;
        }
        if let Some(p) = prev {
            if may_break(glyphs[p].1, glyphs[i].1, i > p + 1) {
                brk = Some((p + 1, i));
            }
        }
        if used + w > limit && i > start {
            let (end, next) = brk.unwrap_or_else(|| hard_cut(&glyphs, start, i));
            let end = (start + 1..=end)
                .rev()
                .find(|&e| !blank(e - 1))
                .unwrap_or(end);
            out.push(at(start)..at(end));
            limit = rest.max(1);
            start = next;
            i = next;
            used = 0;
            brk = None;
            prev = None;
            continue;
        }
        used += w;
        prev = Some(i);
        i += 1;
    }
    if let Some(p) = prev {
        out.push(at(start)..at(p + 1));
    }
    out
}

/// Where to cut a run with no allowed break, whose glyph `i` is past the
/// edge: at the edge, or a little before it so that no closing punctuation
/// starts the next line.
fn hard_cut(glyphs: &[(usize, &str)], start: usize, i: usize) -> (usize, usize) {
    let fits = |k: &usize| {
        let (a, b) = (glyphs[*k - 1].1, glyphs[*k].1);
        !starts_no_line(b) && !ends_no_line(a) && !b.chars().all(is_blank_char)
    };
    let cut = (start + 1..=i).rev().find(fits).unwrap_or(i);
    (cut, cut)
}

/// Whether a line may break between `a` and `b`, `spaced` when blanks
/// separate them.
fn may_break(a: &str, b: &str, spaced: bool) -> bool {
    if spaced {
        // A space next to full-width punctuation does not free it.
        let glued = is_ideographic(b) && starts_no_line(b) || is_ideographic(a) && ends_no_line(a);
        return !glued;
    }
    (is_ideographic(a) || is_ideographic(b)) && !starts_no_line(b) && !ends_no_line(a)
}

fn is_blank_char(c: char) -> bool {
    c.is_ascii_whitespace()
}

/// Chinese and Japanese characters and full-width forms: text that wraps
/// between any two characters. Hangul is not in it.
fn is_ideographic(glyph: &str) -> bool {
    glyph.chars().next().is_some_and(|c| {
        matches!(c,
            '\u{2E80}'..='\u{312F}'
            | '\u{3190}'..='\u{A4CF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE4F}'
            | '\u{FF01}'..='\u{FF9F}'
            | '\u{FFE0}'..='\u{FFE6}'
            | '\u{20000}'..='\u{3FFFF}')
    })
}

/// Closing punctuation and marks that belong to the character before them.
const NO_LINE_START: &str = "!%),-./:;?]}\"'`»·›’”‥…‰℃、。〉》」』】〕〗〙〛〜〟\
    々〻ゝゞ・ーヽヾ゛゜ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ\
    ！％），．／：；？］｝｠～｡｣､･ｰ";

/// Opening brackets and quotes, and signs that belong to what follows.
const NO_LINE_END: &str = "([{\"'`$#@«‹‘“„〈《「『【〔〖〘〚〝（［｛｟｢￥＄＃";

fn starts_no_line(glyph: &str) -> bool {
    // The dashes too (U+2010 to U+2015).
    glyph
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '\u{2010}'..='\u{2015}') || NO_LINE_START.contains(c))
}

fn ends_no_line(glyph: &str) -> bool {
    glyph
        .chars()
        .next()
        .is_some_and(|c| NO_LINE_END.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_i18n::{override_lang, Lang};

    /// Every message of every catalog, resolved in its language.
    fn catalog_texts() -> Vec<(Lang, &'static str, String)> {
        use gitpoulpi_i18n::catalog::{render_arg, ARG_KEYS, PLAIN_KEYS};
        let mut out = Vec::new();
        for lang in Lang::ALL {
            let _lang = override_lang(lang);
            for (key, m) in PLAIN_KEYS {
                out.push((lang, *key, m.get().to_string()));
            }
            for a in ARG_KEYS {
                let args: Vec<&dyn std::fmt::Display> = a
                    .params
                    .iter()
                    .map(|_| &"src/main.rs" as &dyn std::fmt::Display)
                    .collect();
                out.push((
                    lang,
                    a.key,
                    render_arg(a.index, a.plural.then_some(5), &args),
                ));
            }
        }
        out
    }

    /// `lines` give `text` back: only a single space may be missing, and only
    /// between two lines.
    fn gives_back(text: &str, lines: &[String]) -> bool {
        let mut rest = text;
        for (n, line) in lines.iter().enumerate() {
            if n > 0 {
                rest = rest.strip_prefix(' ').unwrap_or(rest);
            }
            match rest.strip_prefix(line.as_str()) {
                Some(r) => rest = r,
                None => return false,
            }
        }
        rest.is_empty()
    }

    #[test]
    fn every_catalog_text_survives_wrapping_at_every_width() {
        let texts = catalog_texts();
        assert!(texts.len() > 50_000, "{}", texts.len());
        for (lang, key, text) in &texts {
            let whole = one_spaced(text);
            for width in [8, 13, 36, 65, 100] {
                let lines = wrap_words(text, width);
                assert!(
                    gives_back(&whole, &lines),
                    "{lang:?} {key} at {width}: {lines:#?}"
                );
                for line in &lines {
                    assert!(line.width() <= width, "{lang:?} {key} at {width}: {line:?}");
                    assert_eq!(line.trim_matches(' '), line, "{lang:?} {key} at {width}");
                }
                if lines.len() <= 1 {
                    break;
                }
            }
        }
    }

    #[test]
    fn no_catalog_line_starts_with_closing_or_ends_with_opening_punctuation() {
        for (lang, key, text) in catalog_texts() {
            if !matches!(lang, Lang::ZhCn | Lang::Ja) {
                continue;
            }
            for width in [20, 36, 65, 100] {
                let lines = wrap_words(&text, width);
                for pair in lines.windows(2) {
                    let end = pair[0].chars().next_back().unwrap();
                    let start = pair[1].chars().next().unwrap();
                    assert!(
                        !"，。、）」』】》：；！？ー".contains(start),
                        "{lang:?} {key} at {width}: {lines:#?}"
                    );
                    assert!(
                        !"（「『【《".contains(end),
                        "{lang:?} {key} at {width}: {lines:#?}"
                    );
                }
            }
        }
    }

    #[test]
    fn chinese_and_japanese_break_between_characters() {
        assert_eq!(wrap_words("你发往托管平台", 6), ["你发往", "托管平", "台"]);
        assert_eq!(
            wrap_words("使用 GitHub App 的名称", 12),
            ["使用 GitHub", "App 的名称"]
        );
        assert_eq!(wrap_words("请看abcdef", 8), ["请看", "abcdef"]);
        assert_eq!(wrap_words("ファイル", 5), ["ファ", "イル"]);
    }

    #[test]
    fn korean_and_latin_words_stay_whole() {
        assert_eq!(
            wrap_words("저장소 설정을 엽니다", 9),
            ["저장소", "설정을", "엽니다"]
        );
        assert_eq!(wrap_words("aaa bbb ccc", 7), ["aaa bbb", "ccc"]);
        assert_eq!(wrap_words("a\u{a0}b c", 3), ["a\u{a0}b", "c"]);
    }

    #[test]
    fn punctuation_stays_with_its_character() {
        // The comma would be the first glyph of line two: its character goes
        // down with it.
        assert_eq!(wrap_words("一二三，四", 6), ["一二", "三，四"]);
        assert_eq!(wrap_words("一二（三）", 6), ["一二", "（三）"]);
        assert_eq!(wrap_words("abcdef。", 6), ["abcde", "f。"]);
        // Nowhere else to cut: nothing is lost all the same.
        assert_eq!(wrap_words("））））", 4), ["））", "））"]);
    }

    #[test]
    fn a_word_wider_than_the_line_is_cut_and_a_glyph_never_is() {
        assert_eq!(wrap_words("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap_words("xy abcdefgh", 4), ["xy", "abcd", "efgh"]);
        assert_eq!(wrap_words("中文", 1), ["中", "文"]);
        assert_eq!(wrap_words("e\u{301}e\u{301}", 1), ["e\u{301}", "e\u{301}"]);
        assert_eq!(wrap_words("", 5), Vec::<String>::new());
        assert_eq!(wrap_words("abc  def", 0), ["abc  def"]);
    }

    #[test]
    fn a_cut_text_ends_in_an_ellipsis() {
        assert_eq!(wrap_at_most("aaa bbb ccc", 7, 2), ["aaa bbb", "ccc"]);
        assert_eq!(wrap_at_most("aaa bbb ccc", 7, 1), ["aaa bb\u{2026}"]);
        assert_eq!(wrap_at_most("一二三四", 4, 1), ["一\u{2026}"]);
    }

    #[test]
    fn spacing_inside_a_line_is_kept_on_request() {
        assert_eq!(wrap_spaced("origin  (ssh) ok", 13), ["origin  (ssh)", "ok"]);
        assert_eq!(wrap_words("origin  (ssh) ok", 13), ["origin (ssh)", "ok"]);
    }

    #[test]
    fn the_first_line_may_have_its_own_width() {
        assert_eq!(wrap_hanging("aaa bbb", 3, 10), ["aaa", "bbb"]);
        assert_eq!(wrap_hanging("一二三四五", 4, 6), ["一二", "三四五"]);
    }
}
