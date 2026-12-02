//! The "which file?" picker of an ignore / treat-as rule (the terminal UI's `PickerKind::RuleFile`): every
//! rule row of a file menu, a folder menu or a selection menu asks which `.gitignore` / `.gitattributes` the
//! rule goes into before writing it. The rows are `gitpoulpi_app::rule_files` (the repository's root file,
//! the file of each folder down to the path's own, the per-clone file), the root file is the default.
//! Enter writes the rule into the highlighted file; Esc writes nothing.

use gitpoulpi_app::rule_files::rule_file_choices;
use gitpoulpi_core::domain::{rule_pattern, RuleKind, RuleScope, Treat};
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::overlays as ov;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::commands::picker::{self, PickRow, Provider, Texts};
use std::rc::Rc;

impl Workspace {
    /// Asks which file a rule about `paths` (repository-relative, `/` separated) goes into, then writes it.
    /// Says so on the status line instead when no path can be named at `scope` (an extension rule on a file
    /// without one).
    pub(in crate::app) fn pick_rule_file(
        &mut self,
        kind: RuleKind,
        paths: Vec<String>,
        scope: RuleScope,
        treat: Option<Treat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths: Vec<String> = paths
            .iter()
            .map(|p| p.replace('\\', "/"))
            .filter(|p| rule_pattern(kind, kind.file_name(), p, scope).is_some())
            .collect();
        let Some(first) = paths.first().cloned() else {
            return self.say(msg::status_list::NO_EXTENSION.get(), cx);
        };
        let root = self.backend.repo_root();
        let rows = rule_file_choices(kind, &first, scope, &root);
        let total = rows.len();
        let title = move |shown: usize, total: usize| match treat {
            None => ov::rule_file_title_ignore(shown, total),
            Some(Treat::Binary) => ov::rule_file_title_binary(shown, total),
            Some(Treat::Text) => ov::rule_file_title_text(shown, total),
        };
        let me = cx.weak_entity();
        let source: Vec<(String, String)> = rows.into_iter().map(|r| (r.label, r.value)).collect();
        // The terminal UI's `LanguagePicker::filtered`: the typed text narrows the rows by the palette's
        // fuzzy score, best first, the list's own order between equals.
        let provider: Provider = Rc::new(move |query, _| {
            let query = query.trim().to_lowercase();
            let mut scored: Vec<(i32, usize, &(String, String))> = source
                .iter()
                .enumerate()
                .filter_map(|(i, c)| gitpoulpi_app::palette::score(&c.0, &query).map(|s| (s, i, c)))
                .collect();
            scored.sort_by_key(|(s, i, _)| (-*s, *i));
            scored
                .into_iter()
                .map(|(_, _, (label, file))| {
                    let (me, file, paths) = (me.clone(), file.clone(), paths.clone());
                    PickRow {
                        label: label.clone().into(),
                        shortcut: "".into(),
                        reason: None,
                        dim: false,
                        rule_above: false,
                        run: Rc::new(move |_, cx| {
                            let _ = me.update(cx, |this, cx| {
                                this.write_rule(kind, &paths, scope, treat, &file, cx)
                            });
                        }),
                    }
                })
                .collect()
        });
        let texts = Texts {
            title: Rc::new(title),
            placeholder: "".into(),
            empty: ov::NO_MATCHING_RULE_FILE.get().into(),
        };
        let picker = picker::open(window, cx, texts, provider);
        picker.update(cx, |p, cx| {
            p.set_total(total, cx);
            p.set_hint(ov::RULE_FILE_PICKER_HINT.get(), cx);
        });
    }

    /// Enter on the picker: the rule into `file` (the actions and the status line of the terminal UI's
    /// `rule_file_action` / `rule_file_extra_actions`).
    fn write_rule(
        &mut self,
        kind: RuleKind,
        paths: &[String],
        scope: RuleScope,
        treat: Option<Treat>,
        file: &str,
        cx: &mut Context<Self>,
    ) {
        let default = kind.file_name();
        let arg = (file != default).then(|| file.to_string());
        let Some(first) = paths.first() else {
            return;
        };
        let Some(pattern) = rule_pattern(kind, file, first, scope) else {
            return self.say(ov::NO_MATCHING_RULE_FILE.get(), cx);
        };
        match kind {
            RuleKind::Ignore => {
                let mut seen = vec![pattern.clone()];
                self.backend.submit(Action::AddToGitignore {
                    pattern: pattern.clone(),
                    file: arg.clone(),
                });
                for path in paths.iter().skip(1) {
                    let Some(more) = rule_pattern(kind, file, path, scope) else {
                        continue;
                    };
                    if seen.contains(&more) {
                        continue;
                    }
                    seen.push(more.clone());
                    self.backend.submit(Action::AddToGitignore {
                        pattern: more,
                        file: arg.clone(),
                    });
                }
                let said = if seen.len() > 1 {
                    msg::pane_menu::ignoring_many(seen.len(), file)
                } else {
                    msg::status_list::ignoring_in(&pattern, file)
                };
                self.say(said, cx);
            }
            RuleKind::Attributes => {
                let Some(treat) = treat else {
                    return;
                };
                let said = match treat {
                    Treat::Binary => msg::status_list::treating_binary(first, &pattern, file),
                    Treat::Text => msg::status_list::treating_text(first, &pattern, file),
                };
                // The file menu's next row reads what this will do.
                let root = self.backend.repo_root();
                for path in paths {
                    gitpoulpi_link::binary_hint::record(
                        &root,
                        std::path::Path::new(path),
                        treat == Treat::Binary,
                    );
                }
                self.backend.submit(Action::TreatAs {
                    paths: paths.to_vec(),
                    scope,
                    treat,
                    file: arg,
                });
                self.say(said, cx);
            }
        }
    }
}
