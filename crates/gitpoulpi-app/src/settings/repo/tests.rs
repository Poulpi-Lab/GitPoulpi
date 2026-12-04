use super::*;

fn cx<'a>(
    config: &'a Config,
    prefs: &'a RepoPreferences,
    values: &'a RepoConfigValues,
    remotes: &'a [String],
    sparse: &'a SparseState,
    template: &'a TemplateDraft,
) -> RepoCtx<'a> {
    RepoCtx {
        config,
        prefs,
        repo_label: "demo",
        repo_config: values,
        remote_names: remotes,
        lfs_program: None,
        sparse,
        sparse_text: "",
        lfs: None,
        in_flight: None,
        template,
        template_external: false,
        summary_typing: None,
        workflow_patterns: &[],
        tuning: None,
    }
}

#[test]
fn the_commit_rows_show_the_repository_switches() {
    let (config, mut prefs) = (Config::default(), RepoPreferences::default());
    let (values, sparse, template) = Default::default();
    prefs.push_after_commit = Some(true);
    let rows = commit_rows(&cx(&config, &prefs, &values, &[], &sparse, &template));
    let keys: Vec<_> = rows.iter().map(|r| r.target).collect();
    assert_eq!(
        keys,
        [
            Target::Repo(RepoField::PushAfterCommit),
            Target::Repo(RepoField::SkipHooks)
        ]
    );
    assert_eq!(rows[0].control, Control::Toggle(true));
    assert_eq!(rows[1].control, Control::Toggle(false));
}

#[test]
fn the_git_page_lists_a_push_target_per_remote_in_remote_order() {
    let (config, mut prefs) = (Config::default(), RepoPreferences::default());
    let (values, sparse, template) = Default::default();
    let remotes = vec!["origin".to_string(), "backup".to_string()];
    for i in [1, 0] {
        assert!(apply_repo_toggle(
            &mut prefs,
            &remotes,
            RepoField::PushTarget(i),
            true
        ));
    }
    assert_eq!(prefs.default_push_targets, ["origin", "backup"]);
    let rows = git_rows(&cx(&config, &prefs, &values, &remotes, &sparse, &template));
    let targets: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.target, Target::Repo(RepoField::PushTarget(_))))
        .map(|r| (r.label.clone(), r.control.clone()))
        .collect();
    assert_eq!(
        targets,
        [
            ("origin".to_string(), Control::Toggle(true)),
            ("backup".to_string(), Control::Toggle(true))
        ]
    );
    // A field that is not a repository switch writes nothing.
    assert!(!apply_repo_toggle(
        &mut prefs,
        &remotes,
        RepoField::Eol,
        true
    ));
}

#[test]
fn sparse_buttons_validate_and_only_act_when_they_can() {
    let off = SparseState::default();
    let on = SparseState {
        enabled: true,
        dirs: vec!["src".into()],
        ..Default::default()
    };
    assert_eq!(
        sparse_request(RpButton::Apply, &off, "src\ndocs/guide\n"),
        Ok(Some(SparseRequest::Set(vec![
            "src".into(),
            "docs/guide".into()
        ])))
    );
    assert!(sparse_request(RpButton::Apply, &off, "  ").is_err());
    assert!(sparse_request(RpButton::Apply, &off, "../etc").is_err());
    assert_eq!(sparse_request(RpButton::Disable, &off, ""), Ok(None));
    assert_eq!(
        sparse_request(RpButton::Disable, &on, ""),
        Ok(Some(SparseRequest::Disable))
    );
    assert_eq!(
        sparse_request(RpButton::Reapply, &on, "ignored"),
        Ok(Some(SparseRequest::Set(vec!["src".into()])))
    );
}

#[test]
fn the_sparse_page_asks_for_paths_before_enabling() {
    let (config, prefs) = (Config::default(), RepoPreferences::default());
    let (values, template) = Default::default();
    let sparse = SparseState::default();
    let rows = sparse_rows(&cx(&config, &prefs, &values, &[], &sparse, &template));
    assert!(rows.last().unwrap().coming.is_some());
    assert_eq!(sparse_text(&sparse, Some("draft")), "draft");
}

#[test]
fn the_template_summary_counter_follows_the_typed_text() {
    let (config, prefs) = (Config::default(), RepoPreferences::default());
    let (values, sparse) = Default::default();
    let template = TemplateDraft {
        summary: "abc".into(),
        ..Default::default()
    };
    let mut c = cx(&config, &prefs, &values, &[], &sparse, &template);
    let label = |c: &RepoCtx| {
        template_rows(c)
            .into_iter()
            .find(|r| r.target == Target::RepoPage(RpTarget::TemplateSummary))
            .unwrap()
            .label
    };
    let saved = label(&c);
    c.summary_typing = Some("abcdefghij");
    assert_ne!(label(&c), saved);
    assert_eq!(saved, t::template_summary_left(SUMMARY_LIMIT - 3));
}

#[test]
fn the_summary_edit_is_one_line_and_marks_the_draft_dirty() {
    let mut draft = TemplateDraft::default();
    assert!(set_template_summary(&mut draft, "fix: a\nb  \n"));
    assert_eq!(draft.summary, "fix: a b");
    assert!(draft.dirty);
    draft.dirty = false;
    assert!(!set_template_summary(&mut draft, "fix: a b"));
    assert!(!draft.dirty);
}

#[test]
fn saving_the_template_points_commit_template_at_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = TemplateDraft {
        path: dir.path().join("tpl.txt"),
        summary: "s".into(),
        description: "d".into(),
        dirty: true,
    };
    let mut values = RepoConfigValues::new();
    let saved = save_template(&mut draft, &values).unwrap();
    assert!(!draft.dirty);
    assert_eq!(
        saved.set_commit_template,
        Some(draft.path.to_string_lossy().into_owned())
    );
    values.insert(
        gitpoulpi_core::repo_config::COMMIT_TEMPLATE.into(),
        Some("elsewhere".into()),
    );
    assert_eq!(
        save_template(&mut draft, &values)
            .unwrap()
            .set_commit_template,
        None
    );
}

#[test]
fn list_edits_say_what_to_write_and_refuse_bad_names() {
    let mut config = Config::default();
    let mut prefs = RepoPreferences::default();
    let new = RpTarget::ConflictListNew;
    assert!(conflict_commit_text(&mut config, &mut prefs, new, "  ").is_err());
    let w = conflict_commit_text(&mut config, &mut prefs, new, "release").unwrap();
    assert!(w.lists.is_some() && !w.repo_state);
    assert!(conflict_commit_text(&mut config, &mut prefs, new, "release").is_err());
    // The repository follows the list it saves as, and a rename follows it.
    let w = conflict_commit_text(&mut config, &mut prefs, RpTarget::SaveAsList, "mine").unwrap();
    assert!(w.lists.is_some() && w.repo_state);
    assert_eq!(
        source_choice(&config, &prefs),
        SourceChoice::List("mine".into())
    );
    let w = conflict_commit_text(
        &mut config,
        &mut prefs,
        RpTarget::ConflictListName(0),
        "renamed",
    )
    .unwrap();
    assert!(w.repo_state);
    assert_eq!(prefs.conflict_base_list.as_deref(), Some("renamed"));
    assert_eq!(list_names(&config), ["release", "renamed"]);
}

#[test]
fn deleting_the_default_list_clears_the_default() {
    let mut config = Config::default();
    let mut prefs = RepoPreferences::default();
    conflict_commit_text(&mut config, &mut prefs, RpTarget::ConflictListNew, "a").unwrap();
    let w = conflict_button(
        &mut config,
        &mut prefs,
        RpButton::ConflictListDefault(0),
        &[],
    );
    assert!(w.lists.is_some());
    assert_eq!(config.conflict_prevention.default_list, "a");
    conflict_button(
        &mut config,
        &mut prefs,
        RpButton::ConflictListDelete(0),
        &[],
    );
    assert!(config.conflict_prevention.default_list.is_empty());
    assert!(config.conflict_prevention.lists.is_empty());
}

#[test]
fn the_source_choice_can_become_the_own_list_or_reset() {
    let mut config = Config::default();
    let mut prefs = RepoPreferences::default();
    let w = conflict_commit_choice(&mut config, &mut prefs, RpTarget::BaseSource, 1);
    assert!(w.repo_state);
    assert_eq!(source_choice(&config, &prefs), SourceChoice::Own);
    let w = conflict_button(&mut config, &mut prefs, RpButton::ConflictResetRepo, &[]);
    assert!(w.repo_state);
    assert!(prefs.conflict_base_source.is_none());
    assert_eq!(
        conflict_button(&mut config, &mut prefs, RpButton::ConflictUseWorkflow, &[]),
        ConflictWrite::default()
    );
    conflict_button(
        &mut config,
        &mut prefs,
        RpButton::ConflictUseWorkflow,
        &["main".to_string()],
    );
    assert_eq!(prefs.conflict_base_branches.as_deref(), Some("main"));
    assert_eq!(source_choice(&config, &prefs), SourceChoice::Own);
}

fn tuning(entries: u64, builtin: bool) -> gitpoulpi_core::domain::RepoTuning {
    gitpoulpi_core::domain::RepoTuning {
        fsmonitor_builtin: builtin,
        index_entries: Some(entries),
        commit_graph: gitpoulpi_core::domain::CommitGraphState::Fresh,
    }
}

fn has_target(rows: &[Row], field: RepoField) -> Option<Control> {
    rows.iter()
        .find(|r| r.target == Target::Repo(field))
        .map(|r| r.control.clone())
}

#[test]
fn the_git_page_shows_the_tuning_toggles_from_the_repository_config() {
    let (config, prefs) = (Config::default(), RepoPreferences::default());
    let (mut values, sparse, template): (RepoConfigValues, SparseState, TemplateDraft) =
        Default::default();
    values.insert("core.fsmonitor".into(), Some("true".into()));
    let rows = git_rows(&cx(&config, &prefs, &values, &[], &sparse, &template));
    assert_eq!(
        has_target(&rows, RepoField::FsMonitor),
        Some(Control::Toggle(true))
    );
    assert_eq!(
        has_target(&rows, RepoField::UntrackedCache),
        Some(Control::Toggle(false))
    );
    // The global upkeep switch, on by default.
    let upkeep = rows
        .iter()
        .find(|r| r.target == Target::Global("git.commit_graph_maintenance"))
        .expect("the commit-graph row");
    assert_eq!(upkeep.control, Control::Toggle(true));
}

#[test]
fn a_large_repository_with_a_tuning_option_off_gets_the_hint() {
    let (config, prefs) = (Config::default(), RepoPreferences::default());
    let (mut values, sparse, template): (RepoConfigValues, SparseState, TemplateDraft) =
        Default::default();
    let hint = msg::settings_git::tuning_hint(50_000);
    let labels = |values: &RepoConfigValues, t: &gitpoulpi_core::domain::RepoTuning| {
        let mut c = cx(&config, &prefs, values, &[], &sparse, &template);
        c.tuning = Some(t);
        git_rows(&c)
            .into_iter()
            .map(|r| r.label)
            .collect::<Vec<_>>()
    };
    if !super::SUGGESTS_TUNING {
        // Windows: the hint never shows, even for a large repository.
        assert!(!labels(&values, &tuning(50_000, true)).contains(&hint));
        return;
    }
    assert!(labels(&values, &tuning(50_000, true)).contains(&hint));
    // Small: no hint.
    assert!(!labels(&values, &tuning(9_000, true))
        .iter()
        .any(|l| l.starts_with(&hint[..10])));
    // Both on: no hint.
    values.insert("core.fsmonitor".into(), Some("true".into()));
    values.insert("core.untrackedCache".into(), Some("true".into()));
    assert!(!labels(&values, &tuning(50_000, true)).contains(&hint));
    // No built-in monitor: the untracked cache alone decides.
    values.insert("core.fsmonitor".into(), None);
    assert!(!labels(&values, &tuning(50_000, false)).contains(&hint));
}

#[test]
fn without_a_built_in_monitor_the_row_says_why_instead_of_a_toggle() {
    let (config, prefs) = (Config::default(), RepoPreferences::default());
    let (values, sparse, template): (RepoConfigValues, SparseState, TemplateDraft) =
        Default::default();
    let t = tuning(10, false);
    let mut c = cx(&config, &prefs, &values, &[], &sparse, &template);
    c.tuning = Some(&t);
    let rows = git_rows(&c);
    assert_eq!(has_target(&rows, RepoField::FsMonitor), None);
    let row = rows
        .iter()
        .find(|r| r.label == msg::settings_git::FSMONITOR.get())
        .unwrap();
    assert_eq!(
        row.control,
        Control::Info(msg::settings_git::FSMONITOR_UNAVAILABLE.get().to_string())
    );
}

#[test]
fn the_tuning_toggles_write_true_or_remove_exactly_their_key() {
    assert_eq!(
        git_toggle_write(RepoField::FsMonitor, true),
        Some(("core.fsmonitor".to_string(), Some("true".to_string())))
    );
    assert_eq!(
        git_toggle_write(RepoField::FsMonitor, false),
        Some(("core.fsmonitor".to_string(), None))
    );
    assert_eq!(
        git_toggle_write(RepoField::UntrackedCache, true),
        Some(("core.untrackedCache".to_string(), Some("true".to_string())))
    );
    assert_eq!(
        git_toggle_write(RepoField::UntrackedCache, false),
        Some(("core.untrackedCache".to_string(), None))
    );
    assert_eq!(git_toggle_write(RepoField::SkipHooks, true), None);
    for (key, _) in [
        git_toggle_write(RepoField::FsMonitor, true).unwrap(),
        git_toggle_write(RepoField::UntrackedCache, true).unwrap(),
    ] {
        assert!(gitpoulpi_core::repo_config::check_repo_config_value(&key, "true").is_ok());
    }
}
