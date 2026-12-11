//! `ui.author_tooltip_avatar`: resting the pointer on a Log row's Author cell
//! shows the author tooltip; with the setting on it carries the author's
//! picture (Kitty placeholder cells in the box beside the name and email),
//! with it off (the default) it is the one text line `name <email>` it always
//! was. The picture comes from the disk cache (`cache/avatars-v2` under the
//! temp config dir): no network. Same rules as `pty_ui.rs`.

mod common;

use std::time::{Duration, Instant};

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use sha2::{Digest, Sha256};

const STEP: Duration = Duration::from_secs(60);
const EMAIL: &str = "testkit@gitpoulpi.local";
const MESSAGE: &str = "the tooltip avatar commit";
/// Kitty's Unicode placeholder: a cell showing part of a picture.
const PLACEHOLDER: char = '\u{10EEEE}';

fn png() -> Vec<u8> {
    let (w, h) = (64u32, 64u32);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let data: Vec<u8> = (0..w * h).flat_map(|_| [40u8, 120, 200, 255]).collect();
        writer.write_image_data(&data).unwrap();
    }
    out
}

struct Run {
    term: xtask::pty::Terminal,
    author: String,
    _repo: FixtureRepo,
    _config: tempfile::TempDir,
}

/// `setting`: the `ui.author_tooltip_avatar` line, or `None` for the default.
fn launch(setting: Option<bool>, session: &str) -> Run {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit(MESSAGE)
        .unwrap()
        .build();
    let author = repo.git(&["log", "-1", "--format=%an"]).trim().to_string();
    let config = tempfile::tempdir().unwrap();
    let line = setting
        .map(|on| format!("author_tooltip_avatar = {on}\n"))
        .unwrap_or_default();
    std::fs::write(
        config.path().join("tui.toml"),
        format!("[ui]\navatars = \"author\"\nimage_protocol = \"kitty\"\n{line}"),
    )
    .unwrap();
    let cache = config.path().join("cache").join("avatars-v2");
    std::fs::create_dir_all(&cache).unwrap();
    let hash: String = Sha256::digest(EMAIL.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    std::fs::write(cache.join(format!("{hash}.img")), png()).unwrap();
    let term = common::launch(repo.root())
        .session(session)
        .config_dir(config.path())
        .size(200, 50)
        .terminal_image()
        .mouse_capture()
        .env("GITPOULPI_TERMINAL_CELL_PX", "9x21")
        .env("TERM", "xterm-kitty")
        .spawn();
    term.wait_for("the commit row", STEP, |s| s.contains(MESSAGE))
        .unwrap_or_else(|e| panic!("{e}"));
    Run {
        term,
        author,
        _repo: repo,
        _config: config,
    }
}

/// The tooltip's row holding the email, and the text of its box from the
/// left border to the email.
fn tooltip_lead(screen: &xtask::pty::Screen) -> Option<(u16, String)> {
    let (col, row) = screen.find(EMAIL)?;
    let mut lead = String::new();
    for c in (0..col).rev() {
        let text = &screen.cell(c, row)?.text;
        if text == "│" {
            break;
        }
        lead.insert_str(0, text);
    }
    Some((row, lead))
}

/// Rests the pointer on the author's name in the Log row until the email
/// shows and `ready` holds for the tooltip, re-entering the cell now and
/// then (a pointer that rested before the row was drawn has no tooltip
/// until it moves).
fn hover_author(
    run: &mut Run,
    ready: impl Fn(&xtask::pty::Screen) -> bool,
) -> Option<xtask::pty::Screen> {
    let deadline = Instant::now() + STEP;
    while Instant::now() < deadline {
        let screen = run.term.screen();
        // The Author cell cuts the name; the leftmost match on the row is
        // the Log's (the detail pane may share the screen line).
        let prefix: String = run.author.chars().take(6).collect();
        let at = screen
            .find_all(&prefix)
            .into_iter()
            .filter(|&(_, r)| screen.line(r).contains("the tooltip avatar"))
            .min();
        if let Some((col, row)) = at {
            run.term.move_to(0, 0).unwrap();
            run.term.move_to(col + 1, row).unwrap();
            run.term.move_to(col + 2, row).unwrap();
            let round = Instant::now() + Duration::from_millis(2500);
            while Instant::now() < round.min(deadline) {
                let screen = run.term.screen();
                if screen.contains(EMAIL) && ready(&screen) {
                    return Some(screen);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        } else {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    None
}

#[test]
#[cfg_attr(
    windows,
    ignore = "ConPTY repaints the kitty placeholder cells (U+10EEEE + combining marks) out of place, so the screen text is not the app's grid"
)]
fn the_author_tooltip_shows_the_avatar_when_the_setting_is_on() {
    let mut run = launch(Some(true), "pty-author-tip-avatar-on");
    let screen = hover_author(&mut run, |s| {
        tooltip_lead(s).is_some_and(|(_, lead)| lead.contains(PLACEHOLDER))
    });
    let text = run.term.text();
    let _ = run.term.stop();
    let screen = screen.unwrap_or_else(|| panic!("no avatar in the author tooltip\n{text}"));
    // The name above the email, beside the same picture box.
    let (row, _) = tooltip_lead(&screen).unwrap();
    assert!(
        screen.line(row - 1).contains(&run.author),
        "the name sits above the email\n{}",
        screen.text()
    );
    assert!(
        !screen.contains(&format!("<{EMAIL}>")),
        "not the text-only line\n{}",
        screen.text()
    );
}

/// The default and an explicit `false` alike: the text line, no picture.
#[test]
fn the_author_tooltip_is_text_only_when_the_setting_is_off() {
    for (setting, session) in [
        (None, "pty-author-tip-avatar-default"),
        (Some(false), "pty-author-tip-avatar-off"),
    ] {
        let mut run = launch(setting, session);
        let line = format!("{} <{EMAIL}>", run.author);
        let screen = hover_author(&mut run, |s| s.contains(&line));
        let text = run.term.text();
        let _ = run.term.stop();
        let screen = screen.unwrap_or_else(|| panic!("{setting:?}: no author tooltip\n{text}"));
        let (_, lead) = tooltip_lead(&screen).unwrap();
        assert!(
            !lead.contains(PLACEHOLDER),
            "{setting:?}: a picture in the tooltip: {lead:?}\n{}",
            screen.text()
        );
    }
}
