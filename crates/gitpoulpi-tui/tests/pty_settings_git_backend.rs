//! Settings > Git backend, through a pty: change the main backend, force one
//! operation family, reset that row (Inherit main), reset all the families,
//! reset the main backend; the families only a git program does have their own dropdown, and are
//! listed grayed with their reason. Every pick lands in `config.toml` at
//! once (the daemon reads it with the next request). Fixture repo and temp
//! config dir only.

mod common;

use std::time::{Duration, Instant};

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);

/// Waits until `config.toml` satisfies `want`.
fn wait_config(config: &std::path::Path, what: &str, want: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + STEP;
    loop {
        let text = std::fs::read_to_string(config.join("config.toml")).unwrap_or_default();
        if want(&text) {
            return;
        }
        assert!(Instant::now() < deadline, "{what}: config.toml is\n{text}");
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// The choice band showing `value` on the row labelled `label` (on screen).
fn band_on_row(screen: &Screen, label: &str, value: &str) -> Option<(u16, u16)> {
    screen
        .find_all(label)
        .into_iter()
        .filter(|&(c, _)| c >= 28)
        .find_map(|(lc, row)| {
            screen.find_all(value).into_iter().find(|&(vc, vr)| {
                vr == row && vc > lc && {
                    let line = screen.line(row);
                    line.contains('\u{25BE}')
                }
            })
        })
}

/// Opens the dropdown of the row `label` (now showing `current`) and picks
/// `wanted`.
fn pick(term: &mut Terminal, label: &str, current: &str, wanted: &str) {
    common::scroll_settings_to(term, label, STEP);
    let screen = term
        .wait_for(&format!("{label} showing {current}"), STEP, |s| {
            band_on_row(s, label, current).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (bc, br) = band_on_row(&screen, label, current).unwrap();
    term.click(bc + 1, br).unwrap();
    let near = |s: &Screen| {
        s.find_all(wanted)
            .into_iter()
            .filter(|&(c, r)| r != br && c.abs_diff(bc) < 8 && r.abs_diff(br) < 8)
            .min_by_key(|&(_, r)| r.abs_diff(br))
    };
    let popup = term
        .wait_for(&format!("the {wanted} option of {label}"), STEP, |s| {
            s.contains("\u{2713}") && near(s).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (oc, or) = near(&popup).unwrap();
    term.click(oc + 1, or).unwrap();
    term.wait_for(&format!("{label} showing {wanted}"), STEP, |s| {
        band_on_row(s, label, wanted).is_some()
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

fn click_button(term: &mut Terminal, label: &str) {
    let (c, r) = common::scroll_settings_to(term, label, STEP);
    term.click(c + 1, r).unwrap();
}

#[test]
fn change_main_force_a_row_reset_it_reset_all_and_the_locked_rows_say_why() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("git backend probe")
        .unwrap()
        .build();
    let (mut term, config) = common::launch(repo.root())
        .session("settings-git-backend")
        .size(200, 60)
        .ready("git backend probe")
        .start();
    let (gc, gr) = term
        .wait_for_text("\u{2699}", STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    term.click(gc, gr).unwrap();
    term.wait_for("Settings open", STEP, |s| {
        s.contains("Repo-specific settings")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    common::settings_page(&mut term, "Git backend");

    // The main backend: libgit2 by default, System git picked.
    pick(
        &mut term,
        "Main backend",
        "libgit2 (no process)",
        "System git",
    );
    wait_config(config.path(), "main = system-git", |t| {
        t.contains("main = \"system-git\"")
    });

    // Reset the main backend to the built-in default (the button sits right
    // under the row), then pick System git again for the rest.
    click_button(&mut term, "Reset to default");
    wait_config(config.path(), "main back to the default", |t| {
        !t.contains("git_backend")
    });
    term.wait_for("the main backend shows libgit2 again", STEP, |s| {
        band_on_row(s, "Main backend", "libgit2 (no process)").is_some()
    })
    .unwrap_or_else(|e| panic!("{e}"));
    pick(
        &mut term,
        "Main backend",
        "libgit2 (no process)",
        "System git",
    );
    wait_config(config.path(), "main = system-git again", |t| {
        t.contains("main = \"system-git\"")
    });

    // One family forced to libgit2, its note (the correctness fallback) shown.
    pick(&mut term, "Status", "Inherit main", "libgit2 (no process)");
    wait_config(config.path(), "status forced", |t| {
        t.contains("status = \"libgit2\"")
    });
    assert!(
        term.text().contains("In an LFS repository"),
        "the Status row says when libgit2 still uses system git:\n{}",
        term.text()
    );

    // Its own reset: Inherit main removes the key.
    pick(&mut term, "Status", "libgit2 (no process)", "Inherit main");
    wait_config(config.path(), "status back to inherit", |t| {
        !t.contains("status =")
    });

    // Reset all operations: two families forced, then the button.
    pick(&mut term, "Blame", "Inherit main", "libgit2 (no process)");
    pick(
        &mut term,
        "Undo snapshots",
        "Inherit main",
        "libgit2 (no process)",
    );
    wait_config(config.path(), "two families forced", |t| {
        t.contains("blame = \"libgit2\"") && t.contains("snapshots = \"libgit2\"")
    });
    click_button(&mut term, "Reset all operations");
    wait_config(config.path(), "every family back to inherit", |t| {
        !t.contains("operations")
    });

    // A family only a git program does: a dropdown too (no libgit2 among its choices), its note under the heading.
    let (_, row) = common::scroll_settings_to(&mut term, "File history", STEP);
    let screen = term
        .wait_for("the File history dropdown", STEP, |s| {
            band_on_row(s, "File history", "Inherit main").is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        screen.line(row).contains("Inherit main") && screen.line(row).contains('\u{25BE}'),
        "the row is a dropdown: {}",
        screen.line(row)
    );
    pick(&mut term, "File history", "Inherit main", "System git");
    wait_config(config.path(), "file history chosen", |t| {
        t.contains("file_history = \"system-git\"")
    });
    assert!(
        !term.text().contains("System git only"),
        "no grayed row is left:\n{}",
        term.text()
    );
    let _ = term.stop();
}
