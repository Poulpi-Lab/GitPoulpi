//! Settings > Launcher: the command alias and "Add GitPoulpi to
//! PATH" rows. HOME, XDG_* and the config directory point at scratch
//! directories, so nothing here can reach the real `~/.local/bin` or the real
//! shell startup files.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const MESSAGE: &str = "alias probe commit";

/// The "Alias status" row's value is `value` (the shortcut rows around it
/// also say "not created").
fn alias_status_is(screen: &str, value: &str) -> bool {
    screen.lines().any(|l| {
        // Label column, then value column: `Alias status    created`.
        l.find("Alias status").is_some_and(|i| {
            l[i + "Alias status".len()..].trim_matches(|c: char| c == ' ' || c == '\u{2502}')
                == value
        })
    })
}

fn palette(term: &mut Terminal, query: &str, entry: &str) {
    term.send_keys("C-p").unwrap();
    term.send_text(query).unwrap();
    term.wait_for("the palette entry", STEP, |s| s.contains(entry))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
}

fn wait_until(what: &str, term: &Terminal, ok: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + STARTUP;
    while !ok() {
        assert!(
            std::time::Instant::now() < deadline,
            "{what}\n{}",
            term.text()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn create_gp_from_the_palette_then_remove_it_from_the_row() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit(MESSAGE)
        .unwrap()
        .build();
    let config = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        config.path().join("config.toml"),
        "[ui]\ngraph_renderer = \"text\"\ncommand_alias = \"gp\"\n\n[installation]\nprimary = \"p-pty\"\n",
    )
    .unwrap();
    let builder = common::launch(repo.root())
        .session("command-alias")
        .config_dir(config.path())
        .env("GITPOULPI_DESKTOP_NO_HOOKS", "1")
        .scratch_home(home.path())
        .size(200, 70)
        .no_exit_pause();
    // Windows: the alias also owns App Paths `gp.exe`, written when the
    // launcher sits beside the exe. The registry is a file, never the real one.
    let install = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    let registry = home.path().join("reg.txt");
    #[cfg(windows)]
    let builder = {
        let built = std::path::Path::new(env!("CARGO_BIN_EXE_gitpoulpi-tui"));
        let exe = install.path().join(built.file_name().unwrap());
        if std::fs::hard_link(built, &exe).is_err() {
            std::fs::copy(built, &exe).unwrap();
        }
        std::fs::write(install.path().join("gitpoulpi-launch.exe"), "dummy").unwrap();
        // The TUI runs as the `gitpoulpi-tui.exe` stub beside the real
        // `gitpoulpi.exe`, which is what the alias must start.
        std::fs::write(install.path().join("gitpoulpi.exe"), "dummy").unwrap();
        builder
            .binary(&exe)
            .env("GITPOULPI_TEST_REGISTRY_FILE", &registry)
    };
    // Unix: the TUI runs as a `gitpoulpi-tui` stub beside the real
    // `gitpoulpi`, which is what the alias must point at.
    #[cfg(unix)]
    let builder = {
        let built = std::path::Path::new(env!("CARGO_BIN_EXE_gitpoulpi-tui"));
        let exe = install.path().join("gitpoulpi-tui");
        std::fs::hard_link(built, &exe).unwrap_or_else(|_| {
            std::fs::copy(built, &exe).unwrap();
        });
        std::fs::write(install.path().join("gitpoulpi"), "dummy").unwrap();
        builder.binary(&exe)
    };
    let mut term = builder.ready(MESSAGE).spawn();
    let link = common::alias_file(home.path(), "gp");
    assert!(std::fs::symlink_metadata(&link).is_err());

    palette(&mut term, "command alias", "Launcher: Create Command Alias");
    // The page scrolled to the acted-on button: on a 70-row terminal the
    // Launcher group sits below the fold otherwise.
    term.wait_for("the alias row reads created", STARTUP, |s| {
        s.contains("Remove: command alias") && alias_status_is(&s.text(), "created")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    #[cfg(unix)]
    {
        let target = std::fs::read_link(&link).expect("the alias is a symlink");
        assert_eq!(
            target.file_name().unwrap().to_string_lossy(),
            "gitpoulpi",
            "it points at gitpoulpi, never the retired stub: {}",
            target.display()
        );
        assert_eq!(target.parent(), Some(install.path()));
        assert!(target.exists(), "{}", target.display());
    }
    #[cfg(windows)]
    {
        let text = std::fs::read_to_string(&link).expect("the alias is a .cmd file");
        assert!(text.contains("REM X-GitPoulpi=1"), "{text}");
        assert!(
            !text.contains("gitpoulpi-tui") && text.contains("gitpoulpi.exe"),
            "it starts gitpoulpi: {text}"
        );
        assert!(
            text.contains("set \"GITPOULPI_CMDCMDLINE=%CMDCMDLINE%\""),
            "the shim exports the cmd command line: {text}"
        );
        let reg = std::fs::read_to_string(&registry).expect("the registry file");
        assert!(
            reg.contains("app paths\\gp.exe\t"),
            "App Paths gp.exe comes with the alias:\n{reg}"
        );
    }

    // The palette selected the Remove button already, so one click runs it;
    // it deletes only what we made.
    term.act_until(
        "the removal confirmation",
        Duration::from_secs(5),
        STEP,
        |t| {
            if let Some((col, row)) = t.screen().find("Remove: command alias") {
                t.click(col + 1, row)?;
            }
            Ok(())
        },
        |s| s.contains("This cannot be") && s.contains("Cancel"),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // A click that landed on a torn frame misses: confirm again while the
    // question is still up and the link is still there.
    let deadline = std::time::Instant::now() + STARTUP;
    while std::fs::symlink_metadata(&link).is_ok() {
        assert!(
            std::time::Instant::now() < deadline,
            "the link is still there\n{}",
            term.text()
        );
        if term.text().contains("This cannot") {
            common::confirm_removal(&mut term, STEP);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    #[cfg(windows)]
    {
        let reg = std::fs::read_to_string(&registry).unwrap_or_default();
        assert!(
            !reg.contains("app paths\\gp.exe\t"),
            "Remove deletes App Paths gp.exe:\n{reg}"
        );
    }
    let _ = term.stop();
}

// The PATH half writes the user's PATH in the registry, which a test cannot
// isolate: it never runs against the real one.
#[cfg_attr(
    windows,
    ignore = "Add to PATH edits the user's PATH in the registry, which a test must not touch"
)]
#[test]
fn pick_the_name_in_the_combobox_then_add_and_remove_gitpoulpi_on_path() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit(MESSAGE)
        .unwrap()
        .build();
    let config = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        config.path().join("config.toml"),
        "[ui]\ngraph_renderer = \"text\"\n\n[installation]\nprimary = \"p-pty\"\n",
    )
    .unwrap();
    std::fs::write(home.path().join(".bashrc"), "export KEEP=1\n").unwrap();
    let mut term = common::launch(repo.root())
        .session("command-alias-path")
        .config_dir(config.path())
        .env("GITPOULPI_DESKTOP_NO_HOOKS", "1")
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .size(200, 70)
        .no_exit_pause()
        .ready(MESSAGE)
        .spawn();
    let link = home.path().join(".local/bin/gp");
    let rc = home.path().join(".bashrc");

    // No name yet: the palette command lands on the alias row and creates
    // nothing.
    palette(&mut term, "command alias", "Launcher: Create Command Alias");
    term.wait_for("the page on the alias row", STEP, |s| {
        s.contains("Command alias") && common::choice_at(s, "None").is_some()
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(std::fs::symlink_metadata(&link).is_err());

    // Pick gp in the dropdown (never a cycle), then press Create.
    term.act_until(
        "the alias list",
        Duration::from_secs(5),
        STEP,
        |t| {
            if let Some((vc, vr)) = common::choice_at(&t.screen(), "None") {
                t.click(vc + 1, vr)?;
            }
            Ok(())
        },
        |s| s.contains("\u{2713} None"),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // A combobox that takes typed names selects on the first click and
    // picks on the second one within the double-click window (same as
    // Enter), so a double click. The row under None is located afresh for
    // every attempt, and it is only sent while the list is still up, so a
    // slow first pick is never clicked through; a TUI too stalled to see the
    // pair as a double click gets another one.
    term.act_until(
        "the name is gp",
        Duration::from_secs(3),
        STEP,
        |t| {
            if let Some((tc, tr)) = t.screen().find("\u{2713} None") {
                t.double_click(tc + 3, tr + 1)?; // gp, the row under None
            }
            Ok(())
        },
        |s| common::choice_at(s, "gp").is_some(),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Press Create by clicking it, located afresh every attempt: keys
    // (Down, Down, Enter) are not state-checked, so under load one landing
    // while the dropdown was still closing selected another row and the
    // alias was never created. The click is only repeated while no link
    // exists.
    // The button sits below the fold until the page is scrolled to it.
    common::scroll_settings_to(&mut term, "Create: command alias", STEP);
    let link_made = link.clone();
    term.act_until(
        "the alias was never created",
        Duration::from_secs(5),
        STARTUP,
        |t| {
            if std::fs::symlink_metadata(&link).is_err() {
                if let Some((cc, cr)) = t.screen().find("Create: command alias") {
                    t.click(cc + 1, cr)?;
                }
            }
            Ok(())
        },
        |_| std::fs::symlink_metadata(&link_made).is_ok(),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    // PATH: the palette twin (from the main window) writes a marked block,
    // and only that.
    term.send_keys("Esc").unwrap();
    term.wait_for("Settings closed", STEP, |s| {
        !s.contains("Launcher - global")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    palette(&mut term, "add to path", "Launcher: Add to PATH");
    wait_until("no block in .bashrc", &term, || {
        std::fs::read_to_string(&rc).is_ok_and(|t| t.contains("X-GitPoulpi=1"))
    });
    let text = std::fs::read_to_string(&rc).unwrap();
    assert!(text.starts_with("export KEEP=1\n"), "{text}");
    assert!(
        text.contains(&home.path().join(".local/bin").display().to_string()),
        "{text}"
    );
    term.wait_for("the PATH row reads added", STEP, |s| {
        s.contains("added (new terminals)")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    term.send_keys("Esc").unwrap();
    term.wait_for("Settings closed", STEP, |s| {
        !s.contains("Launcher - global")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    palette(&mut term, "remove from path", "Launcher: Remove from PATH");
    wait_until("the block is still there", &term, || {
        std::fs::read_to_string(&rc).is_ok_and(|t| t == "export KEEP=1\n")
    });
    let _ = term.stop();
}

// Discoverability: the open alias list says typing is allowed, and a typed
// name is picked through its `Use "name"` row (Enter) and saved.
#[test]
fn the_alias_list_hints_that_a_name_can_be_typed_and_saves_it() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit(MESSAGE)
        .unwrap()
        .build();
    let config = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        config.path().join("config.toml"),
        "[ui]\ngraph_renderer = \"text\"\n",
    )
    .unwrap();
    let mut term = common::launch(repo.root())
        .session("command-alias-typed")
        .config_dir(config.path())
        .env("GITPOULPI_DESKTOP_NO_HOOKS", "1")
        .scratch_home(home.path())
        .size(200, 70)
        .no_exit_pause()
        .ready(MESSAGE)
        .spawn();

    palette(&mut term, "command alias", "Launcher: Create Command Alias");
    term.wait_for("the page on the alias row", STEP, |s| {
        s.contains("Command alias") && common::choice_at(s, "None").is_some()
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.act_until(
        "the alias list with its hint",
        Duration::from_secs(5),
        STEP,
        |t| {
            if let Some((vc, vr)) = common::choice_at(&t.screen(), "None") {
                t.click(vc + 1, vr)?;
            }
            Ok(())
        },
        |s| s.contains("\u{2713} None") && s.contains("type your own value"),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    term.send_text("gpx").unwrap();
    term.wait_for("the Use row", STEP, |s| {
        s.contains("Use \"gpx\"") && !s.contains("type your own value")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Enter").unwrap();
    term.wait_for("the row shows gpx", STEP, |s| {
        common::choice_at(s, "gpx").is_some()
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    wait_until("config.toml keeps the typed name", &term, || {
        std::fs::read_to_string(config.path().join("config.toml"))
            .is_ok_and(|t| t.contains("command_alias = \"gpx\""))
    });
    let _ = term.stop();
}

/// An alias another live installation made reads "Used by {name}" under the
/// add-tab alias, its Create is disabled, and nothing of the other's is touched.
#[cfg(unix)]
#[test]
fn an_alias_of_another_installation_shows_its_owner_and_create_is_disabled() {
    use std::os::unix::fs::PermissionsExt;
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit(MESSAGE)
        .unwrap()
        .build();
    let config = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    // The other installation's add-tab alias: a shim carrying its owner tag.
    let shim = common::alias_file(home.path(), "gpxa");
    std::fs::create_dir_all(shim.parent().unwrap()).unwrap();
    let text = gitpoulpi_config::desktop::alias::sh_shim_text_owned(
        std::path::Path::new("/opt/other/gitpoulpi"),
        Some("bbbb000000000002"),
        false,
    );
    std::fs::write(&shim, &text).unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    // This installation (pinned `p-pty`) wants the same name.
    std::fs::write(
        config.path().join("config.toml"),
        format!(
            "[ui]\ngraph_renderer = \"text\"\n\n[installation.settings.p-pty]\npath = \"/opt/me\"\nkind = \"portable\"\ncommand_alias_add = \"gpxa\"\n\n[installation.settings.bbbb000000000002]\npath = {:?}\nkind = \"dev\"\nname = \"GitPoulpi (dev)\"\n",
            other.path().display().to_string()
        ),
    )
    .unwrap();
    let mut term = common::launch(repo.root())
        .session("command-alias-owner")
        .config_dir(config.path())
        .env("GITPOULPI_DESKTOP_NO_HOOKS", "1")
        .scratch_home(home.path())
        .size(200, 70)
        .no_exit_pause()
        .ready(MESSAGE)
        .spawn();

    palette(
        &mut term,
        "settings: add-tab alias",
        "Settings: Add-tab alias...",
    );
    // The status row names the owner; Create says why it cannot.
    common::scroll_settings_to(&mut term, "Used by GitPoulpi (dev)", STEP);
    assert!(
        term.screen()
            .text()
            .lines()
            .any(|l| { l.contains("Add-tab status") && l.contains("Used by GitPoulpi (dev)") }),
        "the status row names the owner:\n{}",
        term.text()
    );
    // The palette's Create never replaces it.
    term.send_keys("Esc").unwrap();
    palette(&mut term, "command alias", "Launcher: Create Command Alias");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        std::fs::read_to_string(&shim).unwrap(),
        text,
        "another installation's alias is left alone"
    );
    let _ = term.stop();
}
