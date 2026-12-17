//! The file lists' row model, shared by both frontends: a flat list of full paths ("Path") or a
//! collapsible directory tree ("Tree"), for the working-changes lists and a commit's changed files.
//!
//! The tree walk is a pure `&[PathBuf] -> Vec<TreeRow>` function; the caller decides how a row is
//! painted and what clicking it does.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Whether a file list is shown as flat full paths or as a directory
/// tree: the `Path`/`Tree` segmented control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileListMode {
    Path,
    Tree,
}

impl FileListMode {
    pub fn toggled(self) -> Self {
        match self {
            FileListMode::Path => FileListMode::Tree,
            FileListMode::Tree => FileListMode::Path,
        }
    }
}

/// One row produced by the tree walk. `File` carries an index back into
/// the slice it was built from rather than a borrowed entry, so the same
/// walk serves the working tree (`StatusEntry`) and a commit's changed
/// files (`FileDiff`) without being generic over either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeRow {
    Folder {
        depth: usize,
        /// Full path of the folder, used as the collapse-set key.
        path: PathBuf,
        label: String,
        collapsed: bool,
        /// Files under this folder, subfolders included, counted when the
        /// rows are built. Only a collapsed folder carries it (its files are
        /// hidden, the count says what is behind the row); an expanded one
        /// is 0 and draws nothing extra.
        files: usize,
    },
    File {
        depth: usize,
        label: String,
        index: usize,
    },
}

impl TreeRow {
    /// A row the user can act on (stage, open a diff, ...). Folder rows
    /// are navigation only, so callers skip them when mapping a selection
    /// to a file.
    pub fn file_index(&self) -> Option<usize> {
        match self {
            TreeRow::File { index, .. } => Some(*index),
            TreeRow::Folder { .. } => None,
        }
    }
}

/// Directory components of `path`, i.e. everything but the file name.
fn parent_components(path: &Path) -> Vec<String> {
    let mut parts: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.pop(); // the file name itself
    parts
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Orders two paths for the tree walk. Component by component; at the first
/// difference a folder (the component is not the path's last) sorts before a
/// sibling file when `folders_first`, else plain name order.
fn tree_cmp(a: &Path, b: &Path, folders_first: bool) -> std::cmp::Ordering {
    if !folders_first {
        return a.cmp(b);
    }
    let mut ai = a.components().peekable();
    let mut bi = b.components().peekable();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                if x != y {
                    let x_dir = ai.peek().is_some();
                    let y_dir = bi.peek().is_some();
                    return y_dir.cmp(&x_dir).then_with(|| x.cmp(&y));
                }
            }
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
        }
    }
}

/// The tree rows of `paths`: `folders_first` orders a folder before its sibling files, `keep` drops the
/// paths it refuses (the LFS-only pre-filter), `filter` keeps the paths containing it. `TreeRow::File::index`
/// points into `paths`.
pub fn build_tree_rows_kept(
    paths: &[PathBuf],
    mode: FileListMode,
    collapsed: &HashSet<PathBuf>,
    filter: &str,
    folders_first: bool,
    keep: Option<&dyn Fn(&Path) -> bool>,
) -> Vec<TreeRow> {
    let needle = filter.to_lowercase();
    let mut kept: Vec<(usize, &PathBuf)> = paths
        .iter()
        .enumerate()
        .filter(|(_, p)| keep.is_none_or(|k| k(p)))
        .filter(|(_, p)| needle.is_empty() || p.to_string_lossy().to_lowercase().contains(&needle))
        .collect();

    if mode == FileListMode::Path {
        return kept
            .into_iter()
            .map(|(index, p)| TreeRow::File {
                depth: 0,
                label: p.to_string_lossy().into_owned(),
                index,
            })
            .collect();
    }

    // Folders before their siblings' files when `folders_first`, stable
    // within a level.
    kept.sort_by(|(_, a), (_, b)| tree_cmp(a, b, folders_first));

    let mut rows = Vec::new();
    // Files behind each outermost collapsed folder: counted in this one pass
    // (the descent already stops at it), so the cost is one map bump per
    // hidden file and nothing for a tree with no collapsed folder.
    let mut hidden_files: std::collections::HashMap<PathBuf, usize> =
        std::collections::HashMap::new();
    // The directory stack currently "open" in the output, as components.
    let mut open: Vec<String> = Vec::new();

    for (index, path) in kept {
        let dirs = parent_components(path);

        // Unwind to the deepest shared ancestor.
        let shared = open
            .iter()
            .zip(dirs.iter())
            .take_while(|(a, b)| a == b)
            .count();
        open.truncate(shared);

        // Descend into the new directories, emitting a row for each, but
        // stop the moment any ancestor is collapsed. The collapsed ancestor
        // may have been emitted on an EARLIER iteration and so already be
        // inside `open`, in which case `shared` skips right past it and the
        // descent would emit its children; so the check runs over the whole
        // path, not just the newly-entered part.
        let mut hidden = false;
        for (depth, part) in dirs.iter().enumerate() {
            let folder_path: PathBuf = dirs[..=depth].iter().collect();
            let is_collapsed = collapsed.contains(&folder_path);
            if depth >= shared {
                rows.push(TreeRow::Folder {
                    depth,
                    path: folder_path.clone(),
                    label: part.clone(),
                    collapsed: is_collapsed,
                    files: 0,
                });
                open.push(part.clone());
            }
            if is_collapsed {
                *hidden_files.entry(folder_path).or_insert(0) += 1;
                hidden = true;
                break;
            }
        }

        if !hidden {
            rows.push(TreeRow::File {
                depth: dirs.len(),
                label: file_label(path),
                index,
            });
        }
    }

    if !hidden_files.is_empty() {
        for row in &mut rows {
            if let TreeRow::Folder { path, files, .. } = row {
                if let Some(n) = hidden_files.get(path) {
                    *files = *n;
                }
            }
        }
    }
    rows
}

/// The muted count after a collapsed folder's name: `(12)`, the files under
/// it, subfolders included. Empty for an expanded folder (`files == 0`).
pub fn folder_count_text(files: usize) -> String {
    if files == 0 {
        String::new()
    } else {
        format!(" ({files})")
    }
}

/// Every folder path appearing in `paths`, for "Collapse All".
pub fn all_folders(paths: &[PathBuf]) -> HashSet<PathBuf> {
    let mut out = HashSet::new();
    for path in paths {
        let dirs = parent_components(path);
        for d in 0..dirs.len() {
            out.insert(dirs[..=d].iter().collect());
        }
    }
    out
}
