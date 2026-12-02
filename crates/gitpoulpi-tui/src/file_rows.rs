//! The rows of a changed-files list, built in one place: the main window's
//! right pane (`event_loop/draw/right_panel/commit_detail.rs`) and the Undo
//! history / Reflog / Lost work dialog (`safety_panel`) both list a commit's
//! files, so a file looks the same (status marker, indent, folder chevron,
//! LFS tag, picked tint) wherever it is shown.
//!
//! Pure: this turns `TreeRow`s (`status_pane::build_tree_rows`, Path or Tree
//! mode) into `ListItem`s; the owner paints the `List`, its scrollbar and its
//! hit rects.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::FileStatus;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::ListItem;

use crate::status_pane::{status_marker, TreeRow};
use crate::th;
use crate::theme::file_status_color;

/// What decides how a row looks. The closures keep the owner's own state
/// (the multi-selection, the LFS index, the commit's file statuses) out of
/// here.
pub(crate) struct FileRows<'a> {
    pub(crate) rows: &'a [TreeRow],
    /// The paths `TreeRow::File::index` points into.
    pub(crate) paths: &'a [PathBuf],
    /// The commit's status of a path (`None`: unchanged, a View all files row).
    pub(crate) status_of: &'a dyn Fn(&Path) -> Option<FileStatus>,
    pub(crate) is_lfs: &'a dyn Fn(&Path) -> bool,
    /// Where a renamed or moved file came from, shown after its name.
    pub(crate) renamed_from: &'a dyn Fn(&Path) -> Option<PathBuf>,
    /// A file row that is picked (multi-selection).
    pub(crate) file_picked: &'a dyn Fn(&Path) -> bool,
    /// A folder row whose files are all picked.
    pub(crate) folder_picked: &'a dyn Fn(&Path) -> bool,
    /// The list's inner width in cells: a file name that would overflow it is
    /// cut in the middle (`gitpoulpi_app::path_elide`), so the file name stays
    /// visible. `None` leaves labels whole (they then scroll sideways).
    pub(crate) width: Option<usize>,
}

/// `label` cut to what is left of a `width`-cell row once `fixed` cells of
/// marker, indent and tags are taken (`path_elide::middle`). Never below
/// 8 cells (or the label itself, when shorter), so a long tail after the name
/// does not squeeze it to nothing; that row scrolls sideways instead.
pub(crate) fn fit_label(label: &str, fixed: usize, width: usize) -> String {
    let have = crate::cell_text::cells(label);
    if fixed + have <= width {
        return label.to_string();
    }
    let floor = have.min(8);
    gitpoulpi_app::path_elide::middle(label, width.saturating_sub(fixed).max(floor))
}

/// A file row's label as spans: the directory part (and a cut mark that
/// falls in it) in the muted text colour, the file name, everything after the
/// last `/`, in `style` as is, so the name stands out by contrast. A cut
/// inside the name leaves no `/`, so the whole visible label is the name.
/// Tree mode labels are bare names: all normal. Selection and hover only add a
/// background, so the contrast holds on those rows.
pub(crate) fn name_spans(label: String, style: Style) -> Vec<Span<'static>> {
    match label.rfind('/') {
        Some(i) => vec![
            Span::styled(label[..=i].to_string(), style.fg(th().ui.muted)),
            Span::styled(label[i + 1..].to_string(), style),
        ],
        None => vec![Span::styled(label, style)],
    }
}

impl FileRows<'_> {
    pub(crate) fn items(&self) -> Vec<ListItem<'static>> {
        self.rows
            .iter()
            .map(|row| match row {
                TreeRow::Folder {
                    depth,
                    label,
                    collapsed,
                    path,
                    files,
                } => {
                    let chevron = crate::fold_mark::glyph(*collapsed);
                    let item = ListItem::new(Line::from(crate::status_pane::folder_spans(
                        *depth,
                        chevron,
                        label,
                        *files,
                        None,
                        0,
                        Style::default()
                            .fg(th().ui.muted)
                            .add_modifier(Modifier::BOLD),
                    )));
                    if (self.folder_picked)(path) {
                        item.style(Style::default().bg(th().ui.selection))
                    } else {
                        item
                    }
                }
                TreeRow::File {
                    depth,
                    label,
                    index,
                } => {
                    let path = self.paths.get(*index);
                    let status = path.and_then(|p| (self.status_of)(p));
                    let marker = status.map(status_marker).unwrap_or(" ");
                    let color = status.map(file_status_color).unwrap_or(th().ui.muted);
                    let suffix = path
                        .and_then(|p| (self.renamed_from)(p))
                        .map(|from| format!(" <- {}", from.display()))
                        .unwrap_or_default();
                    let lfs_w = if path.is_some_and(|p| (self.is_lfs)(p)) {
                        4
                    } else {
                        0
                    };
                    let label = match self.width {
                        Some(w) => fit_label(
                            label,
                            depth * 2 + 2 + crate::cell_text::cells(&suffix) + lfs_w,
                            w,
                        ),
                        None => label.clone(),
                    };
                    let mut spans = vec![Span::styled(
                        format!("{}{marker} ", "  ".repeat(*depth)),
                        Style::default().fg(color),
                    )];
                    spans.extend(name_spans(label, Style::default().fg(th().ui.text)));
                    if !suffix.is_empty() {
                        spans.push(Span::styled(suffix, Style::default().fg(th().ui.text)));
                    }
                    // Tagged by whether the path is an LFS file in the
                    // *current* index: the file almost certainly was one when
                    // the commit was made, and asking per commit would cost a
                    // read per selection.
                    if path.is_some_and(|p| (self.is_lfs)(p)) {
                        spans.push(Span::styled(
                            " LFS",
                            Style::default()
                                .fg(th().ui.accent)
                                .add_modifier(Modifier::BOLD),
                        ));
                    }
                    let item = ListItem::new(Line::from(spans));
                    // Multi-selected rows (Ctrl/Shift+click) read as picked.
                    if path.is_some_and(|p| (self.file_picked)(p)) {
                        item.style(Style::default().bg(th().ui.selection))
                    } else {
                        item
                    }
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status_pane::{build_tree_rows, FileListMode};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::widgets::{List, Widget};
    use std::collections::HashSet;

    /// The commit-detail pane's own row building as it was before the rows
    /// moved here, kept as the reference the shared one must equal.
    fn reference(
        rows: &[TreeRow],
        paths: &[PathBuf],
        status: &dyn Fn(&Path) -> Option<FileStatus>,
        lfs: &dyn Fn(&Path) -> bool,
        picked: &dyn Fn(&Path) -> bool,
    ) -> Vec<ListItem<'static>> {
        rows.iter()
            .map(|row| match row {
                TreeRow::Folder {
                    depth,
                    label,
                    collapsed,
                    files,
                    ..
                } => {
                    let chevron = crate::fold_mark::glyph(*collapsed);
                    ListItem::new(Line::from(crate::status_pane::folder_spans(
                        *depth,
                        chevron,
                        label,
                        *files,
                        None,
                        0,
                        Style::default()
                            .fg(th().ui.muted)
                            .add_modifier(Modifier::BOLD),
                    )))
                }
                TreeRow::File {
                    depth,
                    label,
                    index,
                } => {
                    let status = paths.get(*index).and_then(|p| status(p));
                    let marker = status.map(status_marker).unwrap_or(" ");
                    let color = status.map(file_status_color).unwrap_or(th().ui.muted);
                    let mut spans = vec![Span::styled(
                        format!("{}{marker} ", "  ".repeat(*depth)),
                        Style::default().fg(color),
                    )];
                    spans.extend(name_spans(label.clone(), Style::default().fg(th().ui.text)));
                    if paths.get(*index).is_some_and(|p| lfs(p)) {
                        spans.push(Span::styled(
                            " LFS",
                            Style::default()
                                .fg(th().ui.accent)
                                .add_modifier(Modifier::BOLD),
                        ));
                    }
                    let item = ListItem::new(Line::from(spans));
                    if paths.get(*index).is_some_and(|p| picked(p)) {
                        item.style(Style::default().bg(th().ui.selection))
                    } else {
                        item
                    }
                }
            })
            .collect()
    }

    fn paint(items: Vec<ListItem<'static>>) -> Buffer {
        let area = Rect::new(0, 0, 40, 10);
        let mut buf = Buffer::empty(area);
        List::new(items).render(area, &mut buf);
        buf
    }

    #[test]
    fn shared_rows_match_the_commit_detail_rows_in_path_and_tree_mode() {
        let paths: Vec<PathBuf> = ["src/a.rs", "src/deep/b.rs", "README.md", "big.bin"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let status = |p: &Path| match p.to_str() {
            Some("src/a.rs") => Some(FileStatus::Modified),
            Some("src/deep/b.rs") => Some(FileStatus::Added),
            Some("README.md") => Some(FileStatus::Deleted),
            _ => None,
        };
        let lfs = |p: &Path| p.to_str() == Some("big.bin");
        let picked = |p: &Path| p.to_str() == Some("README.md");
        let none = |_: &Path| false;
        for mode in [FileListMode::Path, FileListMode::Tree] {
            let rows = build_tree_rows(&paths, mode, &HashSet::new(), "");
            let shared = FileRows {
                rows: &rows,
                paths: &paths,
                status_of: &status,
                is_lfs: &lfs,
                renamed_from: &|_| None,
                file_picked: &picked,
                folder_picked: &none,
                width: None,
            }
            .items();
            let old = reference(&rows, &paths, &status, &lfs, &picked);
            assert_eq!(paint(shared), paint(old), "{mode:?}");
            // Not a vacuous pass: the rows carry the markers.
            let text = crate::dialog_kit::buffer_text(&paint(
                FileRows {
                    rows: &rows,
                    paths: &paths,
                    status_of: &status,
                    is_lfs: &lfs,
                    renamed_from: &|_| None,
                    file_picked: &picked,
                    folder_picked: &none,
                    width: None,
                }
                .items(),
            ));
            assert!(text.contains("a.rs") && text.contains("LFS"), "{text}");
        }
    }

    /// A changed-files list in Path mode cuts a long path in the middle, the
    /// file name stays and the LFS tag keeps its place; with no width the label
    /// stays whole.
    #[test]
    fn a_long_path_is_cut_in_the_middle_and_keeps_its_name() {
        let long = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
        let paths = vec![PathBuf::from(long)];
        let rows = build_tree_rows(&paths, FileListMode::Path, &HashSet::new(), "");
        let none = |_: &Path| false;
        let lfs = |_: &Path| true;
        let rows_at = |width: Option<usize>| {
            let items = FileRows {
                rows: &rows,
                paths: &paths,
                status_of: &|_| Some(FileStatus::Modified),
                is_lfs: &lfs,
                renamed_from: &|_| None,
                file_picked: &none,
                folder_picked: &none,
                width,
            }
            .items();
            crate::dialog_kit::buffer_text(&paint(items))
        };
        let cut = rows_at(Some(40));
        let first = cut.lines().next().unwrap().trim_end().to_string();
        assert!(first.ends_with("\u{2026}/commit.rs LFS"), "{first:?}");
        assert!(first.contains(" desktop/crates/"), "{first:?}");
        assert!(crate::cell_text::cells(&first) <= 40, "{first:?}");
        let whole = rows_at(None);
        assert!(
            whole.contains(long) || !whole.contains('\u{2026}'),
            "{whole}"
        );
    }

    /// The text of row 0's cells drawn in `fg`.
    fn cells_in(buf: &Buffer, fg: ratatui::style::Color) -> String {
        (0..40u16)
            .filter(|x| buf[(*x, 0)].fg == fg)
            .map(|x| buf[(x, 0)].symbol().to_string())
            .collect()
    }

    /// (normal-colour cells, muted cells, any bold cell) of one painted row.
    fn contrast_row(
        path: &str,
        width: Option<usize>,
        picked: bool,
        renamed: bool,
    ) -> (String, String, bool) {
        let paths = vec![PathBuf::from(path)];
        let rows = build_tree_rows(&paths, FileListMode::Path, &HashSet::new(), "");
        let none = |_: &Path| false;
        let pick = |_: &Path| picked;
        let from = |_: &Path| renamed.then(|| PathBuf::from("old/gone.rs"));
        let items = FileRows {
            rows: &rows,
            paths: &paths,
            status_of: &|_| Some(FileStatus::Modified),
            is_lfs: &none,
            renamed_from: &from,
            file_picked: &pick,
            folder_picked: &none,
            width,
        }
        .items();
        let buf = paint(items);
        let bold = (0..40u16).any(|x| buf[(x, 0)].modifier.contains(Modifier::BOLD));
        (
            cells_in(&buf, th().ui.text),
            cells_in(&buf, th().ui.muted),
            bold,
        )
    }

    /// The file name keeps the text colour and weight, the directories and a
    /// cut mark in them are muted: whole, cut in the directories, cut inside
    /// the name, picked, renamed. Nothing is bold.
    ///
    /// Falsified: `name_spans` returning one span in the text colour (red).
    #[test]
    fn the_directories_are_muted_and_the_file_name_is_not() {
        assert_ne!(th().ui.text, th().ui.muted);
        let long = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
        let (name, dirs, bold) = contrast_row("src/app/commit.rs", None, false, false);
        assert_eq!(name, "commit.rs");
        assert_eq!(dirs, "src/app/");
        assert!(!bold);
        // Cut in the directories: the cut mark is in the muted part.
        let (name, dirs, _) = contrast_row(long, Some(40), false, false);
        assert_eq!(name, "commit.rs");
        assert!(dirs.contains('\u{2026}') && dirs.ends_with('/'), "{dirs}");
        // Cut inside the name: the whole visible name keeps the text colour.
        let long_name = "a_very_long_file_name_that_overflows_everything.rs";
        let (name, dirs, _) = contrast_row(long_name, Some(20), false, false);
        assert!(name.contains('\u{2026}') && name.ends_with(".rs"), "{name}");
        assert_eq!(dirs, "");
        // A picked row keeps the contrast (the pick only adds a background).
        let (name, dirs, bold) = contrast_row("src/app/commit.rs", None, true, false);
        assert_eq!(name, "commit.rs");
        assert!(dirs == "src/app/" && !bold);
        // A rename: the new name is normal, its directory muted.
        let (name, dirs, _) = contrast_row("src/new.rs", None, false, true);
        assert!(name.starts_with("new.rs"), "{name}");
        assert_eq!(dirs, "src/");
    }
}
