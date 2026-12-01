//! Fitting a repository-relative path into a width by cutting its middle.
//!
//! A file row that does not fit used to be cut at the end, which hides the
//! one part of a path that names the file. Here the file name always stays:
//!
//! - the directory part gives way first, keeping as much of its leading
//!   directories as fits, then `…`, then `/name`
//!   (`desktop/crates/gitpoulpi-desktop/src/app/w…/commit.rs`);
//! - when the name alone does not fit, its own middle is cut and its
//!   extension kept (`very_long_na…me.rs`).
//!
//! Widths are display widths and nothing is split inside a grapheme cluster
//! (a wide CJK glyph, a base with its combining marks, a ZWJ emoji). The
//! terminal measures in cells ([`middle`]); a frontend with proportional text
//! passes its own measuring closure to [`middle_by`] and gets the same rule.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const ELLIPSIS: &str = "\u{2026}";

/// Display cells of `s`.
pub fn cells(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// `path` fitted into `max_cells` terminal cells (see the module docs). A path
/// that fits is returned unchanged; the result is never wider than
/// `max_cells` (`0` gives an empty string).
pub fn middle(path: &str, max_cells: usize) -> String {
    middle_by(path, max_cells as f32, &|s| cells(s) as f32)
}

/// [`middle`] with the caller's own measure: `measure(text)` is the width of
/// `text` in whatever unit `max_width` is in (cells, pixels). It is called on
/// whole candidate strings and must grow with the text.
pub fn middle_by(path: &str, max_width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(path) <= max_width {
        return path.to_string();
    }
    if measure(ELLIPSIS) > max_width {
        return String::new();
    }
    let split = path.rfind(['/', '\\']).map(|i| i + 1);
    let (dir, name) = match split {
        Some(i) if i < path.len() => path.split_at(i),
        // No directory, or a trailing separator (no name): cut it as one name.
        _ => return cut_name(path, max_width, measure),
    };
    if measure(name) > max_width {
        return cut_name(name, max_width, measure);
    }
    let sep = &dir[dir.len() - 1..];
    let head: Vec<&str> = dir[..dir.len() - 1].graphemes(true).collect();
    let build = |h: usize| format!("{}{ELLIPSIS}{sep}{name}", head[..h].concat());
    // The longest leading part of the directories that still fits.
    let (mut lo, mut hi) = (0, head.len());
    if measure(&build(0)) > max_width {
        // Not even `…/name`: the bare name is the best that fits.
        return name.to_string();
    }
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&build(mid)) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    build(lo)
}

/// One name cut in the middle, its extension kept.
fn cut_name(name: &str, max_width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(name) <= max_width {
        return name.to_string();
    }
    let g: Vec<&str> = name.graphemes(true).collect();
    let n = g.len();
    // ".rs": from the last dot that is not the first grapheme.
    let ext = g
        .iter()
        .rposition(|s| *s == ".")
        .filter(|i| *i > 0)
        .map_or(0, |i| n - i);
    let build =
        |h: usize, t: usize| format!("{}{ELLIPSIS}{}", g[..h].concat(), g[n - t..].concat());
    let mut t = ext;
    if measure(&build(1, t)) > max_width {
        // The extension leaves no room for a head: plain middle cut instead.
        t = 0;
    }
    let mut h = 0;
    if measure(&build(h, t)) > max_width {
        return ELLIPSIS.to_string();
    }
    // Grow the head and the tail in turn while they fit and something is cut.
    loop {
        let mut grew = false;
        if h + t < n - 1 && measure(&build(h + 1, t)) <= max_width {
            h += 1;
            grew = true;
        }
        if h + t < n - 1 && measure(&build(h, t + 1)) <= max_width {
            t += 1;
            grew = true;
        }
        if !grew {
            break;
        }
    }
    build(h, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> usize {
        cells(s)
    }

    #[test]
    fn fitting_path_is_unchanged() {
        assert_eq!(middle("src/main.rs", 11), "src/main.rs");
        assert_eq!(middle("src/main.rs", 40), "src/main.rs");
    }

    #[test]
    fn one_cell_short_cuts_the_directory_and_keeps_the_name() {
        let out = middle("src/main.rs", 10);
        assert_eq!(out, "s\u{2026}/main.rs");
        assert_eq!(w(&out), 10);
    }

    #[test]
    fn long_directories_keep_the_leading_part() {
        let p = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
        let out = middle(p, 50);
        assert!(
            out.starts_with("desktop/crates/gitpoulpi-desktop/src/"),
            "{out}"
        );
        assert!(out.ends_with("\u{2026}/commit.rs"), "{out}");
        assert_eq!(w(&out), 50);
    }

    #[test]
    fn name_that_barely_fits_loses_the_directory() {
        let out = middle("a/b/c/commit.rs", 10);
        assert_eq!(out, "commit.rs");
        assert_eq!(middle("a/b/c/commit.rs", 11), "\u{2026}/commit.rs");
        assert_eq!(middle("a/b/c/commit.rs", 12), "a\u{2026}/commit.rs");
    }

    #[test]
    fn name_longer_than_width_is_cut_in_the_middle_keeping_the_extension() {
        let out = middle("very_long_name_indeed.rs", 13);
        assert!(out.ends_with(".rs"), "{out}");
        assert!(out.contains('\u{2026}'));
        assert!(out.starts_with("very"), "{out}");
        assert_eq!(w(&out), 13);
        let out = middle("dir/sub/very_long_name_indeed.rs", 13);
        assert!(out.ends_with(".rs") && out.contains('\u{2026}'), "{out}");
        assert!(w(&out) <= 13);
    }

    #[test]
    fn no_directory_uses_the_name_rule() {
        let out = middle("abcdefghijkl", 7);
        assert_eq!(w(&out), 7);
        assert!(out.starts_with("abc") && out.ends_with("jkl"), "{out}");
    }

    #[test]
    fn dotfile_and_extensionless_names() {
        let out = middle(".gitignore_something_long", 10);
        assert!(w(&out) <= 10 && out.contains('\u{2026}'), "{out}");
        let out = middle("Makefile_with_long_name", 10);
        assert!(w(&out) <= 10, "{out}");
    }

    #[test]
    fn wide_characters_count_two_cells_and_are_never_split() {
        let p = "\u{6587}\u{6863}/\u{8bf4}\u{660e}/\u{6587}\u{4ef6}.md";
        assert_eq!(w(p), 4 + 1 + 4 + 1 + 4 + 3);
        for max in 1..=w(p) {
            let out = middle(p, max);
            assert!(w(&out) <= max, "{max}: {out}");
            assert!(!out.contains('\u{fffd}'));
        }
        // One cell short of a wide glyph: it is dropped whole.
        let out = middle("\u{6587}\u{6587}\u{6587}/a.rs", 8);
        assert!(w(&out) <= 8 && out.ends_with("/a.rs"), "{out}");
        let out = middle("\u{6587}\u{6587}\u{6587}\u{6587}.rs", 8);
        assert!(w(&out) <= 8 && out.ends_with(".rs"), "{out}");
    }

    #[test]
    fn combining_marks_stay_with_their_base() {
        let name = "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}.rs";
        for max in 1..=w(name) {
            let out = middle(name, max);
            assert!(w(&out) <= max, "{max}: {out}");
            // No mark is left without its base: it never follows the ellipsis
            // or starts the string.
            assert!(!out.starts_with('\u{301}'));
            assert!(!out.contains("\u{2026}\u{301}"), "{out}");
        }
    }

    #[test]
    fn tiny_widths_never_panic_and_never_overflow() {
        let paths = [
            "a/b.rs",
            "very/long/dir/name/file_name_long.txt",
            "noext",
            ".hidden",
            "trailing/",
            "",
            "\u{6587}\u{4ef6}.rs",
            "a\\b\\c.rs",
        ];
        for p in paths {
            for max in 0..=6 {
                let out = middle(p, max);
                assert!(w(&out) <= max, "{p:?} at {max}: {out:?}");
            }
        }
        assert_eq!(middle("abcdef", 0), "");
        assert_eq!(middle("abcdef", 1), "\u{2026}");
    }

    #[test]
    fn backslash_separators_work() {
        let out = middle("aaaa\\bbbb\\cccc.rs", 12);
        assert!(
            out.ends_with("\\cccc.rs") && out.contains('\u{2026}'),
            "{out}"
        );
        assert!(w(&out) <= 12);
    }

    #[test]
    fn custom_measure_follows_the_same_rule() {
        // Every grapheme is 10 units wide.
        let m = |s: &str| (s.graphemes(true).count() * 10) as f32;
        let out = middle_by("src/app/commit.rs", 120.0, &m);
        assert!(m(&out) <= 120.0, "{out}");
        assert!(
            out.ends_with("/commit.rs") && out.contains('\u{2026}'),
            "{out}"
        );
        assert_eq!(middle_by("src/a.rs", 80.0, &m), "src/a.rs");
    }
}
