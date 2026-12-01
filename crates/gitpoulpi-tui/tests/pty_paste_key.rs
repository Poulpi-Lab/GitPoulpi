//! `Ctrl+V` and `Shift+Insert` that reach the app as keys (a terminal with the
//! kitty keyboard protocol on, WezTerm on Windows) paste the clipboard into
//! every text input, not only the editor: Settings > Integrations' token
//! field, a dialog's field, the command palette, the commit summary. The
//! clipboard is the in-memory test clipboard (`GITPOULPI_CLIPBOARD=memory`,
//! seeded by `GITPOULPI_CLIPBOARD_SEED`), never the real one.
//!
//! The token field shows what it holds (it is a plain field); what must not
//! happen is an echo of it anywhere else: a second copy on the screen (status
//! line, a toast) or a line in the application log.
//!
//! Same rules as `pty_ui.rs`: nothing located by a hard-coded coordinate,
//! temp config dir and fixture repository.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);
const TOKEN: &str = "ghp_SECRETTOKEN123";

/// `Ctrl+V` as the kitty keyboard protocol sends it (`CSI 118 ; 5 u`). On
/// Windows the console (ConPTY) has no such protocol: it drops the ESC and
/// types the rest (`[118;5u`) as text, and the application never asks for it
/// (the console API reports keys as records). A terminal there delivers
/// `Ctrl+V` as the control character, so that is what the harness sends.
const CTRL_V_KITTY: &str = if cfg!(windows) {
    CTRL_V_LEGACY
} else {
    "\x1b[118;5u"
};
/// `Ctrl+V` as a legacy terminal sends it: the control character.
const CTRL_V_LEGACY: &str = "\x16";
/// `Shift+Insert` (`CSI 2 ; 2 ~`), the same in both encodings.
const SHIFT_INSERT: &str = "\x1b[2;2~";

fn fixture() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "initial commit")
        .unwrap()
        .write_worktree("a.txt", b"one\ntwo\n")
        .unwrap()
        .stage("a.txt")
        .unwrap()
        .build()
}

fn launch(repo: &FixtureRepo, session: &str, clipboard: &str) -> (Terminal, tempfile::TempDir) {
    common::launch(repo.root())
        .session(session)
        .size(120, 60)
        .env("GITPOULPI_CLIPBOARD", "memory")
        .env("GITPOULPI_CLIPBOARD_SEED", clipboard)
        .ready_when("the fixture loaded", |s| {
            s.contains("initial commit") && s.contains("// WIP")
        })
        .start()
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

/// Every file under `dir` that contains `needle`.
fn files_containing(dir: &Path, needle: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if std::fs::read(&p)
                .is_ok_and(|b| count(&String::from_utf8_lossy(&b), needle) > 0)
            {
                found.push(p.display().to_string());
            }
        }
    }
    found
}

/// Settings > Integrations with the add-profile form open (token field
/// focused, empty).
fn open_token_form(term: &mut Terminal) {
    let (c, r) = term.wait_for_text("\u{2699}", STEP).unwrap();
    term.click(c, r).unwrap();
    term.wait_for("Settings open", STEP, |s| {
        s.contains("Repo-specific settings")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    common::settings_page(term, "Integrations");
    let (c, r) = term
        .wait_for_text("+ Add profile", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c + 1, r).unwrap();
    term.wait_for("the token field", STEP, |s| {
        s.contains("Personal access token") && s.contains("Generate a token")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// The key reaches the token field; the secret is on the screen once (the
/// field) and in no file of the config dir (the application log included).
fn token_paste(session: &str, keys: &str) {
    let repo = fixture();
    let (mut term, config) = launch(&repo, session, TOKEN);
    open_token_form(&mut term);
    assert_eq!(count(&term.text(), TOKEN), 0, "{}", term.text());
    term.send_text(keys).unwrap();
    term.wait_for("the token in its field", STEP, |s| s.contains(TOKEN))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Let any status message or toast settle before looking for an echo.
    std::thread::sleep(Duration::from_millis(600));
    let screen = term.text();
    assert_eq!(count(&screen, TOKEN), 1, "echoed on screen:\n{screen}");
    term.stop().unwrap();
    let leaked = files_containing(config.path(), TOKEN);
    assert!(leaked.is_empty(), "the token is in {leaked:?}");
}

#[test]
fn ctrl_v_kitty_encoding_pastes_into_the_token_field() {
    token_paste("pty-paste-key-token-kitty", CTRL_V_KITTY);
}

#[test]
fn ctrl_v_legacy_byte_pastes_into_the_token_field() {
    token_paste("pty-paste-key-token-legacy", CTRL_V_LEGACY);
}

#[test]
fn shift_insert_pastes_into_the_token_field() {
    token_paste("pty-paste-key-token-shift-insert", SHIFT_INSERT);
}

/// A terminal that sends the key and a bracketed paste for one gesture
/// pastes once.
#[test]
#[cfg_attr(
    windows,
    ignore = "ConPTY delivers no bracketed paste (it drops the ESC), so there is no second paste to dedupe"
)]
fn a_key_and_a_bracketed_paste_of_the_same_text_paste_once() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-paste-key-once", TOKEN);
    open_token_form(&mut term);
    term.send_text(&format!("{CTRL_V_KITTY}\x1b[200~{TOKEN}\x1b[201~"))
        .unwrap();
    term.wait_for("the token in its field", STEP, |s| s.contains(TOKEN))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    std::thread::sleep(Duration::from_millis(600));
    let screen = term.text();
    assert_eq!(count(&screen, TOKEN), 1, "pasted twice:\n{screen}");
    assert_eq!(count(&screen, &format!("{TOKEN}{TOKEN}")), 0);
    term.stop().unwrap();
}

/// A dialog's field: the new-branch name prompt takes the clipboard, and
/// Enter creates exactly that branch.
#[test]
fn ctrl_v_pastes_into_a_dialog_field() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-paste-key-dialog", "pb-1");
    term.send_keys("C-g").unwrap();
    term.wait_for_text("Ctrl+G:", STEP).unwrap();
    term.send_text("b").unwrap();
    term.wait_for("the branch-name prompt", STEP, |s| {
        s.contains("enter b") || s.contains("New branch name")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_text(CTRL_V_KITTY).unwrap();
    term.wait_for("the pasted name in the prompt", STEP, |s| {
        s.contains("pb-1")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Enter").unwrap();
    for _ in 0..300 {
        if common::git(repo.root(), &["branch", "--list", "pb-1"])
            .trim()
            .ends_with("pb-1")
        {
            term.stop().unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the pasted branch was never created:\n{}", term.text());
}

/// The command palette's filter narrows like typing does, from either key.
#[test]
fn ctrl_v_and_shift_insert_paste_into_the_palette() {
    for (session, keys) in [
        ("pty-paste-key-palette-ctrl", CTRL_V_KITTY),
        ("pty-paste-key-palette-legacy", CTRL_V_LEGACY),
        ("pty-paste-key-palette-shift", SHIFT_INSERT),
    ] {
        let repo = fixture();
        let (mut term, _config) = launch(&repo, session, "Toggle Help");
        term.send_keys("C-p").unwrap();
        term.wait_for_text("Command Palette", STEP).unwrap();
        term.send_text(keys).unwrap();
        term.wait_for("the palette narrowed to one row", STEP, |s| {
            s.contains("Command Palette (1/") && s.contains("View: Toggle Help Overlay")
        })
        .unwrap_or_else(|e| panic!("{session}: {e}\n{}", term.text()));
        term.stop().unwrap();
    }
}

/// A multi-line clipboard into the single-line commit summary does what the
/// bracketed paste does there: the text lands, the line break is dropped.
#[test]
fn a_multi_line_clipboard_into_the_summary_loses_its_line_break() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-paste-key-summary", "pasted subject\nrest");
    term.send_keys("c").unwrap();
    term.wait_for("the Summary field focused", STEP, |s| {
        s.contains("Staged Files") && !s.contains("// WIP")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_text(CTRL_V_KITTY).unwrap();
    term.wait_for("the pasted text in the summary", STEP, |s| {
        s.contains("pasted subjectrest")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

/// The Activity Log's filter box (a modal over everything, with its own key
/// handling) takes the key and a bracketed paste, one line.
#[test]
fn the_activity_log_filter_takes_ctrl_v_and_a_bracketed_paste() {
    let mut cases = vec![("pty-paste-key-activity-key", CTRL_V_KITTY.to_string())];
    // ConPTY delivers no bracketed paste (it drops the ESC).
    if !cfg!(windows) {
        cases.push((
            "pty-paste-key-activity-bracketed",
            "\x1b[200~zz-no-such-line\x1b[201~".to_string(),
        ));
    }
    for (session, keys) in cases {
        let repo = fixture();
        let (mut term, _config) = launch(&repo, session, "zz-no-such-line");
        term.send_keys("C-n").unwrap();
        term.send_text("A").unwrap();
        term.wait_for("the Activity Log by its key", STEP, |s| {
            s.contains("Activity Log")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
        term.send_keys("Tab").unwrap();
        term.wait_for("the application log lines", STEP, |s| {
            s.contains("gitpoulpi-tui starting")
        })
        .unwrap_or_else(|e| panic!("{session}: {e}\n{}", term.text()));
        term.send_text("/").unwrap();
        term.send_text(&keys).unwrap();
        term.wait_for("the pasted filter hiding every line", STEP, |s| {
            s.contains("zz-no-such-line") && !s.contains("gitpoulpi-tui starting")
        })
        .unwrap_or_else(|e| panic!("{session}: {e}\n{}", term.text()));
        term.stop().unwrap();
    }
}

/// The help overlay's filter.
#[test]
fn the_help_filter_takes_shift_insert() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-paste-key-help", "palette");
    term.send_text("?").unwrap();
    term.wait_for("the help overlay", STEP, |s| s.contains("Keybindings - "))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("M-2").unwrap();
    term.wait_for_stable(Duration::from_millis(300), STEP)
        .unwrap();
    term.send_text(SHIFT_INSERT).unwrap();
    term.wait_for("the pasted filter narrowing the tab", STEP, |s| {
        s.contains("filter \"palette\"") && !s.contains("Shortcut prefixes")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

/// The Home tab's repository search.
#[test]
fn the_home_search_takes_ctrl_v() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-paste-key-home", "needle-zz");
    term.send_keys("C-o").unwrap();
    term.wait_for("the Home tab", STEP, |s| {
        s.contains("Repository Management")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("/").unwrap();
    term.send_text(CTRL_V_KITTY).unwrap();
    term.wait_for("the pasted search", STEP, |s| {
        s.contains("needle-zz") && s.contains("Enter open best match")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}
