use super::*;

/// 2,000 files: only the paint window's rows are built.
#[test]
fn status_rows_built_equal_the_visible_rows_not_the_file_count() {
    use gitpoulpi_core::domain::{FileStatus, StatusEntry};
    let tree = WorkingTree {
        files: (0..2000)
            .map(|i| StatusEntry {
                renamed_from: None,
                path: PathBuf::from(format!("dir{}/file{i}.rs", i % 40)),
                index: None,
                worktree: Some(FileStatus::Modified),
            })
            .collect(),
        ..WorkingTree::default()
    };
    let lines = build_status_section_lines(
        &tree,
        StatusSection::Unstaged,
        FileListMode::Tree,
        &HashSet::new(),
        "",
    );
    assert!(lines.len() >= 2000);
    let lfs = crate::lfs_ui::LfsUi::default();
    let area = Rect::new(0, 5, 40, 12);
    let mut state = ListState::default();
    *state.offset_mut() = 300;
    state.select(Some(305));
    for follow in [false, true] {
        STATUS_ROWS_BUILT.with(|n| n.set(0));
        let mut hits = Vec::new();
        let items = status_row_items(
            &lines,
            StatusSection::Unstaged,
            None,
            &state,
            follow,
            area,
            &lfs,
            &FileSelection::default(),
            0,
            &mut hits,
        );
        assert_eq!(items.len(), lines.len(), "the list keeps one item per row");
        assert_eq!(STATUS_ROWS_BUILT.with(|n| n.get()), 12);
    }
    // A followed selection far below widens the window to reach it.
    state.select(Some(900));
    assert_eq!(status_paint_window(lines.len(), &state, true, 12), 300..901);
    // Hidden (wheel-scrolled away) selection does not.
    assert_eq!(
        status_paint_window(lines.len(), &state, false, 12),
        300..312
    );
}

/// Closes the `HitTarget::StatusFolderRow` hover gap
/// (`chrome.rs`'s `hover_coverage`): a folder row's own name span
/// must lift its background on hover, distinct from (and in
/// addition to) the Stage/Unstage folder button `hovered` already
/// reveals.
#[test]
fn a_hovered_folder_row_lifts_its_name_spans_background() {
    use ratatui::backend::TestBackend;

    let line = StatusPaneLine::Folder {
        path: PathBuf::from("src"),
        fold_key: PathBuf::from("<unstaged>/src"),
        depth: 0,
        label: "src".to_string(),
        collapsed: false,
        files: 0,
    };
    let list_area = Rect::new(0, 0, 30, 1);
    for hovered in [false, true] {
        let mut hits = Vec::new();
        let item = status_row_item(
            &line,
            StatusSection::Unstaged,
            hovered,
            true,
            list_area,
            0,
            LfsMark::default(),
            false,
            0,
            &mut hits,
        );
        let mut terminal = Terminal::new(TestBackend::new(30, 1)).unwrap();
        terminal
            .draw(|frame| {
                frame.render_clipped(List::new(vec![item]), Rect::new(0, 0, 30, 1));
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        // The chevron cell, always part of the name span (never the
        // revealed button, which sits at the row's right end).
        let lifted = buf[(0, 0)].bg == th().ui.hover;
        assert_eq!(
            lifted, hovered,
            "folder name background must lift on hover and only on hover"
        );
    }
}

/// A file stored with Git LFS says so on its row (and only then).
/// Falsified by deleting the `if lfs` span in `status_row_item`.
#[test]
fn an_lfs_file_row_carries_an_lfs_tag_and_a_plain_row_does_not() {
    use ratatui::backend::TestBackend;

    let line = StatusPaneLine::File {
        path: PathBuf::from("assets/hero.psd"),
        depth: 0,
        section: StatusSection::Unstaged,
        label: "assets/hero.psd".to_string(),
        status: Some(gitpoulpi_core::domain::FileStatus::Modified),
    };
    let row_text = |lfs: bool, lock: Option<&str>| -> String {
        let mut hits = Vec::new();
        let item = status_row_item(
            &line,
            StatusSection::Unstaged,
            false,
            true,
            Rect::new(0, 0, 40, 1),
            0,
            LfsMark {
                is_lfs: lfs,
                locked_by: lock,
            },
            false,
            0,
            &mut hits,
        );
        let mut terminal = Terminal::new(TestBackend::new(40, 1)).unwrap();
        terminal
            .draw(|frame| {
                frame.render_clipped(List::new(vec![item]), Rect::new(0, 0, 40, 1));
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..40).map(|x| buf[(x, 0)].symbol().to_string()).collect()
    };
    assert!(
        row_text(true, None).contains("hero.psd LFS"),
        "{:?}",
        row_text(true, None)
    );
    assert!(
        !row_text(false, None).contains("LFS"),
        "{:?}",
        row_text(false, None)
    );
    // A locked file says who holds the lock.
    let locked = row_text(true, Some("bob"));
    assert!(locked.contains("LFS locked by bob"), "{locked:?}");
    assert!(!row_text(true, None).contains("locked"));
}

/// A row wider than the list even with its name cut (a deep tree row) scrolls
/// sideways, and the hover button stays whole at the row's right end whatever
/// the offset.
///
/// Falsified: pushing the button before `cut_spans` scrolls it out (red at
/// the button), and ignoring `h_off` leaves the head (red at the text).
#[test]
fn a_scrolled_row_keeps_its_hover_button_at_the_right_end() {
    use ratatui::backend::TestBackend;

    let line = StatusPaneLine::File {
        path: PathBuf::from("0123456789abcdefghij.rs"),
        depth: 10,
        section: StatusSection::Unstaged,
        label: "0123456789abcdefghij.rs".to_string(),
        status: Some(gitpoulpi_core::domain::FileStatus::Modified),
    };
    let list_area = Rect::new(0, 0, 20, 1);
    let text = |hovered: bool, h_off: usize| -> String {
        let mut hits = Vec::new();
        let item = status_row_item(
            &line,
            StatusSection::Unstaged,
            hovered,
            true,
            list_area,
            0,
            LfsMark::default(),
            false,
            h_off,
            &mut hits,
        );
        let mut terminal = Terminal::new(TestBackend::new(20, 1)).unwrap();
        terminal
            .draw(|frame| {
                frame.render_clipped(List::new(vec![item]), list_area);
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..20).map(|x| buf[(x, 0)].symbol().to_string()).collect()
    };
    // The 20-cell indent and the 2-cell marker are scrolled off; the name,
    // already cut to its 8-cell floor, starts the row.
    assert!(
        text(false, 22).starts_with("01\u{2026}ij.rs"),
        "{}",
        text(false, 22)
    );
    let hovered = text(true, 22);
    assert!(hovered.starts_with("01\u{2026}ij.rs"), "{hovered}");
    assert!(hovered.trim_end().ends_with("Stage file"), "{hovered}");
}

/// A collapsed folder row ends with its file count; an open one has none; in a
/// narrow list the name is shortened and the count stays. Falsified by
/// dropping the `folder_spans` count span (red on every assertion).
#[test]
fn a_collapsed_folder_row_ends_with_its_file_count() {
    use ratatui::backend::TestBackend;

    let row_text = |collapsed: bool, files: usize, width: u16, h_off: usize| -> String {
        let line = StatusPaneLine::Folder {
            path: PathBuf::from("components"),
            fold_key: PathBuf::from("<unstaged>/components"),
            depth: 0,
            label: "components".to_string(),
            collapsed,
            files,
        };
        let mut hits = Vec::new();
        let item = status_row_item(
            &line,
            StatusSection::Unstaged,
            false,
            true,
            Rect::new(0, 0, width, 1),
            0,
            LfsMark::default(),
            false,
            h_off,
            &mut hits,
        );
        let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
        terminal
            .draw(|frame| {
                frame.render_clipped(List::new(vec![item]), Rect::new(0, 0, width, 1));
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..width)
            .map(|x| buf[(x, 0)].symbol().to_string())
            .collect::<String>()
            .trim_end()
            .to_string()
    };
    assert!(row_text(true, 12, 40, 0).ends_with("components/ (12)"));
    assert!(!row_text(false, 0, 40, 0).contains('('), "open: no count");
    let narrow = row_text(true, 12, 14, 0);
    assert!(narrow.ends_with(" (12)"), "{narrow:?}");
    assert!(narrow.contains('\u{2026}'), "{narrow:?}");
    // Scrolled sideways the row is the whole row again: its end carries the count.
    assert!(row_text(true, 12, 14, 5).ends_with("(12)"));
}

/// The text of one painted Status row, `width` cells wide.
fn painted_row(line: &StatusPaneLine, width: u16, hovered: bool, lfs: LfsMark<'_>) -> String {
    use ratatui::backend::TestBackend;
    let mut hits = Vec::new();
    let item = status_row_item(
        line,
        StatusSection::Unstaged,
        hovered,
        true,
        Rect::new(0, 0, width, 1),
        0,
        lfs,
        false,
        0,
        &mut hits,
    );
    let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
    terminal
        .draw(|frame| {
            frame.render_clipped(List::new(vec![item]), Rect::new(0, 0, width, 1));
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    (0..width)
        .map(|x| buf[(x, 0)].symbol().to_string())
        .collect()
}

fn path_line(path: &str) -> StatusPaneLine {
    StatusPaneLine::File {
        path: PathBuf::from(path),
        depth: 0,
        section: StatusSection::Unstaged,
        label: path.to_string(),
        status: Some(gitpoulpi_core::domain::FileStatus::Modified),
    }
}

/// A Path-mode row that does not fit is cut in the middle of its directory:
/// the file name stays, and the status glyph keeps its cell.
///
/// Falsified: cutting the label at its end (the old behaviour) loses
/// `commit.rs`.
#[test]
fn a_path_row_that_does_not_fit_keeps_its_file_name() {
    let path = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
    let row = painted_row(&path_line(path), 40, false, LfsMark::default());
    assert!(row.contains(" desktop/crates/"), "{row:?}");
    assert!(row.trim_end().ends_with("\u{2026}/commit.rs"), "{row:?}");
    assert!(crate::cell_text::cells(row.trim_end()) <= 40);
    // A path that fits is left alone.
    let short = painted_row(&path_line("src/a.rs"), 40, false, LfsMark::default());
    assert!(
        short.contains("src/a.rs") && !short.contains('\u{2026}'),
        "{short:?}"
    );
}

/// The LFS tag keeps its place after the cut path.
#[test]
fn an_lfs_tag_stays_after_the_cut_path() {
    let path = "assets/textures/characters/hero/body/diffuse_map.psd";
    let mark = LfsMark {
        is_lfs: true,
        locked_by: None,
    };
    let row = painted_row(&path_line(path), 36, false, mark);
    assert!(row.trim_end().ends_with("diffuse_map.psd LFS"), "{row:?}");
    assert!(row.contains('\u{2026}'), "{row:?}");
}

/// A name longer than the row is cut in its own middle, extension kept; CJK
/// names are cut on whole glyphs.
#[test]
fn a_name_longer_than_the_row_keeps_its_extension() {
    let row = painted_row(
        &path_line("very_long_name_that_cannot_possibly_fit_here.rs"),
        24,
        false,
        LfsMark::default(),
    );
    assert!(
        row.trim_end().ends_with(".rs") && row.contains('\u{2026}'),
        "{row:?}"
    );
    let cjk = painted_row(
        &path_line(
            "\u{6587}\u{6863}/\u{8bf4}\u{660e}\u{6587}\u{4ef6}\u{8bf4}\u{660e}\u{6587}\u{4ef6}.md",
        ),
        16,
        false,
        LfsMark::default(),
    );
    assert!(cjk.trim_end().ends_with(".md"), "{cjk:?}");
    assert!(cjk.contains('\u{2026}'), "{cjk:?}");
}

/// A hovered row leaves room for its button and still shows the file name.
#[test]
fn a_hovered_path_row_shows_its_file_name_before_the_button() {
    let path = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
    let row = painted_row(&path_line(path), 50, true, LfsMark::default());
    assert!(row.contains("commit.rs"), "{row:?}");
    assert!(row.contains(StatusSection::Unstaged.row_label()), "{row:?}");
}

/// The sideways scroll's content width is the cut one: a long path never
/// makes a bar in a Path-mode list.
#[test]
fn a_cut_path_row_needs_no_sideways_scroll() {
    let lines = vec![path_line(
        "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs",
    )];
    let state = ListState::default();
    let lfs = crate::lfs_ui::LfsUi::default();
    let w = status_content_width(&lines, &state, false, 5, &lfs, StatusSection::Unstaged, 30);
    assert!(w <= 30, "{w}");
}

/// (cells in the text colour, cells in the muted colour, any bold cell) of a
/// painted Status row; `selected` paints it with a highlight style the way
/// the list does.
fn contrast_cells(
    line: &StatusPaneLine,
    width: u16,
    hovered: bool,
    selected: bool,
) -> (String, String, bool) {
    use ratatui::backend::TestBackend;
    use ratatui::style::{Modifier, Style};
    let mut hits = Vec::new();
    let item = status_row_item(
        line,
        StatusSection::Unstaged,
        hovered,
        true,
        Rect::new(0, 0, width, 1),
        0,
        LfsMark::default(),
        false,
        0,
        &mut hits,
    );
    let mut state = ListState::default();
    if selected {
        state.select(Some(0));
    }
    let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
    terminal
        .draw(|frame| {
            frame.render_stateful_widget(
                List::new(vec![item]).highlight_style(Style::default().bg(th().ui.selection)),
                Rect::new(0, 0, width, 1),
                &mut state,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let in_fg = |fg| -> String {
        (0..width)
            .filter(|x| buf[(*x, 0)].fg == fg)
            .map(|x| buf[(x, 0)].symbol().to_string())
            .collect()
    };
    let bold = (0..width).any(|x| buf[(x, 0)].modifier.contains(Modifier::BOLD));
    (in_fg(th().ui.text), in_fg(th().ui.muted), bold)
}

/// Path mode: the name keeps the text colour, the directories (and a cut mark
/// in them) are muted, nothing is bold; selected and hovered rows keep the
/// contrast. Falsified by a single text-coloured span in `name_spans` (red).
#[test]
fn a_status_row_mutes_its_directories_and_keeps_the_name() {
    let long = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
    let line = path_line(long);
    for (hovered, selected) in [(false, false), (false, true), (true, false)] {
        let (name, dirs, bold) = contrast_cells(&line, 80, hovered, selected);
        assert_eq!(name, "commit.rs", "{hovered} {selected}");
        assert!(dirs.starts_with("desktop/") && dirs.ends_with("widgets/"));
        assert!(!bold);
    }
    let (name, dirs, _) = contrast_cells(&line, 30, false, false);
    assert_eq!(name, "commit.rs");
    assert!(dirs.contains('\u{2026}'), "{dirs}");
    let inside = path_line("a_very_long_file_name_that_overflows_everything.rs");
    let (name, dirs, _) = contrast_cells(&inside, 20, false, false);
    assert!(name.contains('\u{2026}') && name.ends_with(".rs"), "{name}");
    assert_eq!(dirs, "");
}
