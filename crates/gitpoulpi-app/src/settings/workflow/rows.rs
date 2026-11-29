//! The Workflow page's rows: General (template, detection, hooks, issue flow,
//! problems, where it is saved), and the rows of the selected base, topic type
//! or finish rule.

use super::values::{
    finish_mode_options, finish_mode_value, issue_mode_options, issue_mode_value, list_text,
    sample_fields, strategy_options, strategy_value,
};
use super::{WfButton, WfCtx, WfKind, WfTarget, WorkflowDraft};
use crate::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_core::workflow::{
    validate, BranchPattern, Classification, Detection, TopicType, Workflow, WorkflowTemplate,
};
use gitpoulpi_i18n::msg::settings_workflow as t;
use gitpoulpi_session::workflow_path_for;

fn text(label: &str, value: &str, target: WfTarget, help: &str) -> Row {
    Row::plain(
        label,
        Control::Text(value.to_string()),
        Target::Workflow(target),
    )
    .with_help(help)
}

fn combo(
    label: &str,
    options: Vec<(String, String)>,
    value: &str,
    custom: bool,
    target: WfTarget,
    help: &str,
) -> Row {
    Row::plain(
        label,
        Control::Combo {
            options,
            value: value.to_string(),
            custom,
        },
        Target::Workflow(target),
    )
    .with_help(help)
}

fn toggle(label: &str, on: bool, target: WfTarget, help: &str) -> Row {
    Row::plain(label, Control::Toggle(on), Target::Workflow(target)).with_help(help)
}

fn button(label: &str, button: WfButton, help: &str) -> Row {
    let row = Row::button(label, Action::Workflow(button));
    if help.is_empty() {
        row
    } else {
        row.with_help(help)
    }
}

fn info(label: &str, text: String) -> Row {
    Row::plain(label, Control::Info(text), Target::None)
}

fn shared_label(cx: &WfCtx) -> String {
    format!("{}/{}", cx.state_dir, gitpoulpi_session::WORKFLOW_FILE)
}

impl WorkflowDraft {
    /// Workflow > General: the template, hooks, issue flow and where it is
    /// saved, none of them a rule's own. The save bar is the last row.
    pub fn general_rows(&self, cx: &WfCtx) -> Vec<Row> {
        let mut rows = self.general_body(cx, self.draft(cx));
        rows.push(self.save_bar(cx));
        rows
    }

    /// Workflow > the rules tab: the rows of the selected base, topic type or
    /// finish rule. The save bar is the last row.
    pub fn item_rows(&self, cx: &WfCtx) -> Vec<Row> {
        let wf = self.draft(cx);
        let mut rows = match self.kind(cx) {
            WfKind::General => vec![Row::heading(t::NO_RULES.get())],
            WfKind::Base => self.base_rows(cx, wf),
            WfKind::Topic => self.topic_rows(cx, wf),
            WfKind::Finish => self.finish_rows(cx, wf),
        };
        rows.push(self.save_bar(cx));
        rows
    }

    /// The save bar: whether there are unsaved changes, the two Save buttons
    /// and Discard.
    fn save_bar(&self, cx: &WfCtx) -> Row {
        let dirty = self.dirty(cx);
        let label = if dirty {
            t::UNSAVED.get()
        } else {
            t::NO_CHANGES.get()
        };
        let mut discard = Btn::new(t::DISCARD.get(), Action::Workflow(WfButton::Discard));
        discard.enabled = dirty;
        Row::buttons(
            label,
            vec![
                Btn::new(t::SAVE_SHARED.get(), Action::Workflow(WfButton::SaveShared)),
                Btn::new(t::SAVE_MINE.get(), Action::Workflow(WfButton::SaveMine)),
                discard,
            ],
        )
    }

    fn base_options(&self, cx: &WfCtx, except: Option<usize>) -> Vec<(String, String)> {
        let mut out = vec![(t::NONE.get().to_string(), String::new())];
        for (i, b) in self.draft(cx).bases.iter().enumerate() {
            if Some(i) != except && !b.name.is_empty() {
                out.push((b.name.clone(), b.name.clone()));
            }
        }
        out
    }

    fn general_body(&self, cx: &WfCtx, wf: &Workflow) -> Vec<Row> {
        let mut f: Vec<Row> = Vec::new();
        f.push(Row::heading(t::HEADING_TEMPLATE.get()));
        f.push(
            Row::plain(
                t::TEMPLATE.get(),
                Control::Combo {
                    options: WorkflowTemplate::ALL
                        .iter()
                        .map(|tp| (tp.label().to_string(), tp.id().to_string()))
                        .collect(),
                    value: wf.template.id().to_string(),
                    custom: false,
                },
                Target::Workflow(WfTarget::Template),
            )
            .with_help(t::TEMPLATE_HELP.get()),
        );
        f.push(button(
            t::DETECT.get(),
            WfButton::Detect,
            t::DETECT_HELP.get(),
        ));
        if let Some(found) = &self.detections {
            f.extend(self.detection_rows(found));
        }
        let imports = cx.imports.to_vec();
        if let Some(import) = imports.first() {
            f.push(info(t::IMPORT_FOUND.get(), import.source.clone()));
            for note in &import.notes {
                f.push(info("", note.clone()));
            }
            f.push(button(
                t::IMPORT.get(),
                WfButton::Import,
                t::IMPORT_HELP.get(),
            ));
        }
        if let Some(note) = &self.notice {
            f.push(info(t::NOTICE.get(), note.clone()));
        }

        // -- hooks -----------------------------------------------------------
        f.push(Row::heading(t::HEADING_HOOKS.get()));
        f.push(info("", t::HOOKS_WARNING.get().to_string()));
        f.push(
            Row::plain(
                t::HOOK_AFTER_START.get(),
                Control::Area(wf.hooks.after_start.join("\n")),
                Target::Workflow(WfTarget::HookAfterStart),
            )
            .with_help(t::HOOK_HELP.get())
            .with_warning(t::HOOKS_WARNING.get()),
        );
        f.push(
            Row::plain(
                t::HOOK_BEFORE_FINISH.get(),
                Control::Area(wf.hooks.before_finish.join("\n")),
                Target::Workflow(WfTarget::HookBeforeFinish),
            )
            .with_help(t::HOOK_HELP.get())
            .with_warning(t::HOOKS_WARNING.get()),
        );

        // -- issue flow (carried; used by the host-driven flows) ----------------
        f.push(Row::heading(t::HEADING_ISSUE_FLOW.get()));
        let flow = wf.issue_flow.clone().unwrap_or_default();
        f.push(combo(
            t::ISSUE_MODE.get(),
            issue_mode_options(),
            &issue_mode_value(flow.mode),
            false,
            WfTarget::IssueMode,
            t::ISSUE_MODE_HELP.get(),
        ));
        f.push(text(
            t::ISSUE_TITLE.get(),
            flow.issue_title.as_deref().unwrap_or(""),
            WfTarget::IssueTitle,
            t::ISSUE_TITLE_HELP.get(),
        ));
        f.push(text(
            t::ISSUE_LABELS.get(),
            &list_text(&flow.issue_labels),
            WfTarget::IssueLabels,
            t::ISSUE_LABELS_HELP.get(),
        ));
        f.push(text(
            t::ISSUE_BRANCH.get(),
            flow.branch_from_issue.as_deref().unwrap_or(""),
            WfTarget::IssueBranch,
            t::ISSUE_BRANCH_HELP.get(),
        ));
        f.push(text(
            t::ISSUE_WAIT.get(),
            flow.wait_for.as_deref().unwrap_or(""),
            WfTarget::IssueWaitFor,
            t::ISSUE_WAIT_HELP.get(),
        ));

        // -- problems ----------------------------------------------------------
        let problems = validate(wf);
        if !problems.is_empty() {
            f.push(Row::heading(t::HEADING_PROBLEMS.get()));
            for p in problems {
                f.push(info("", p).with_warning(t::PROBLEM.get()));
            }
        }

        // -- where it is saved ---------------------------------------------------
        f.push(Row::heading(t::SHARED_FILE.get()));
        let path = workflow_path_for(cx.repo_root, cx.state_dir);
        let state = if path.exists() {
            t::SHARED_EXISTS.get()
        } else {
            t::SHARED_MISSING.get()
        };
        f.push(info("", format!("{} ({state})", shared_label(cx))));
        f.push(info("", t::SAVE_SHARED_HELP.get().to_string()));
        f.push(info("", t::SAVE_MINE_HELP.get().to_string()));
        f
    }

    fn base_rows(&self, cx: &WfCtx, wf: &Workflow) -> Vec<Row> {
        let base = self.sel.base.min(wf.bases.len().saturating_sub(1));
        let b = &wf.bases[base];
        vec![
            Row::heading(t::HEADING_BASES.get()),
            text(
                t::BASE_NAME.get(),
                &b.name,
                WfTarget::BaseName,
                t::BASE_NAME_HELP.get(),
            ),
            text(
                t::BASE_ALIASES.get(),
                &list_text(&b.names),
                WfTarget::BaseAliases,
                t::BASE_ALIASES_HELP.get(),
            ),
            combo(
                t::BASE_PARENT.get(),
                self.base_options(cx, Some(base)),
                b.parent.as_deref().unwrap_or(""),
                false,
                WfTarget::BaseParent,
                t::BASE_PARENT_HELP.get(),
            ),
            toggle(
                t::BASE_PROTECTED.get(),
                b.protected,
                WfTarget::BaseProtected,
                t::BASE_PROTECTED_HELP.get(),
            ),
            combo(
                t::BASE_MERGE.get(),
                strategy_options(),
                &strategy_value(b.merge),
                false,
                WfTarget::BaseMerge,
                t::BASE_MERGE_HELP.get(),
            ),
            toggle(
                t::BASE_TAG.get(),
                b.tag_on_merge,
                WfTarget::BaseTag,
                t::BASE_TAG_HELP.get(),
            ),
            toggle(
                t::BASE_ENVIRONMENT.get(),
                b.environment,
                WfTarget::BaseEnvironment,
                t::BASE_ENVIRONMENT_HELP.get(),
            ),
        ]
    }

    fn topic_rows(&self, cx: &WfCtx, wf: &Workflow) -> Vec<Row> {
        let topic = self.sel.topic.min(wf.topics.len().saturating_sub(1));
        let tp = &wf.topics[topic];
        let mut f = vec![
            Row::heading(t::HEADING_TOPICS.get()),
            text(
                t::TOPIC_ID.get(),
                &tp.id,
                WfTarget::TopicId,
                t::TOPIC_ID_HELP.get(),
            ),
            text(
                t::TOPIC_LABEL.get(),
                &tp.label,
                WfTarget::TopicLabel,
                t::TOPIC_LABEL_HELP.get(),
            ),
        ];
        let mut pattern = text(
            t::TOPIC_PATTERN.get(),
            &tp.pattern,
            WfTarget::TopicPattern,
            t::TOKEN_HELP.get(),
        );
        if let Err(e) = BranchPattern::parse(&tp.pattern) {
            pattern = pattern.with_warning(&e.to_string());
        }
        f.push(pattern);
        f.extend(self.pattern_preview(cx, wf, tp));
        f.push(text(
            t::TOPIC_MORE.get(),
            &list_text(&tp.patterns),
            WfTarget::TopicMore,
            t::TOPIC_MORE_HELP.get(),
        ));
        f.push(text(
            t::TOPIC_REGEX.get(),
            tp.regex.as_deref().unwrap_or(""),
            WfTarget::TopicRegex,
            t::TOPIC_REGEX_HELP.get(),
        ));
        f.push(combo(
            t::TOPIC_PARENT.get(),
            self.base_options(cx, None),
            tp.parent.as_deref().unwrap_or(""),
            true,
            WfTarget::TopicParent,
            t::TOPIC_PARENT_HELP.get(),
        ));
        f.push(combo(
            t::FINISH_MODE.get(),
            finish_mode_options(),
            &finish_mode_value(tp.finish_mode),
            false,
            WfTarget::TopicFinishMode,
            t::FINISH_MODE_HELP.get(),
        ));
        f.push(toggle(
            t::DELETE_AFTER.get(),
            tp.delete_after_finish,
            WfTarget::TopicDelete,
            t::DELETE_AFTER_HELP.get(),
        ));
        f
    }

    fn finish_rows(&self, cx: &WfCtx, wf: &Workflow) -> Vec<Row> {
        let topic = self.sel.topic.min(wf.topics.len().saturating_sub(1));
        let tp = &wf.topics[topic];
        let fin = self.sel.finish.min(tp.finish.len().saturating_sub(1));
        let target = &tp.finish[fin];
        vec![
            Row::heading(t::GROUP_FINISH.get()),
            combo(
                t::FINISH_INTO.get(),
                self.base_options(cx, None)
                    .into_iter()
                    .filter(|(_, v)| !v.is_empty())
                    .collect(),
                &target.into,
                true,
                WfTarget::FinishInto,
                t::FINISH_INTO_HELP.get(),
            ),
            combo(
                t::FINISH_MERGE.get(),
                strategy_options(),
                &strategy_value(target.merge),
                false,
                WfTarget::FinishMerge,
                t::FINISH_MERGE_HELP.get(),
            ),
            text(
                t::FINISH_TAG.get(),
                target.tag.as_deref().unwrap_or(""),
                WfTarget::FinishTag,
                t::FINISH_TAG_HELP.get(),
            ),
        ]
    }

    /// The rows showing what Detect found.
    fn detection_rows(&self, found: &[Detection]) -> Vec<Row> {
        let mut rows = Vec::new();
        let Some(best) = found.first() else {
            return rows;
        };
        rows.push(info(
            t::DETECT_BEST_ROW.get(),
            t::detect_best(best.template.label(), u64::from(best.score)),
        ));
        let bases: Vec<String> = best.bases.iter().filter_map(|b| b.found.clone()).collect();
        rows.push(info(
            t::DETECT_BASES.get(),
            if bases.is_empty() {
                t::NONE_FOUND.get().to_string()
            } else {
                list_text(&bases)
            },
        ));
        for topic in best.topics.iter().filter(|tp| tp.count > 0) {
            rows.push(info(
                t::DETECT_TOPIC_ROW.get(),
                t::detect_topic(topic.count as u64, &topic.id, list_text(&topic.examples)),
            ));
        }
        rows.push(info(t::DETECT_UNMATCHED.get(), best.unmatched.to_string()));
        let scores: Vec<String> = found
            .iter()
            .map(|d| format!("{} {}", d.template.label(), d.score))
            .collect();
        rows.push(info(t::DETECT_SCORES.get(), list_text(&scores)));
        rows.push(button(
            t::USE_DETECTED.get(),
            WfButton::UseDetected,
            t::USE_DETECTED_HELP.get(),
        ));
        rows
    }

    /// The branches a pattern matches now and a name it would create.
    fn pattern_preview(&self, cx: &WfCtx, wf: &Workflow, topic: &TopicType) -> Vec<Row> {
        let mut rows = Vec::new();
        let compiled = wf.compile();
        let matched: Vec<String> = cx
            .branches
            .iter()
            .cloned()
            .filter(|n| {
                matches!(
                    compiled.classify(n),
                    Classification::Topic { type_id, .. } if type_id == topic.id
                )
            })
            .collect();
        let shown: Vec<String> = matched.iter().take(4).cloned().collect();
        rows.push(info(
            t::PREVIEW_MATCHES.get(),
            if matched.is_empty() {
                t::NONE_FOUND.get().to_string()
            } else if matched.len() > shown.len() {
                t::preview_more(list_text(&shown), (matched.len() - shown.len()) as u64)
            } else {
                list_text(&shown)
            },
        ));
        if let Ok(pattern) = BranchPattern::parse(&topic.pattern) {
            if let Ok(name) = pattern.render(&sample_fields(&pattern)) {
                rows.push(info(t::PREVIEW_CREATES.get(), name));
            }
        }
        rows
    }
}
