//! The Sequences page as data: the master lists of its two faces (the
//! sequences, then the steps of the selected one), the detail rows, the labels
//! and the list gestures on plain definitions.
//!
//! A frontend fills a [`SeqCtx`] (the sequences it lists, the selection, the
//! shortcut text of each sequence, whether AI is offered, the names the
//! option pickers draw from), calls [`list_spec`] and [`detail_rows`], and
//! turns the gestures into [`new_sequence`], [`duplicate`],
//! [`reorder_ids`] and [`apply_steps_op`]. Storage stays with the frontend
//! (`gitpoulpi_config::sequences` writes the files, the trust of a
//! repository's file, the registry refresh and the shortcut capture).
//! [`SeqButton::Shortcut`] is the frontend-provided step: the page only says
//! the button exists and whether it is enabled.

pub mod write;

use super::lists::{unique_id, AddKind, ListItem, ListOp, ListSpec, Mark};
use super::{Btn, Control, Row, Target};
use crate::palette::{command_id, PALETTE_COMMANDS};
use gitpoulpi_config::sequences::{
    self as seqs, OptionKind, PauseMode, Scope, SequenceDef, StepKind,
};
use gitpoulpi_config::AiProfile;
use gitpoulpi_i18n::msg::{settings_profiles as profiles, settings_sequences as t};

/// Rows of the Sequences page that are not plain config keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeqTarget {
    Name,
    Id,
    Description,
    Scope,
    Pause,
    /// The selected step's option at this index of its vocabulary entry.
    Option(usize),
}

/// The buttons of the Sequences page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeqButton {
    /// Opens the shortcut capture (the frontend's own step).
    Shortcut,
    ClearShortcut,
    EditSteps,
    CloseSteps,
    RunNow,
    EditWithAi,
}

/// The scopes in the order the Scope choice offers them.
pub const SCOPES: [Scope; 3] = [Scope::Installation, Scope::Machine, Scope::Repo];

pub fn scope_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Installation => t::SCOPE_INSTALLATION.get(),
        Scope::Machine => t::SCOPE_MACHINE.get(),
        Scope::Repo => t::SCOPE_REPO.get(),
    }
}

/// The group header of a scope in the master list.
pub fn group_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Installation => t::GROUP_INSTALLATION.get(),
        Scope::Machine => t::GROUP_MACHINE.get(),
        Scope::Repo => t::GROUP_REPO.get(),
    }
}

pub fn pause_label(mode: PauseMode) -> &'static str {
    match mode {
        PauseMode::Default => t::PAUSE_DEFAULT.get(),
        PauseMode::Always => t::PAUSE_ALWAYS.get(),
        PauseMode::Never => t::PAUSE_NEVER.get(),
    }
}

/// The pauses a step offers: `Never` is absent for a step that always asks.
pub fn pause_modes(vocab: Option<&StepKind>) -> Vec<PauseMode> {
    let mut modes = vec![PauseMode::Default, PauseMode::Always];
    if !vocab.is_some_and(|k| k.pause_forced) {
        modes.push(PauseMode::Never);
    }
    modes
}

pub fn option_label(key: &str) -> String {
    match key {
        "name" => t::OPT_NAME.get().into(),
        "message" => t::OPT_MESSAGE.get().into(),
        "branch" => t::OPT_BRANCH.get().into(),
        "open_tab" => t::OPT_OPEN_TAB.get().into(),
        "label" => t::OPT_LABEL.get().into(),
        "profile" => t::OPT_PROFILE.get().into(),
        "remote" => t::OPT_REMOTE.get().into(),
        other => other.to_string(),
    }
}

/// The palette's name for the step `run`, else the id itself.
pub fn step_label(run: &str) -> String {
    PALETTE_COMMANDS
        .iter()
        .find(|e| command_id(&e.command) == run)
        .map(|e| e.display_label().into_owned())
        .unwrap_or_else(|| run.to_string())
}

/// A preset as inserted: its name and description in the UI language.
pub fn localised(mut def: SequenceDef) -> SequenceDef {
    let texts = match def.id.as_str() {
        "backup" => (t::PRESET_BACKUP.get(), t::PRESET_BACKUP_DESC.get()),
        "compose_and_push" => (t::PRESET_COMPOSE.get(), t::PRESET_COMPOSE_DESC.get()),
        "worktree_agent" => (t::PRESET_WORKTREE.get(), t::PRESET_WORKTREE_DESC.get()),
        _ => return def,
    };
    def.name = texts.0.to_string();
    def.description = Some(texts.1.to_string());
    def
}

/// What the page reads.
#[derive(Clone, Copy)]
pub struct SeqCtx<'a> {
    /// Every listed sequence, in the list's order.
    pub entries: &'a [SequenceDef],
    /// The selected sequence (clamped by the caller to `entries`).
    pub index: usize,
    /// The steps face is in front.
    pub in_steps: bool,
    /// The selected step on the steps face.
    pub step: usize,
    /// "Create with AI" / "Edit with AI" are offered.
    pub ai_offered: bool,
    /// The shortcut of a sequence by id, as shown (empty: none).
    pub chord_of: &'a dyn Fn(&str) -> String,
    /// The selected repository sequence has no shortcut yet: its file is not
    /// trusted, so it is not in the registry.
    pub repo_untrusted: bool,
    /// The repository's remotes (the `remote` option's choices).
    pub remote_names: &'a [String],
    /// The AI profiles (the `profile` option's choices).
    pub ai_profiles: &'a [AiProfile],
    /// The labels of the "Open in" entries (the `label` option's choices).
    pub open_in_labels: &'a [String],
}

impl SeqCtx<'_> {
    /// The selected sequence.
    pub fn current(&self) -> Option<&SequenceDef> {
        self.entries
            .get(self.index.min(self.entries.len().saturating_sub(1)))
    }
}

/// The master list of the face in front.
pub fn list_spec(cx: &SeqCtx<'_>) -> ListSpec {
    let Some(cur) = cx.current() else {
        return sequences_spec(cx);
    };
    if !cx.in_steps {
        return sequences_spec(cx);
    }
    let problems = seqs::validate(cur);
    let items = cur
        .steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let mark = problems
                .iter()
                .find(|p| p.step == Some(i))
                .map_or(Mark::None, |p| Mark::Problem(p.reason.clone()));
            ListItem {
                label: step_label(&step.run),
                sub: (step.pause != PauseMode::Default)
                    .then(|| pause_label(step.pause).to_string()),
                mark,
                pristine: step.options.is_empty() && step.pause == PauseMode::Default,
                ..ListItem::default()
            }
        })
        .collect();
    ListSpec {
        title: t::steps_title(if cur.name.trim().is_empty() {
            &cur.id
        } else {
            &cur.name
        }),
        items,
        duplicate: true,
        reorder: true,
        ..ListSpec::default()
    }
}

fn sequences_spec(cx: &SeqCtx<'_>) -> ListSpec {
    let entries = cx.entries;
    let mixed = entries.iter().any(|d| d.scope != entries[0].scope);
    let items = entries
        .iter()
        .map(|d| {
            let mark = seqs::validate(d)
                .into_iter()
                .next()
                .map_or(Mark::None, |p| Mark::Problem(p.reason));
            ListItem {
                label: if d.name.trim().is_empty() {
                    d.id.clone()
                } else {
                    d.name.clone()
                },
                sub: Some((cx.chord_of)(&d.id)).filter(|c| !c.is_empty()),
                mark,
                pristine: d.steps.is_empty() && d.name == t::NEW_NAME.get(),
                group: mixed.then(|| group_label(d.scope).to_string()),
                ..ListItem::default()
            }
        })
        .collect();
    let mut menu = vec![t::MENU_EMPTY.get().to_string()];
    menu.extend(
        seqs::presets()
            .into_iter()
            .map(|p| t::menu_preset(localised(p).name)),
    );
    if cx.ai_offered {
        menu.push(t::MENU_AI.get().to_string());
    }
    ListSpec {
        title: t::LIST_TITLE.get().to_string(),
        items,
        add: AddKind::Menu(menu),
        duplicate: true,
        reorder: true,
        ..ListSpec::default()
    }
}

/// The detail rows of the face in front.
pub fn detail_rows(cx: &SeqCtx<'_>) -> Vec<Row> {
    let Some(cur) = cx.current() else {
        return vec![Row::plain(
            t::NO_SEQUENCES.get(),
            Control::Info(String::new()),
            Target::None,
        )];
    };
    if cx.in_steps {
        step_rows(cx, cur)
    } else {
        sequence_rows(cx, cur)
    }
}

fn sequence_rows(cx: &SeqCtx<'_>, cur: &SequenceDef) -> Vec<Row> {
    let at = cx.index.min(cx.entries.len().saturating_sub(1));
    let mut rows = vec![Row::heading(&t::editing(at + 1, cx.entries.len()))];
    let seq = Target::Sequence;
    rows.push(
        Row::plain(
            t::NAME.get(),
            Control::Text(cur.name.clone()),
            seq(SeqTarget::Name),
        )
        .with_help(t::NAME_HELP.get()),
    );
    rows.push(
        Row::plain(
            t::ID.get(),
            Control::Text(cur.id.clone()),
            seq(SeqTarget::Id),
        )
        .with_help(t::ID_HELP.get()),
    );
    rows.push(
        Row::plain(
            t::DESCRIPTION.get(),
            Control::Text(cur.description.clone().unwrap_or_default()),
            seq(SeqTarget::Description),
        )
        .with_help(t::DESCRIPTION_HELP.get()),
    );
    rows.push(
        Row::plain(
            t::SCOPE.get(),
            Control::Choice {
                options: SCOPES.iter().map(|s| scope_label(*s).to_string()).collect(),
                index: SCOPES.iter().position(|s| *s == cur.scope).unwrap_or(0),
            },
            seq(SeqTarget::Scope),
        )
        .with_help(t::SCOPE_HELP.get()),
    );
    // The shortcut: the button opens the frontend's capture. A repository
    // sequence has one once the repository's file is trusted.
    let chord = (cx.chord_of)(&cur.id);
    let repo = cur.scope == Scope::Repo && cx.repo_untrusted;
    let mut buttons = vec![Btn {
        enabled: !repo,
        ..Btn::new(
            if chord.is_empty() {
                t::SHORTCUT_NONE.get()
            } else {
                &chord
            },
            super::Action::Sequence(SeqButton::Shortcut),
        )
    }];
    if !chord.is_empty() {
        buttons.push(Btn::new(
            t::SHORTCUT_CLEAR.get(),
            super::Action::Sequence(SeqButton::ClearShortcut),
        ));
    }
    rows.push(Row::buttons(t::SHORTCUT.get(), buttons).with_help(if repo {
        t::SHORTCUT_REPO_UNTRUSTED_HELP.get()
    } else {
        t::SHORTCUT_HELP.get()
    }));
    let summary = cur
        .steps
        .iter()
        .map(|s| step_label(&s.run))
        .collect::<Vec<_>>()
        .join(" > ");
    rows.push(Row::plain(
        t::STEPS_ROW.get(),
        Control::Info(if summary.is_empty() {
            t::STEPS_NONE.get().to_string()
        } else {
            summary
        }),
        Target::None,
    ));
    let mut run = vec![
        Btn::new(
            &t::steps_edit(cur.steps.len()),
            super::Action::Sequence(SeqButton::EditSteps),
        ),
        Btn::new(t::RUN_NOW.get(), super::Action::Sequence(SeqButton::RunNow)),
    ];
    if cx.ai_offered {
        run.push(Btn::new(
            t::EDIT_AI.get(),
            super::Action::Sequence(SeqButton::EditWithAi),
        ));
    }
    rows.push(Row::buttons("", run).with_help(t::RUN_NOW_HELP.get()));
    rows.extend(problem_rows(cur, None));
    rows
}

/// The red rows for a sequence's problems (`only_step`: just that step's).
fn problem_rows(cur: &SequenceDef, only_step: Option<usize>) -> Vec<Row> {
    let problems: Vec<_> = seqs::validate(cur)
        .into_iter()
        .filter(|p| only_step.is_none_or(|i| p.step == Some(i)))
        .collect();
    if problems.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![Row::heading(t::PROBLEMS.get())];
    for p in problems {
        let text = match p.step {
            Some(i) => t::step_problem(i + 1, p.reason),
            None => p.reason,
        };
        rows.push(Row::plain("", Control::Info(String::new()), Target::None).with_danger(&text));
    }
    rows
}

fn step_rows(cx: &SeqCtx<'_>, cur: &SequenceDef) -> Vec<Row> {
    let mut rows = vec![Row::button(
        t::CLOSE_STEPS.get(),
        super::Action::Sequence(SeqButton::CloseSteps),
    )];
    let Some(step) = cur.steps.get(cx.step) else {
        rows.push(Row::heading(t::STEPS_NONE.get()));
        return rows;
    };
    let at = cx.step.min(cur.steps.len().saturating_sub(1));
    rows.push(Row::heading(&t::step_heading(
        at + 1,
        cur.steps.len(),
        step_label(&step.run),
    )));
    let Some(vocab) = seqs::step_kind(&step.run) else {
        rows.push(
            Row::plain("", Control::Info(String::new()), Target::None)
                .with_danger(&t::unknown_step(&step.run)),
        );
        return rows;
    };
    rows.push(Row::plain(
        t::STEP_DOES.get(),
        Control::Info(vocab.meaning_en.to_string()),
        Target::None,
    ));
    let modes = pause_modes(Some(vocab));
    let mut pause = Row::plain(
        t::PAUSE.get(),
        Control::Choice {
            options: modes.iter().map(|m| pause_label(*m).to_string()).collect(),
            index: modes.iter().position(|m| *m == step.pause).unwrap_or(0),
        },
        Target::Sequence(SeqTarget::Pause),
    )
    .with_help(t::PAUSE_HELP.get());
    if vocab.pause_forced {
        pause = pause.with_warning(t::PAUSE_FORCED_HELP.get());
    } else if !vocab.pausable {
        pause = pause.with_warning(t::PAUSE_UNNEEDED_HELP.get());
    }
    rows.push(pause);
    for (i, spec) in vocab.options.iter().enumerate() {
        let value = step.options.get(spec.key);
        let target = Target::Sequence(SeqTarget::Option(i));
        let label = option_label(spec.key);
        let mut help = String::new();
        if spec.kind == OptionKind::Template {
            help.push_str(t::OPT_TEMPLATE_HELP.get());
        }
        if spec.required_when_never {
            if !help.is_empty() {
                help.push(' ');
            }
            help.push_str(t::OPT_REQUIRED_HELP.get());
        }
        let text = value.and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut row = match spec.kind {
            OptionKind::Bool => Row::plain(
                &label,
                Control::Toggle(value.and_then(|v| v.as_bool()).unwrap_or(false)),
                target,
            ),
            OptionKind::Choice(choices) => {
                let mut options = vec![t::OPT_UNSET.get().to_string()];
                options.extend(choices.iter().map(|c| c.to_string()));
                let index = choices.iter().position(|c| *c == text).map_or(0, |p| p + 1);
                Row::plain(&label, Control::Choice { options, index }, target)
            }
            OptionKind::Text | OptionKind::Template => match option_choices(cx, spec.key) {
                Some(options) => Row::plain(
                    &label,
                    Control::Combo {
                        options,
                        value: text,
                        custom: true,
                    },
                    target,
                ),
                None => Row::plain(&label, Control::Text(text), target),
            },
        };
        if !help.is_empty() {
            row = row.with_help(&help);
        }
        rows.push(row);
    }
    rows.extend(problem_rows(cur, Some(at)));
    rows
}

/// The values an option is picked from, where the config knows them.
fn option_choices(cx: &SeqCtx<'_>, key: &str) -> Option<Vec<(String, String)>> {
    let mut out = vec![(t::OPT_UNSET.get().to_string(), String::new())];
    match key {
        "remote" => out.extend(cx.remote_names.iter().map(|n| (n.clone(), n.clone()))),
        "profile" => out.extend(cx.ai_profiles.iter().map(|p| {
            let name = if p.name.trim().is_empty() {
                &p.id
            } else {
                &p.name
            };
            (name.clone(), p.id.clone())
        })),
        "label" => out.extend(cx.open_in_labels.iter().map(|l| (l.clone(), l.clone()))),
        _ => return None,
    }
    Some(out)
}

/// The definition an Add menu pick builds (`0`: an empty sequence, then one
/// per preset; a pick past them is "Create with AI", `None`: the frontend
/// opens that). Its id is unique among `entries`.
pub fn new_sequence(pick: usize, entries: &[SequenceDef]) -> Option<SequenceDef> {
    let presets = seqs::presets();
    let mut def = match pick {
        0 => SequenceDef {
            id: "sequence".into(),
            name: t::NEW_NAME.get().to_string(),
            ..SequenceDef::default()
        },
        n if n <= presets.len() => localised(presets[n - 1].clone()),
        _ => return None,
    };
    def.id = unique_id(&def.id, |c| entries.iter().any(|d| d.id == c));
    Some(def)
}

/// The copy of `entries[index]` a Duplicate adds.
pub fn duplicate(entries: &[SequenceDef], index: usize) -> Option<SequenceDef> {
    let mut copy = entries.get(index)?.clone();
    copy.id = unique_id(&copy.id, |c| entries.iter().any(|d| d.id == c));
    copy.name = profiles::duplicate_name(&copy.name);
    Some(copy)
}

/// The ids of the installation's and the repository's sequences after moving
/// `from` to `to` (`None`: the move crosses a group, which is refused).
pub fn reorder_ids(
    entries: &[SequenceDef],
    from: usize,
    to: usize,
) -> Option<(Vec<String>, Vec<String>)> {
    if from >= entries.len() || to >= entries.len() || entries[from].scope != entries[to].scope {
        return None;
    }
    let mut order: Vec<&SequenceDef> = entries.iter().collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    let ids = |repo: bool| -> Vec<String> {
        order
            .iter()
            .filter(|d| (d.scope == Scope::Repo) == repo)
            .map(|d| d.id.clone())
            .collect()
    };
    Some((ids(false), ids(true)))
}

/// A gesture on the steps face: duplicate, remove or move a step. Returns
/// the selected step afterwards, `None` when it is not one of those (Add
/// opens the frontend's picker).
pub fn apply_steps_op(def: &mut SequenceDef, op: &ListOp) -> Option<usize> {
    let len = def.steps.len();
    match *op {
        ListOp::Duplicate(i) if i < len => {
            let copy = def.steps[i].clone();
            def.steps.insert(i + 1, copy);
            Some(i + 1)
        }
        ListOp::Remove(i) if i < len => {
            def.steps.remove(i);
            Some(i.min(len.saturating_sub(2)))
        }
        ListOp::Move { from, to } if from < len && to < len => {
            let step = def.steps.remove(from);
            def.steps.insert(to, step);
            Some(to)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::sequences::StepSpec;

    fn step(run: &str) -> StepSpec {
        StepSpec {
            run: run.into(),
            ..StepSpec::default()
        }
    }

    fn def(id: &str, scope: Scope) -> SequenceDef {
        SequenceDef {
            id: id.into(),
            name: id.into(),
            scope,
            ..SequenceDef::default()
        }
    }

    fn cx<'a>(
        entries: &'a [SequenceDef],
        chord: &'a dyn Fn(&str) -> String,
        in_steps: bool,
    ) -> SeqCtx<'a> {
        SeqCtx {
            entries,
            index: 0,
            in_steps,
            step: 0,
            ai_offered: false,
            chord_of: chord,
            repo_untrusted: false,
            remote_names: &[],
            ai_profiles: &[],
            open_in_labels: &[],
        }
    }

    #[test]
    fn an_empty_list_says_so_and_a_sequence_has_its_rows() {
        let none = |_: &str| String::new();
        let rows = detail_rows(&cx(&[], &none, false));
        assert_eq!(rows.len(), 1);
        let entries = vec![def("a", Scope::Installation)];
        let rows = detail_rows(&cx(&entries, &none, false));
        assert!(rows
            .iter()
            .any(|r| matches!(r.target, Target::Sequence(SeqTarget::Scope))));
    }

    #[test]
    fn the_list_groups_only_when_scopes_are_mixed_and_shows_the_chord() {
        let chord = |id: &str| {
            if id == "a" {
                "F5".to_string()
            } else {
                String::new()
            }
        };
        let one = vec![def("a", Scope::Installation)];
        let spec = list_spec(&cx(&one, &chord, false));
        assert_eq!(spec.items[0].sub.as_deref(), Some("F5"));
        assert!(spec.items[0].group.is_none());
        let two = vec![def("a", Scope::Installation), def("b", Scope::Repo)];
        let spec = list_spec(&cx(&two, &chord, false));
        assert!(spec.items.iter().all(|i| i.group.is_some()));
    }

    #[test]
    fn gestures_build_unique_ids_and_refuse_to_cross_a_group() {
        let entries = vec![
            def("sequence", Scope::Installation),
            def("b", Scope::Installation),
            def("r", Scope::Repo),
        ];
        assert_eq!(new_sequence(0, &entries).unwrap().id, "sequence-2");
        assert!(new_sequence(99, &entries).is_none());
        assert_eq!(duplicate(&entries, 1).unwrap().id, "b-2");
        let (inst, repo) = reorder_ids(&entries, 0, 1).unwrap();
        assert_eq!(
            (inst, repo),
            (vec!["b".into(), "sequence".into()], vec!["r".into()])
        );
        assert!(reorder_ids(&entries, 0, 2).is_none());
    }

    #[test]
    fn step_gestures_pick_the_next_selection() {
        let mut d = def("a", Scope::Installation);
        d.steps = vec![step("x"), step("y"), step("z")];
        assert_eq!(apply_steps_op(&mut d, &ListOp::Duplicate(0)), Some(1));
        assert_eq!(d.steps.len(), 4);
        assert_eq!(apply_steps_op(&mut d, &ListOp::Remove(3)), Some(2));
        assert_eq!(
            apply_steps_op(&mut d, &ListOp::Move { from: 0, to: 2 }),
            Some(2)
        );
        assert_eq!(d.steps[2].run, "x");
        assert_eq!(apply_steps_op(&mut d, &ListOp::Add(None)), None);
    }
}
