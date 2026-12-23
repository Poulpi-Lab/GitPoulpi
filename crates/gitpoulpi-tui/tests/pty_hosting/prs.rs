use crate::mock::*;
use crate::support::*;
use xtask::pty::Screen;

// -- tests -----------------------------------------------------------------------

/// The layout of the pull-request panel: a header with a `+`, a
/// search box, and collapsible groups, each with its count.
#[test]
fn the_pull_request_section_has_a_plus_a_search_and_four_counted_groups() {
    let mock = start_mock();
    let repo = fixture(mock.port);
    let (mut term, _config) = launch(
        &repo,
        "pty-hosting-layout",
        &config_toml(mock.port, ""),
        COLS,
        "Add the feature",
    );
    let screen = term
        .wait_for("the PULL REQUESTS section", STARTUP, pulls_ready)
        .unwrap_or_else(|e| panic!("{e}"));

    // The `+` sits on the header row, at its right.
    let (_, header_row) = screen.find("PULL REQUESTS (2)").unwrap();
    let header = screen.line(header_row);
    assert!(header.contains(" + "), "the + button: {header:?}");

    // "My" holds the one PR kai authored, "Assigned" the one assigned to
    // him, "Awaiting" none; "All" (folded) counts both.
    let count = |label: &str| -> String {
        let (_, row) = screen.find(label).unwrap();
        let line = screen.line(row);
        let line = line.trim_end_matches([' ', '\u{2502}']);
        line.rsplit(' ').next().unwrap().to_string()
    };
    assert_eq!(count("My Pull Requests"), "1", "{}", screen.text());
    assert_eq!(count("Assigned to me"), "1");
    assert_eq!(count("Awaiting my review"), "0");
    assert_eq!(count("All Pull Requests"), "2");
    assert!(screen.contains("!53"), "kai's PR is listed under My");

    // A group folds and unfolds with a click on its header.
    let (col, row) = screen.find("My Pull Requests").unwrap();
    term.click(col + 2, row).expect("click the group");
    term.wait_for("the My group folded", STEP, |s| {
        s.contains("My Pull Requests") && !s.contains("!53  Add the parser")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let (col, row) = term.wait_for_text("My Pull Requests", STEP).unwrap();
    term.click(col + 2, row).expect("click the group again");
    term.wait_for("the My group open again", STEP, |s| {
        s.contains("!53  Add the parser")
    })
    .unwrap_or_else(|e| panic!("{e}"));

    // The search box narrows the groups: click it, type, Enter leaves.
    let (col, row) = term.wait_for_text("Search pull requests", STEP).unwrap();
    term.click(col + 2, row).expect("click the search box");
    term.send_text("docs").unwrap();
    term.wait_for("only the docs PR matches", STEP, |s| {
        s.contains("!54  Docs") && !s.contains("!53  Add")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("the box left, the filter kept", STEP, |s| {
        s.contains("docs") && s.contains("!54  Docs") && !s.contains("!53  Add")
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

/// The row of the pull request filter: the one under the search box.
fn filter_row(s: &Screen) -> Option<u16> {
    s.find("Search pull").map(|(_, row)| row + 1)
}

/// The count of the "My Pull Requests" group, whatever the width leaves of
/// its title.
fn my_count(s: &Screen) -> Option<String> {
    let (_, row) = s.find("My Pull")?;
    let line = s.line(row);
    let cell = line[line.find("My Pull")?..].split('\u{2502}').next()?;
    cell.split_whitespace().last().map(str::to_string)
}

/// Pressing the PR / issue filter several times must not make it disappear:
/// it is a combobox row, always there, by mouse and by keyboard, and every
/// pick asks the host again.
#[test]
fn the_pull_request_filter_is_still_there_after_many_presses() {
    let mock = start_mock();
    let repo = fixture(mock.port);
    // A narrow terminal too: the chip must not be dropped when it does not fit.
    let (mut term, _config) = launch(
        &repo,
        "pty-hosting-filter",
        &config_toml(mock.port, ""),
        110,
        "Add the feature",
    );
    // The number of requests under "My" says which answer of the host the
    // section shows. The answer comes a moment after the pick, and a longer or
    // shorter list moves the whole section (the Refs pane shares its rows by
    // content), the filter included: every round waits for it before it looks
    // for the filter again.
    let shown = |s: &Screen, filter: &str, mine: &str| {
        filter_row(s).is_some_and(|row| s.line(row).contains(filter))
            && my_count(s).as_deref() == Some(mine)
            && !s.contains("Merged / closed")
    };
    let mut screen = term
        .wait_for("the PULL REQUESTS section", STARTUP, |s| {
            shown(s, "Open", "1")
        })
        .unwrap_or_else(|e| panic!("{e}"));

    // By mouse: click the filter row (the row under the search box), then a
    // row of its popup (Open / Merged / closed / All).
    for round in 0..6 {
        let (want, label, mine) = [
            ("Merged / closed", "Merged", "0"),
            ("All", "All", "1"),
            ("Open", "Open", "1"),
        ][round % 3];
        let row = filter_row(&screen).unwrap();
        assert!(
            screen.line(row).contains('\u{25BE}'),
            "round {round}: the filter row has its arrow\n{}",
            screen.text()
        );
        let (col, _) = screen.find("PULL REQUESTS").unwrap();
        term.click(col + 4, row).expect("click the filter");
        let popup_row = |s: &Screen| {
            let (_, middle) = s.find("Merged / closed")?;
            let up = s.line(middle - 1).contains("Open");
            let down = s.line(middle + 1).contains("All");
            (up && down).then(|| match want {
                "Open" => middle - 1,
                "All" => middle + 1,
                _ => middle,
            })
        };
        let popup = term
            .wait_for("the filter's dropdown", STEP, |s| popup_row(s).is_some())
            .unwrap_or_else(|e| panic!("round {round}: {e}"));
        let (pc, _) = popup.find("Merged / closed").unwrap();
        term.click(pc + 1, popup_row(&popup).unwrap())
            .expect("pick a choice");
        screen = term
            .wait_for("the choice and its answer", STEP, |s| shown(s, label, mine))
            .unwrap_or_else(|e| panic!("round {round}: {e}"));
    }
    assert!(mock.saw("GET", "state=opened"), "{:?}", mock.requests());
    assert!(mock.saw("GET", "state=all"), "{:?}", mock.requests());

    // By keyboard: select a row of the section, `v` opens the dropdown,
    // Down + Enter picks; five times over.
    let (col, row) = term.wait_for_text("!53  Add", STEP).unwrap();
    term.click(col + 2, row).expect("select a pull request row");
    for round in 0..5 {
        term.send_keys("v").unwrap();
        term.wait_for("the dropdown", STEP, |s| s.contains("Merged / closed"))
            .unwrap_or_else(|e| panic!("keyboard round {round}: {e}"));
        term.send_keys("Down").unwrap();
        term.send_keys("Enter").unwrap();
        term.wait_for("the section intact, its dropdown closed", STEP, |s| {
            !s.contains("Merged / closed")
                && my_count(s).is_some()
                && filter_row(s).is_some_and(|row| s.line(row).contains('\u{25BE}'))
        })
        .unwrap_or_else(|e| panic!("keyboard round {round}: {e}"));
    }
}

/// The `+` of the PULL REQUESTS and REMOTE headers must stay reachable
/// when the sidebar is too narrow to hold it beside the title: hovering
/// the header draws it over the title's end, and clicking it works.
#[test]
fn the_header_plus_buttons_stay_reachable_in_a_narrow_sidebar() {
    let mock = start_mock();
    let repo = fixture(mock.port);
    let (mut term, _config) = launch(
        &repo,
        "pty-hosting-narrow-plus",
        &config_toml(mock.port, ""),
        110,
        "Add the feature",
    );
    term.wait_for("both headers", STARTUP, |s| {
        s.contains("PULL REQU") && s.contains("REMOTE")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let (plus, row) = hover_plus(&mut term, "PULL REQU");
    term.click(plus, row).expect("click the +");
    term.wait_for("the Create Pull Request form", STEP, |s| {
        s.contains("From repo") && s.contains("Submit as draft")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Escape").unwrap();
    term.wait_for("the form closed", STEP, |s| !s.contains("From repo"))
        .unwrap_or_else(|e| panic!("{e}"));

    let (plus, row) = hover_plus(&mut term, "REMOTE");
    term.click(plus, row).expect("click the remote +");
    term.wait_for("the Add remote dialog", STEP, |s| {
        s.contains("Add remote") || s.contains("Add remote")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.screen().text()));
    term.stop().unwrap();
}
