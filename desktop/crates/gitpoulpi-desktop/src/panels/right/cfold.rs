//! Folding the folders of a commit's changed files in Tree mode (`z`, `=`, `-`, `*`, `_` of the `log_files`
//! context). "Below" means the folder of the file under the cursor and the folders inside it.

use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gpui_kit::{App, Context, Window};

use super::{Mode, RightPanel};

impl RightPanel {
    /// Rows of a commit's files hidden by a folded folder are dropped from `rows`.
    pub(super) fn apply_commit_folds(&mut self) {
        if self.commit_collapsed.is_empty() {
            return;
        }
        let folded = &self.commit_collapsed;
        self.rows
            .retain(|r| !folded.iter().any(|f| r.path.starts_with(&format!("{f}/"))));
    }

    fn commit_folders(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in self.files.iter() {
            let path = f.path.to_string_lossy().into_owned();
            let mut prefix = String::new();
            let parts: Vec<&str> = path.split('/').collect();
            for part in parts.iter().take(parts.len().saturating_sub(1)) {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                if !out.contains(&prefix) {
                    out.push(prefix.clone());
                }
            }
        }
        out
    }

    /// Folds or unfolds the commit's folders. Only Tree mode has folders. "Below" is the folder of the file
    /// under the cursor.
    pub fn commit_fold(&mut self, fold: TreeFold, cx: &mut Context<Self>) {
        let root = self
            .selected
            .and_then(|ix| self.files.get(ix))
            .and_then(|f| {
                let p = f.path.to_string_lossy().into_owned();
                p.rsplit_once('/').map(|(dir, _)| dir.to_string())
            });
        self.commit_fold_at(fold, root, cx);
    }

    /// [`Self::commit_fold`] with the folder "below" names (a folder row's menu).
    pub fn commit_fold_at(&mut self, fold: TreeFold, root: Option<String>, cx: &mut Context<Self>) {
        if !self.tree || !matches!(self.mode, Mode::Commit(..) | Mode::Compare(..)) {
            return;
        }
        let under = |p: &str, root: &str| p == root || p.starts_with(&format!("{root}/"));
        match fold {
            TreeFold::ExpandAll => self.commit_collapsed.clear(),
            TreeFold::CollapseAll => {
                self.commit_collapsed = self.commit_folders().into_iter().collect()
            }
            TreeFold::ExpandBelow => {
                if let Some(root) = root {
                    self.commit_collapsed.retain(|p| !under(p, &root));
                }
            }
            TreeFold::CollapseBelow => {
                if let Some(root) = root {
                    let all = self.commit_folders();
                    self.commit_collapsed
                        .extend(all.into_iter().filter(|p| under(p, &root)));
                }
            }
        }
        self.rebuild_rows(cx);
    }

    /// `z`: fold every folder, or unfold them all when some are folded.
    pub fn commit_toggle_fold_all(&mut self, cx: &mut Context<Self>) {
        let fold = if self.commit_collapsed.is_empty() {
            TreeFold::CollapseAll
        } else {
            TreeFold::ExpandAll
        };
        self.commit_fold(fold, cx);
    }

    /// `/`: the keyboard goes to the files filter.
    pub fn focus_commit_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::Focusable as _;
        self.filter.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// What the Filter files field holds.
    pub fn commit_filter_text(&self, cx: &App) -> String {
        self.filter.read(cx).value().to_string()
    }

    /// Whether the Filter files field has the keyboard.
    pub fn commit_filter_focused(&self, window: &Window, cx: &App) -> bool {
        use gpui_kit::Focusable as _;
        self.filter.read(cx).focus_handle(cx).is_focused(window)
    }

    /// How many folders of the commit are folded.
    pub fn commit_folded_count(&self) -> usize {
        self.commit_collapsed.len()
    }
}
