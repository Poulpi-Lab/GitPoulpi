//! Extracting a folder into a new repository, as the terminal UI does it (`rewrite_view/paths.rs`): the
//! preview of a recipe that extracts a directory first asks how (a clone, in place, or a submodule of this
//! repository); a clone or a submodule then asks with the folder picker where the new repository goes, and
//! it is created in a new folder of the chosen one named after the extracted directory. The Summary says
//! what will be made and where; after the apply the result says what was made and the new repository opens
//! in a tab.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::rewrite::ExtractMode;
use gitpoulpi_i18n::msg::rewrite_paths as p;
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_i18n::M;
use gpui_kit::{Context, Window};

use super::{RewriteEvent, RewriteView};

/// The answers of the extract question, in order (the terminal UI's `EXTRACT_CHOICES`).
pub const EXTRACT_CHOICES: [(ExtractMode, M); 3] = [
    (ExtractMode::Clone, t::Q_EXTRACT_CLONE),
    (ExtractMode::InPlace, t::Q_EXTRACT_IN_PLACE),
    (ExtractMode::Submodule, t::Q_EXTRACT_SUBMODULE),
];

/// The note for each way of extracting, in the order of [`EXTRACT_CHOICES`].
const NOTES: [M; 3] = [p::NOTE_CLONE, p::NOTE_IN_PLACE, p::NOTE_SUBMODULE];

/// What the extraction keeps besides the recipe.
#[derive(Default)]
pub struct PathsState {
    /// The answer of the question for this run.
    pub mode: Option<ExtractMode>,
    /// Where the new repository goes (a clone or a submodule).
    pub target: Option<PathBuf>,
    /// The apply on its way: how, and where.
    applying: Option<(ExtractMode, PathBuf)>,
    /// What the last apply made, for the result.
    pub done: Option<(ExtractMode, PathBuf)>,
}

/// The question's prompt with what the highlighted way does.
pub fn extract_prompt(cursor: usize) -> String {
    let base = t::Q_EXTRACT_PROMPT.get();
    match NOTES.get(cursor) {
        Some(note) => format!("{base}  {}", note.get()),
        None => base.to_string(),
    }
}

/// `parent/name`, or `parent/name-2`... when that exists and is not empty.
pub fn free_target(parent: &Path, name: &str) -> PathBuf {
    let free = |p: &Path| match std::fs::read_dir(p) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => true,
    };
    let plain = parent.join(name);
    if free(&plain) {
        return plain;
    }
    (2..)
        .map(|n| parent.join(format!("{name}-{n}")))
        .find(|p| free(p))
        .expect("an unbounded counter finds a free name")
}

impl RewriteView {
    /// The answer of the extract question for this run, and where the new repository goes.
    pub fn extraction_choice(&self) -> (Option<ExtractMode>, Option<&Path>) {
        (self.paths.mode, self.paths.target.as_deref())
    }

    /// The last segment of the extracted directory: the new repository's folder name.
    fn extract_name(&self) -> String {
        self.recipe
            .extraction()
            .and_then(|(dir, _)| dir.trim_matches('/').rsplit('/').next())
            .filter(|n| !n.is_empty())
            .unwrap_or("extracted")
            .to_string()
    }

    /// The answer to the extract question: in place goes straight to the preview, the others first ask
    /// where the new repository goes.
    pub(super) fn choose_extract_mode(
        &mut self,
        mode: ExtractMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mode == ExtractMode::InPlace {
            self.paths.mode = Some(mode);
            self.paths.target = None;
            return self.preview(cx);
        }
        let start = self
            .paths
            .target
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .or_else(gitpoulpi_config::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let name = self.extract_name();
        let me = cx.entity().downgrade();
        crate::folder_picker::open(
            window,
            cx,
            crate::folder_picker::Spec {
                confirm: p::PICK_CONFIRM.get().to_string(),
                ..crate::folder_picker::Spec::select_folder(p::PICK_TITLE.get())
            },
            &start.to_string_lossy(),
            move |dir, _, cx| {
                let _ = me.update(cx, |this, cx| this.extract_into(mode, &dir, &name, cx));
            },
        );
    }

    /// The folder picked for a clone or a submodule: the new repository goes in a free folder of it.
    pub fn extract_into(
        &mut self,
        mode: ExtractMode,
        dir: &Path,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        self.paths.mode = Some(mode);
        self.paths.target = Some(free_target(dir, name));
        self.preview(cx);
    }

    /// Where the apply sends the new repository, when the answer was a clone or a submodule.
    pub(super) fn extract_target(&mut self) -> Option<PathBuf> {
        let mode = self.paths.mode?;
        if mode == ExtractMode::InPlace {
            return None;
        }
        let target = self.paths.target.clone()?;
        self.paths.applying = Some((mode, target.clone()));
        Some(target)
    }

    /// An apply finished: remembers what it made and opens the new repository in a tab.
    pub(super) fn paths_applied(&mut self, cx: &mut Context<Self>) {
        self.paths.done = self.paths.applying.take();
        if let Some((_, target)) = &self.paths.done {
            cx.emit(RewriteEvent::OpenRepo(target.clone()));
        }
        self.paths.target = None;
        self.paths.mode = None;
    }

    /// The apply failed or was refused: nothing was made.
    pub(super) fn paths_apply_failed(&mut self) {
        self.paths.applying = None;
    }

    /// The first line of the result: what was rewritten, or what the extraction made.
    pub(super) fn result_headline(&self, commits_changed: u64) -> String {
        match &self.paths.done {
            Some((ExtractMode::Clone, path)) => p::done_extracted_clone(path.display()),
            Some((ExtractMode::Submodule, path)) => p::done_extracted_submodule(path.display()),
            _ => t::done_summary(commits_changed),
        }
    }

    /// The Summary lines of a preview that extracts into a new repository.
    pub fn extract_summary(&self) -> Vec<String> {
        let target = self
            .paths
            .target
            .as_ref()
            .map(|path| p::sum_extract_target(path.display()));
        let head = match self.paths.mode {
            Some(ExtractMode::Clone) => p::SUM_EXTRACT_CLONE,
            Some(ExtractMode::Submodule) => p::SUM_EXTRACT_SUBMODULE,
            _ => return Vec::new(),
        };
        [Some(head.get().to_string()), target]
            .into_iter()
            .flatten()
            .collect()
    }
}
