use super::*;

// ---------------------------------------------------------------------
// State
// ---------------------------------------------------------------------

/// Everything remote-related one repository window holds, in one place
/// so the event loop carries one local rather than six.
pub(crate) struct RemoteUi {
    /// The remotes as the last refresh reported them (URLs included, for
    /// Edit and Copy link).
    pub(crate) remotes: Vec<Remote>,
    /// The remote list has been read at least once: before that, an empty
    /// `remotes` is "not asked yet", not "no remotes", and a remote-tracking
    /// namespace must not be called a leftover.
    pub(crate) loaded: bool,
    /// The remote chosen with "Set as default remote", persisted in
    /// `repo-state.toml`.
    pub(crate) chosen_default: Option<String>,
    /// The repository-local `core.sshCommand`, as the last refresh
    /// reported it.
    pub(crate) ssh_pin: Option<String>,
    /// Something (the push menu's identity row, the tab menu) asked for the
    /// SSH & credentials page; the window opens it at its next notice pass.
    pub(crate) want_repo_auth: bool,
    /// The one open remote-related menu: a remote's menu, a toolbar
    /// dropdown, Set upstream, a remote chooser, or the diverged dialog.
    pub(crate) menu: Option<ContextMenu<RemoteUiAction>>,
    pub(crate) form: Option<RemoteForm>,
    /// The checkout/merge/rebase/pull the daemon refused because local
    /// changes are in the way (`general.auto_stash = ask`), while its
    /// dialog is open: what "Stash changes and continue" resends.
    pub(super) pending_autostash: Option<Action>,
    /// The rows of the open guided question (`gitpoulpi_link::guided`), by
    /// index: what `RemoteUiAction::Guided(i)` carries out.
    pub(super) pending_guided: Option<Vec<gitpoulpi_link::guided::Step>>,
    /// A guided row that the window carries out at its next notice pass
    /// (it needs more than this UI: a tab, the commit field).
    pub(crate) guided_followup: Option<GuidedFollowUp>,
    /// The ticket of the action a dialog here (diverged push, auto-stash)
    /// waits to continue. Taken by the answer that resubmits; while it is
    /// held and no dialog shows it, it is canceled (`reap_ticket`, `Drop`).
    pub(super) dialog_ticket: Option<crate::daemon_link::Ticket>,
    pub(super) repo_root: PathBuf,
    push_anchor: (u16, u16),
    pull_anchor: (u16, u16),
    lfs_anchor: (u16, u16),
    flow_anchor: (u16, u16),
}

impl RemoteUi {
    pub(crate) fn load(repo_root: &Path) -> Self {
        Self {
            remotes: Vec::new(),
            loaded: false,
            chosen_default: load_chosen_default_remote(repo_root),
            ssh_pin: None,
            want_repo_auth: false,
            menu: None,
            form: None,
            pending_autostash: None,
            pending_guided: None,
            guided_followup: None,
            dialog_ticket: None,
            repo_root: repo_root.to_path_buf(),
            push_anchor: (0, 1),
            pull_anchor: (0, 1),
            lfs_anchor: (0, 1),
            flow_anchor: (0, 1),
        }
    }

    /// `name` is a remote-tracking namespace nothing is configured for.
    pub(crate) fn is_leftover(&self, name: &str) -> bool {
        self.loaded && !self.remotes.iter().any(|r| r.name == name)
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.remotes.iter().map(|r| r.name.clone()).collect()
    }

    pub(crate) fn default_remote(&self, refs: &[Ref]) -> Option<String> {
        default_remote(self.chosen_default.as_deref(), refs, &self.names())
    }

    /// Whether a menu or the popup is open - they own the keyboard.
    pub(crate) fn is_open(&self) -> bool {
        self.menu.is_some() || self.form.is_some()
    }

    pub(super) fn set_chosen_default(&mut self, chosen: Option<String>) {
        save_chosen_default_remote(&self.repo_root, chosen.as_deref());
        self.chosen_default = chosen;
    }

    /// The tooltip of one row of the open remote menu, if it has one.
    pub(crate) fn row_tooltip(&self, row: usize) -> Option<String> {
        self.menu.as_ref()?.row_action(row)?.tooltip()
    }

    pub(crate) fn open_remote_menu(
        &mut self,
        name: &str,
        hidden: bool,
        refs: &[Ref],
        col: u16,
        row: u16,
    ) {
        let is_default = self.default_remote(refs).as_deref() == Some(name);
        let entries = if self.is_leftover(name) {
            leftover_menu_entries(name, hidden)
        } else {
            remote_menu_entries(name, is_default, hidden)
        };
        self.menu = Some(ContextMenu::new(msg::menu_title(name), entries, col, row));
    }

    pub(crate) fn open_pull_menu(&mut self, refs: &[Ref], col: u16, row: u16) {
        let head = head_branch(refs);
        let group = head.as_ref().and_then(|h| branch_group(refs, &h.name));
        self.menu = Some(ContextMenu::new(
            msg::PULL_TITLE.get(),
            pull_menu_entries(head.as_ref().map(|h| h.name.as_str()), group.as_ref()),
            col,
            row,
        ));
    }

    /// The toolbar's `LFS` dropdown.
    pub(crate) fn open_lfs_menu(&mut self, col: u16, row: u16) {
        self.menu = Some(ContextMenu::new(
            gitpoulpi_i18n::msg::lfs_ui::MENU_TITLE.get(),
            lfs_menu_entries(),
            col,
            row,
        ));
    }

    /// The toolbar's `Flow` dropdown.
    pub(crate) fn open_flow_menu(&mut self, col: u16, row: u16) {
        self.menu = Some(ContextMenu::new(
            gitpoulpi_i18n::msg::flow::TOOLBAR.get(),
            flow_menu_entries(),
            col,
            row,
        ));
    }

    /// The push-to menu, or a status line saying why there is none.
    pub(crate) fn open_push_menu(&mut self, refs: &[Ref], col: u16, row: u16) -> Option<String> {
        let Some(head) = head_branch(refs) else {
            return Some(msg::DETACHED_PUSH.get().into());
        };
        let names = self.names();
        if names.is_empty() {
            return Some(msg::NO_REMOTE_ADD.get().into());
        }
        let default = self.default_remote(refs);
        let group = branch_group(refs, &head.name);
        // A sequence's push step waits on this chooser: its answer is the
        // step's push.
        if let Some(ticket) = crate::daemon_link::take_armed_for_dialog() {
            self.hold_ticket(Some(ticket));
            crate::daemon_link::report_ticket(
                Some(ticket),
                crate::daemon_link::StepOutcome::NeedsUser(
                    crate::daemon_link::UserWait::PushChooser,
                ),
            );
        }
        let mut entries = push_menu_entries(&head.name, group.as_ref(), &names, default.as_deref());
        // Who the push signs in as, when the repository's profile is not
        // all default: a row that opens the page that chose it.
        if let Some(line) = crate::activity_log::identity::line_for(&self.repo_root) {
            entries.push(Entry::Separator);
            entries.push(Entry::action(line, RemoteUiAction::OpenRepoAuth));
        }
        self.menu = Some(ContextMenu::new(
            msg::push_to_title(&head.name),
            entries,
            col,
            row,
        ));
        None
    }

    /// Opens the "Remotes of <branch>" dialog (what "Set upstream..." opens
    /// from every entry point): the upstream list, then one row per remote
    /// with its Push and Pull too checkboxes. The daemon's status of the
    /// branch (`RemoteGroupStatus`) fills the rows once it answers.
    pub(crate) fn open_upstream_prompt(
        &self,
        branch: &HeadBranch,
        refs: &[Ref],
        requester: &crate::daemon_link::Requester,
        input_mode: &mut InputMode,
    ) {
        let status = requester.call(
            gitpoulpi_core::domain::OperationKind::RemoteGroupStatus,
            serde_json::json!({ "branch": branch.name }),
        );
        *input_mode = InputMode::Prompt(Box::new(
            crate::prompt_dialog::PromptDialog::branch_remotes(
                &branch.name,
                branch.upstream.as_deref(),
                refs,
                &self.remotes,
                status,
            ),
        ));
    }

    /// A menu of every remote, each row running `action(name)`.
    pub(crate) fn open_chooser(
        &mut self,
        caption: &str,
        refs: &[Ref],
        col: u16,
        row: u16,
        with_leftovers: bool,
        action: impl Fn(String) -> RemoteUiAction,
    ) -> Option<String> {
        let names = self.names();
        let leftovers: Vec<String> = if with_leftovers {
            leftover_names(refs, &names, self.loaded)
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        if names.is_empty() && leftovers.is_empty() {
            return Some(msg::NO_REMOTE.get().into());
        }
        let default = self.default_remote(refs);
        self.menu = Some(ContextMenu::new(
            caption,
            remote_chooser_entries(&names, &leftovers, default.as_deref(), action),
            col,
            row,
        ));
        None
    }

    /// The diverged-push dialog, or just a status line for a stale lease
    /// (the answer to that one is "fetch, look, decide again").
    pub(crate) fn on_push_rejected(
        &mut self,
        rejection: &PushRejection,
        ticket: Option<crate::daemon_link::Ticket>,
        col: u16,
        row: u16,
    ) -> String {
        let line = match rejection.reason {
            PushRejectReason::NonFastForward => {
                self.hold_ticket(ticket);
                self.menu = Some(ContextMenu::new(
                    msg::diverged_title(&rejection.remote, &rejection.branch),
                    diverged_entries(rejection),
                    col,
                    row,
                ));
                return msg::diverged_message(&rejection.remote, &rejection.branch);
            }
            // The guided question: fetch, then the push again (its own
            // confirmation shows what the fetch brought).
            PushRejectReason::StaleLease => {
                let line = msg::stale_lease(&rejection.remote, &rejection.branch);
                crate::daemon_link::report_ticket(
                    ticket,
                    crate::daemon_link::StepOutcome::Failed { text: line.clone() },
                );
                self.on_guided(
                    gitpoulpi_link::guided::GuidedOffer {
                        guidance: gitpoulpi_core::domain::guided::Guidance::StaleLease {
                            remote: rejection.remote.clone(),
                            branch: rejection.branch.clone(),
                        },
                        action: None,
                        ticket: None,
                    },
                    &[],
                    col,
                    row,
                );
                return line;
            }
            // English until the catalogs get words for it.
            PushRejectReason::ProtectedByHost
            | PushRejectReason::RemoteRefused
            | PushRejectReason::Unknown => {
                gitpoulpi_core::Error::PushRejected(rejection.clone()).to_string()
            }
        };
        // No dialog to wait on: the refusal is the answer.
        crate::daemon_link::report_ticket(
            ticket,
            crate::daemon_link::StepOutcome::Failed { text: line.clone() },
        );
        line
    }

    /// `local` is checked out and has diverged from `upstream` (a double
    /// click on the remote branch): merge, rebase or cancel. Returns the
    /// status line.
    pub(crate) fn open_diverged_checkout(
        &mut self,
        local: &str,
        upstream: &str,
        col: u16,
        row: u16,
    ) -> String {
        self.menu = Some(ContextMenu::new(
            gitpoulpi_i18n::msg::git_actions::diverged_checkout_title(local, upstream),
            diverged_checkout_entries(local, upstream),
            col,
            row,
        ));
        gitpoulpi_i18n::msg::git_actions::diverged_checkout_message(local, upstream)
    }

    /// Holds `ticket` for the dialog being opened (a ticket the previous
    /// dialog still held is canceled).
    pub(super) fn hold_ticket(&mut self, ticket: Option<crate::daemon_link::Ticket>) {
        self.drop_dialog_ticket();
        self.dialog_ticket = ticket;
    }

    /// The dialog's owner gave up on the held ticket: `Canceled`.
    pub(super) fn drop_dialog_ticket(&mut self) {
        if let Some(ticket) = self.dialog_ticket.take() {
            crate::daemon_link::cancel_ticket(ticket);
        }
    }

    /// Whether `ticket` is the one a dialog of this UI holds (a push chooser
    /// opened for a sequence step).
    pub(crate) fn holds_ticket(&self, ticket: crate::daemon_link::Ticket) -> bool {
        self.dialog_ticket == Some(ticket)
    }

    /// Whether the open menu is the diverged, auto-stash or push chooser dialog.
    fn dialog_menu_open(&self) -> bool {
        self.menu.as_ref().is_some_and(|menu| {
            (0..menu.row_count()).any(|row| {
                matches!(
                    menu.row_action(row),
                    Some(
                        RemoteUiAction::PullThenPush { .. }
                            | RemoteUiAction::AutoStashContinue
                            | RemoteUiAction::Guided(_)
                            | RemoteUiAction::PushTo(_)
                            | RemoteUiAction::PushOne { .. }
                    )
                )
            })
        })
    }

    /// Once a pass: a held ticket whose dialog is gone (Esc, a click away,
    /// another menu) without having been resubmitted is `Canceled`.
    /// `confirm` is the ticket of the force-push confirmation on screen, if
    /// any.
    pub(crate) fn reap_ticket(&mut self, confirm: Option<crate::daemon_link::Ticket>) {
        let Some(ticket) = self.dialog_ticket else {
            return;
        };
        if crate::daemon_link::ticket_running(ticket) {
            self.dialog_ticket = None;
        } else if !self.dialog_menu_open() && confirm != Some(ticket) {
            self.drop_dialog_ticket();
        }
    }
}

impl RemoteUi {
    /// The Pull button, `Ctrl+G p` and the palette's `Git: Pull`: run
    /// whatever the button's dropdown says. Returns the status line.
    pub(crate) fn run_pull_button(&self, refs: &[Ref], link: &DaemonLink) -> String {
        let (mode, _) = sync_settings();
        // A branch with pull sources pulls them all, in the same mode.
        if let Some(head) = head_branch(refs) {
            if branch_group(refs, &head.name).is_some_and(|g| !g.pull_sources.is_empty()) {
                return self.pull_all(&head.name, refs);
            }
        }
        self.run_pull_mode(mode, refs, link)
    }

    /// "Pull all branches": the Pull button's mode (`None`) or `mode` for the
    /// checked-out branch. A behind branch checked out in another worktree
    /// is asked about first (`branch_sync_dialog`), so the run starts from
    /// there. Returns the status line.
    pub(crate) fn run_pull_all_branches(
        &self,
        mode: Option<PullButtonMode>,
        refs: &[Ref],
        link: &DaemonLink,
    ) -> String {
        crate::branch_sync_dialog::begin(
            link,
            &self.repo_root,
            refs,
            mode.map(core_pull_mode),
            crate::live_settings::fetch_options(),
        );
        gitpoulpi_i18n::msg::remotes::PULLING_ALL_BRANCHES
            .get()
            .to_string()
    }

    /// One specific pull mode, for the palette's per-mode entries.
    pub(crate) fn run_pull_mode(
        &self,
        mode: PullButtonMode,
        refs: &[Ref],
        link: &DaemonLink,
    ) -> String {
        let default = self.default_remote(refs);
        match pull_action(mode, head_branch(refs).as_ref(), default.as_deref()) {
            Ok((action, said)) => {
                link.submit_action(action);
                said
            }
            Err(why) => why,
        }
    }

    /// The Push button, `Ctrl+G P` and the palette's `Git: Push`: push to
    /// the default remote, or open the push-to menu when the setting
    /// says to ask (or there is no default to push to).
    pub(crate) fn run_push_button(&mut self, refs: &[Ref], link: &DaemonLink) -> Option<String> {
        let (_, behavior) = sync_settings();
        // A branch with extra targets pushes to all of them (or asks, with
        // `git.push_behavior = ask`).
        if let Some(head) = head_branch(refs) {
            if !self.remotes.is_empty()
                && branch_group(refs, &head.name).is_some_and(|g| g.extra_push)
            {
                return match behavior {
                    PushBehavior::Direct => Some(self.push_all(&head.name, refs)),
                    _ => {
                        let (col, row) = self.push_anchor;
                        self.open_push_menu(refs, col, row)
                    }
                };
            }
        }
        let default = self.default_remote(refs);
        match push_plan(
            behavior,
            head_branch(refs).as_ref(),
            default.as_deref(),
            !self.remotes.is_empty(),
        ) {
            PushPlan::Direct(action, said) => {
                link.submit_action(action);
                Some(said)
            }
            PushPlan::Ask => {
                let (col, row) = self.push_anchor;
                self.open_push_menu(refs, col, row)
            }
            // Nothing to push from yet: say so.
            PushPlan::Refuse(why) if refs.is_empty() => Some(why),
            // A detached HEAD or no remote: the guided question (a branch
            // here, or a remote to add).
            PushPlan::Refuse(_) => {
                use gitpoulpi_core::domain::guided::Guidance;
                let guidance = if head_branch(refs).is_none() {
                    Guidance::DetachedHead {
                        operation: "push".into(),
                    }
                } else {
                    Guidance::NoRemote {
                        operation: "push".into(),
                    }
                };
                let (col, row) = self.push_anchor;
                Some(self.on_guided(
                    gitpoulpi_link::guided::GuidedOffer {
                        guidance,
                        action: None,
                        ticket: None,
                    },
                    refs,
                    col,
                    row,
                ))
            }
        }
    }

    /// Where the toolbar's Push / Pull buttons were last drawn, so a menu
    /// opened from the keyboard or the palette hangs off the same button
    /// a click would have opened it from.
    pub(crate) fn set_toolbar_anchors(
        &mut self,
        push: (u16, u16),
        pull: (u16, u16),
        lfs: (u16, u16),
        flow: (u16, u16),
    ) {
        self.push_anchor = push;
        self.pull_anchor = pull;
        self.lfs_anchor = lfs;
        self.flow_anchor = flow;
    }

    pub(crate) fn flow_anchor(&self) -> (u16, u16) {
        self.flow_anchor
    }

    pub(crate) fn lfs_anchor(&self) -> (u16, u16) {
        self.lfs_anchor
    }

    pub(crate) fn pull_anchor(&self) -> (u16, u16) {
        self.pull_anchor
    }

    pub(crate) fn push_anchor(&self) -> (u16, u16) {
        self.push_anchor
    }

    /// The daemon refused `needed.operation` because local changes are in
    /// the way and `general.auto_stash` is `ask`: open the dialog (stash
    /// and continue, or cancel). Returns the status line.
    pub(crate) fn on_autostash_needed(
        &mut self,
        needed: AutoStashNeeded,
        col: u16,
        row: u16,
    ) -> String {
        let operation = needed.operation;
        // A double-click can send the same refused request twice: one
        // dialog is enough.
        if self.menu.is_some() && self.pending_autostash.as_ref() == Some(&needed.action) {
            if let Some(ticket) = needed.ticket {
                crate::daemon_link::cancel_ticket(ticket);
            }
            return gitpoulpi_app::autostash_banner::question_line(&operation);
        }
        self.hold_ticket(needed.ticket);
        self.pending_autostash = Some(needed.action);
        self.menu = Some(ContextMenu::new(
            msg::autostash_title(&operation),
            autostash_entries(),
            col,
            row,
        ));
        gitpoulpi_app::autostash_banner::question_line(&operation)
    }
}

impl RemoteUi {
    /// A refusal with proposed actions: the question menu (the rows plus
    /// Cancel). Returns the status line (the refusal). With nothing to
    /// propose, only the line.
    pub(crate) fn on_guided(
        &mut self,
        offer: gitpoulpi_link::guided::GuidedOffer,
        refs: &[Ref],
        col: u16,
        row: u16,
    ) -> String {
        let Some(question) =
            gitpoulpi_link::guided::question(&offer.guidance, offer.action.as_ref(), refs)
        else {
            return gitpoulpi_link::guided::line(&offer.guidance);
        };
        if question.choices.is_empty() {
            return question.title;
        }
        let mut entries: Vec<Entry<RemoteUiAction>> = question
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.danger {
                    Entry::danger(c.label.clone(), RemoteUiAction::Guided(i))
                } else {
                    Entry::action(c.label.clone(), RemoteUiAction::Guided(i))
                }
            })
            .collect();
        entries.push(Entry::Separator);
        entries.push(Entry::action(
            gitpoulpi_i18n::msg::dialog::CANCEL.get(),
            RemoteUiAction::Cancel,
        ));
        self.pending_guided = Some(question.choices.into_iter().map(|c| c.step).collect());
        // The question names the case on its own; the title is its first line.
        let caption = question
            .title
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        self.menu = Some(ContextMenu::new(caption, entries, col, row));
        question.title.replace('\n', " ")
    }
}

/// What a guided row needs from the window rather than from this UI.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GuidedFollowUp {
    /// Open this folder (another worktree) as a tab.
    OpenRepo(PathBuf),
    /// Focus the commit message, which concludes the operation in progress.
    CommitToFinish,
}

/// The auto-stash dialog's answers. The stash is popped again once the
/// operation is done; with `general.auto_stash = always` there is no dialog,
/// which is what its "always" answer sets.
pub(crate) fn autostash_entries() -> Vec<Entry<RemoteUiAction>> {
    vec![
        Entry::action(
            glyph_label("\u{21E9}", msg::AUTOSTASH_CONTINUE.get()),
            RemoteUiAction::AutoStashContinue,
        ),
        Entry::action(
            glyph_label("\u{21BB}", msg::AUTOSTASH_ALWAYS.get()),
            RemoteUiAction::AutoStashAlways,
        ),
        Entry::Separator,
        Entry::action(
            gitpoulpi_i18n::msg::dialog::CANCEL.get(),
            RemoteUiAction::Cancel,
        ),
    ]
}

/// The remote a REMOTE-section row belongs to: a remote's own row names
/// it, a folder or a branch under it names it by prefix.
pub(crate) fn remote_of_row(row: &RefTreeRow, remotes: &[String]) -> Option<String> {
    let name = match row {
        RefTreeRow::Folder { path, .. } => path.as_str(),
        RefTreeRow::Leaf { full_name, .. } => full_name.as_str(),
    };
    if remotes.iter().any(|r| r == name) {
        return Some(name.to_string());
    }
    upstream_remote(name, remotes)
}

/// The remote selected in the REMOTE section, when that section is the
/// active one - what the palette's remote commands act on before they
/// fall back to asking.
#[allow(clippy::too_many_arguments)]
pub(crate) fn selected_sidebar_remote(
    refs_result: &gitpoulpi_core::Result<Vec<Ref>>,
    refs_filter: &str,
    section: SidebarSection,
    selected: Option<usize>,
    hierarchical: bool,
    collapsed_folders: &CollapsedFolders,
    remotes: &[String],
) -> Option<String> {
    if section != SidebarSection::Remote {
        return None;
    }
    let refs = refs_result.as_ref().ok()?;
    let groups = group_refs(refs, refs_filter);
    let rows = ref_display_rows(
        groups.names(RefRowKind::Remote),
        RefRowKind::Remote,
        hierarchical,
        collapsed_folders,
        remotes,
    );
    remote_of_row(rows.get(selected?)?, remotes)
}

impl Drop for RemoteUi {
    /// The window went away (a tab switch) with a dialog still waiting: the
    /// dialog is gone with it.
    fn drop(&mut self) {
        self.drop_dialog_ticket();
    }
}
