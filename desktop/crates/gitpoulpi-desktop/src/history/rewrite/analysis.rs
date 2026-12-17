//! The workbench's analysis tabs, the model side: Secrets (scan, tick, "Remove from history"), Identities
//! (names and emails, "Merge into...", the `.mailmap` offer) and Size (analyse, tick, the two removal rules).
//!
//! The lists, their ticks and what a removal adds to the recipe are `gitpoulpi_app::rewrite_analysis`; the
//! requests and the runs that wait for their answers are `gitpoulpi_link::rewrite_analysis`, both shared with
//! the terminal UI. This file keeps the tab states next to the recipe and pumps the answers in: a task waits on
//! the window's notifier, takes the connection's latest job progress and hands it to the runs. Every command
//! here has a key (the registry's `rewrite.analyze`, the arrows, space, `s`, `r`, `m`, `v`, `o`, `b`) as well as
//! its button; `render_analysis.rs` is the screen.

use gitpoulpi_app::rewrite_analysis::identities as ident_model;
use gitpoulpi_app::rewrite_analysis::secrets::add_findings_rule;
use gitpoulpi_app::rewrite_analysis::size::{add_over_rule, PathsAdded, SizeSort, SizeView};
use gitpoulpi_core::domain::rewrite::human_size;
use gitpoulpi_i18n::msg::{self, rewrite_identities as m, rewrite_secrets as s, rewrite_size as z};
use gitpoulpi_link::rewrite_analysis::{self as link, IdentitiesState, SecretsState, SizeState};
use gpui_kit::{Context, Window};

use super::{Notice, RewriteView, Tab};
use crate::dialogs::{Choice, Spec};

impl RewriteView {
    // ---- reading (render and tests) --------------------------------------------------------------------

    pub fn secrets(&self) -> &SecretsState {
        &self.secrets
    }

    pub fn size(&self) -> &SizeState {
        &self.size
    }

    pub fn identities(&self) -> &IdentitiesState {
        &self.identities
    }

    /// Whether the list of an analysis tab has the keys (the arrows, space, the letters).
    pub fn preview_focused(&self) -> bool {
        self.preview_focus && self.tab.is_analysis()
    }

    /// Whether the keyboard is on the preview pane, whichever tab it shows (the terminal's `Focus::Preview`).
    pub fn keys_in_preview(&self) -> bool {
        self.preview_focus
    }

    pub fn scanning(&self) -> bool {
        self.secrets.running.is_some()
    }

    pub fn analysing(&self) -> bool {
        self.size.running.is_some()
    }

    /// A scan, an analysis, an identities read or write is on its way.
    pub fn analysis_busy(&self) -> bool {
        self.scanning() || self.analysing() || self.identities.in_flight()
    }

    /// "Merge into..." has something to merge: two identities, one of them ticked.
    pub fn can_merge(&self) -> bool {
        self.identities
            .can_merge(self.busy() || self.identities.in_flight())
    }

    /// The progress of a running scan or analysis.
    pub fn analysis_progress(&self) -> Option<gitpoulpi_core::domain::rewrite::RewriteProgress> {
        self.secrets
            .running
            .as_ref()
            .and_then(|r| r.progress)
            .or_else(|| self.size.running.as_ref().and_then(|r| r.progress))
    }

    // ---- the pump --------------------------------------------------------------------------------------

    /// Starts the task that collects the answers while a request is in flight.
    fn pump(&mut self, cx: &mut Context<Self>) {
        if self.pumping || !self.analysis_busy() {
            return;
        }
        self.pumping = true;
        let notifier = self.backend.notifier().clone();
        cx.spawn(async move |this, cx| {
            let mut seen = notifier.epoch();
            loop {
                let more = this.update(cx, |this, cx| {
                    let more = this.poll_analysis(cx);
                    if !more {
                        this.pumping = false;
                    }
                    more
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
                notifier.changed(&mut seen).await;
            }
        })
        .detach();
    }

    /// Collects what has come in; `true` while something is still in flight.
    fn poll_analysis(&mut self, cx: &mut Context<Self>) -> bool {
        let progress = self.backend.rewrite_progress();
        if let Some(run) = self.secrets.running.as_mut() {
            if let Some((answer, scope)) = run.poll(progress) {
                self.secrets.running = None;
                match answer {
                    Ok(scan) => self.secrets.finished(scan, scope),
                    Err(error) if link::is_canceled(&error) => {
                        self.notice = Some(Notice {
                            text: s::SCAN_CANCELED.get().to_string(),
                            error: false,
                        })
                    }
                    Err(error) => self.secrets.error = Some(link::error_line(&error)),
                }
            }
        }
        if let Some(run) = self.size.running.as_mut() {
            if let Some((answer, scope)) = run.poll(progress) {
                self.size.running = None;
                match answer {
                    Ok(analysis) => self.size.finished(analysis, scope),
                    Err(error) if link::is_canceled(&error) => {
                        self.notice = Some(Notice {
                            text: z::CANCELED.get().to_string(),
                            error: false,
                        })
                    }
                    Err(error) => self.size.error = Some(link::error_line(&error)),
                }
            }
        }
        self.poll_identities(cx);
        cx.notify();
        self.analysis_busy()
    }

    fn poll_identities(&mut self, cx: &mut Context<Self>) {
        let loaded = self
            .identities
            .load
            .as_ref()
            .and_then(|(reply, _)| reply.take());
        if let Some(answer) = loaded {
            let scope = self
                .identities
                .load
                .take()
                .map(|(_, s)| s)
                .unwrap_or_default();
            match answer {
                Ok(list) => self.identities.loaded_list(list, scope),
                Err(error) => self.identities.error = Some(link::error_line(&error)),
            }
        }
        let saved = self.identities.saving.as_ref().and_then(|r| r.take());
        if let Some(answer) = saved {
            self.identities.saving = None;
            match answer {
                Ok(added) => {
                    self.notice = Some(Notice {
                        text: if added.added == 0 {
                            m::MERGED_NONE.get().to_string()
                        } else {
                            m::merged(added.added as u64, &added.file)
                        },
                        error: false,
                    });
                    self.identities.merged(added);
                    // What the list says is mapped has changed.
                    self.load_identities(cx);
                }
                Err(error) => self.identities.error = Some(link::error_line(&error)),
            }
        }
    }

    // ---- the tabs --------------------------------------------------------------------------------------

    /// What showing the tab asks: the Identities tab reads its list when it has none for this scope.
    pub(super) fn enter_tab(&mut self, cx: &mut Context<Self>) {
        self.preview_focus = self.tab.is_analysis();
        if self.tab == Tab::Identities
            && self.identities.load.is_none()
            && self.identities.error.is_none()
            && !self.busy()
            && self.identities.needs_load(&self.recipe.scope)
        {
            self.load_identities(cx);
        }
    }

    /// `rewrite.analyze` (F7) and the palette: open the Size tab and run.
    pub fn analyse_from_anywhere(&mut self, cx: &mut Context<Self>) {
        self.tab = Tab::Size;
        self.preview_focus = true;
        self.start_analysis(cx);
    }

    /// The palette row "Merge Identities": the Identities tab with its list.
    pub fn show_identities(&mut self, cx: &mut Context<Self>) {
        self.tab = Tab::Identities;
        self.enter_tab(cx);
        cx.notify();
    }

    /// Stops a running scan or analysis (the job is the daemon's); the answer comes back as a cancel.
    /// `true` when there was one.
    pub(super) fn cancel_analysis(&mut self, cx: &mut Context<Self>) -> bool {
        let jobs: Vec<u64> = [
            self.secrets.running.as_ref().and_then(|r| r.job),
            self.size.running.as_ref().and_then(|r| r.job),
        ]
        .into_iter()
        .flatten()
        .collect();
        for id in jobs {
            let fut = self.backend.cancel_job(id);
            cx.spawn(async move |_, _| {
                let _ = fut.await;
            })
            .detach();
        }
        self.scanning() || self.analysing()
    }

    // ---- Secrets ---------------------------------------------------------------------------------------

    /// Why the findings on screen should not be trusted any more.
    pub fn secrets_stale_reason(&self) -> Option<gitpoulpi_i18n::M> {
        self.secrets.stale_reason(&self.recipe.scope)
    }

    /// "Scan for secrets": the scope of the workbench, as a job.
    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.busy() || self.scanning() {
            return;
        }
        self.notice = None;
        self.secrets.error = None;
        let scope = self.recipe.scope.clone();
        self.secrets.running = Some(link::start_scan(&self.backend.requester(), scope));
        self.pump(cx);
        cx.notify();
    }

    /// "Remove from history": the ticked findings become one scanning rule of the recipe (an earlier one made
    /// here is extended, not repeated).
    pub fn remove_findings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.secrets.ticked_ids();
        if ids.is_empty() {
            return self.say(s::NONE_TICKED.get(), true, cx);
        }
        let index = add_findings_rule(&mut self.recipe.rules, &ids);
        self.rule_added(index, window, cx);
        self.say(s::added_rule(ids.len() as u64, index + 1), false, cx);
    }

    // ---- Size ------------------------------------------------------------------------------------------

    pub fn size_stale_reason(&self) -> Option<gitpoulpi_i18n::M> {
        self.size.stale_reason(&self.recipe.scope)
    }

    /// "Analyse sizes": the scope of the workbench, as a job.
    pub fn start_analysis(&mut self, cx: &mut Context<Self>) {
        if self.busy() || self.analysing() {
            return;
        }
        self.notice = None;
        self.size.error = None;
        let scope = self.recipe.scope.clone();
        self.size.running = Some(link::start_analysis(&self.backend.requester(), scope));
        self.pump(cx);
        cx.notify();
    }

    pub fn set_size_view(&mut self, view: SizeView, cx: &mut Context<Self>) {
        self.size.set_view(view);
        cx.notify();
    }

    pub fn set_size_sort(&mut self, sort: SizeSort, cx: &mut Context<Self>) {
        self.size.set_sort(sort);
        cx.notify();
    }

    /// "Remove from history": the ticked rows' paths become one `RemovePaths` rule.
    pub fn remove_ticked_paths(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.size.remove_ticked_paths(&mut self.recipe.rules) {
            PathsAdded::NothingTicked => self.say(z::NONE_TICKED.get(), true, cx),
            PathsAdded::Already(at) => self.say(z::already(at), false, cx),
            PathsAdded::Added { count, index } => {
                self.rule_added(index, window, cx);
                self.say(z::added_paths(count, index + 1), false, cx);
            }
        }
    }

    /// "Remove every file over": a size rule just under the smallest ticked file.
    pub fn remove_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.size.view != SizeView::Files {
            return self.say(z::OVER_NEEDS_FILES.get(), true, cx);
        }
        let Some(limit) = self.size.over_limit() else {
            return self.say(z::OVER_NEEDS_TICKED.get(), true, cx);
        };
        let (index, bytes) = add_over_rule(&mut self.recipe.rules, limit);
        self.rule_added(index, window, cx);
        self.say(z::added_over(index + 1, human_size(bytes)), false, cx);
    }

    /// A removal added or extended rule `index`: it is the rule under the cursor, the plan is out of date.
    fn rule_added(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.rules.cursor = index;
        self.touch();
        self.reset_detail(window, cx);
    }

    // ---- Identities ------------------------------------------------------------------------------------

    /// Asks the daemon for the identities of the recipe's scope.
    pub fn load_identities(&mut self, cx: &mut Context<Self>) {
        if self.identities.load.is_some() {
            return;
        }
        self.identities.error = None;
        let scope = self.recipe.scope.clone();
        self.identities.load = Some(link::load_identities(
            &self.backend.requester(),
            scope,
            &self.recipe.scope_options,
        ));
        self.pump(cx);
        cx.notify();
    }

    /// "Merge into...": the dialog that picks the identity to keep.
    pub fn open_merge_pick(&mut self, cx: &mut Context<Self>) {
        if !self.can_merge() {
            if !self.identities.has_two_to_merge() && !self.busy() {
                self.say(m::NEED_TWO.get(), true, cx);
            }
            return;
        }
        self.notice = None;
        self.identities.open_pick();
        let Some(pick) = &self.identities.pick else {
            return;
        };
        let choices: Vec<Choice> = pick
            .candidates
            .iter()
            .map(|c| Choice::new(format!("{}  ({})", ident_model::show(&c.ident), c.commits)))
            .collect();
        let spec = Spec {
            title: m::PICK_TITLE.get().to_string(),
            lines: vec![m::pick_prompt(choices.len() as u64)],
            choices,
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: true,
            yes_no_keys: false,
        };
        let me = cx.entity().downgrade();
        self.ask(cx, spec, move |ix, cx| {
            let _ = me.update(cx, |this, cx| this.merge_into(ix, cx));
        });
        cx.notify();
    }

    /// Candidate `index` becomes the canonical identity: the others are mapped to it (one journaled step).
    pub fn merge_into(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((canonical, from)) = self.identities.merge_plan(index) else {
            return;
        };
        self.identities.error = None;
        self.identities.done = None;
        self.identities.saving = Some(link::save_merge(&self.backend.requester(), canonical, from));
        self.pump(cx);
        cx.notify();
    }

    /// A rewrite that changes an author on commits already pushed: a `.mailmap` would fix the display
    /// without the force push.
    pub fn mailmap_offer(&self) -> bool {
        self.plan
            .as_ref()
            .is_some_and(|plan| ident_model::offer_matches(plan, &self.recipe.rules))
    }

    /// "Use .mailmap": the Identities tab with the identities the rule matches ticked and the identity it
    /// would set offered as the one to keep.
    pub fn use_mailmap_instead(&mut self, cx: &mut Context<Self>) {
        let (rules, extras) = ident_model::mailmap_selection(&self.recipe.rules);
        self.tab = Tab::Identities;
        self.preview_focus = true;
        self.identities.select_rules = rules;
        self.identities.extras = extras;
        self.identities.done = None;
        self.identities.error = None;
        // Read again: the ticks are made when the answer comes.
        self.identities.loaded = None;
        self.load_identities(cx);
    }

    // ---- the lists' keys -------------------------------------------------------------------------------

    /// Moves the cursor of the list on screen.
    pub fn move_list_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Secrets => self.secrets.move_cursor(delta),
            Tab::Size => self.size.move_cursor(delta),
            Tab::Identities => self.identities.move_cursor(delta),
            _ => {}
        }
        let at = match self.tab {
            Tab::Secrets => self.secrets.cursor,
            Tab::Size => self.size.cursor,
            _ => self.identities.cursor,
        };
        self.list_scroll.scroll_to_item(at);
        cx.notify();
    }

    /// Ticks or unticks row `index` of the list on screen (and puts the cursor there).
    pub fn toggle_row(&mut self, index: usize, cx: &mut Context<Self>) {
        self.preview_focus = true;
        match self.tab {
            Tab::Secrets => {
                self.secrets.cursor = index;
                self.secrets.toggle(index)
            }
            Tab::Size => {
                self.size.cursor = index;
                self.size.toggle(index)
            }
            Tab::Identities => {
                self.identities.cursor = index;
                self.identities.toggle(index)
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn tick_all(&mut self, on: bool, cx: &mut Context<Self>) {
        match (self.tab, on) {
            (Tab::Secrets, true) => self.secrets.check_all(),
            (Tab::Secrets, false) => self.secrets.uncheck_all(),
            (Tab::Size, true) => self.size.check_all(),
            (Tab::Size, false) => self.size.uncheck_all(),
            (Tab::Identities, true) => self.identities.check_all(),
            (Tab::Identities, false) => self.identities.uncheck_all(),
            _ => {}
        }
        cx.notify();
    }

    /// The cursor of the list on screen.
    pub fn list_cursor(&self) -> usize {
        match self.tab {
            Tab::Secrets => self.secrets.cursor,
            Tab::Size => self.size.cursor,
            _ => self.identities.cursor,
        }
    }

    /// A key of the analysis list on screen (a registry action that shares its letter hands it here).
    pub fn press_list_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.list_key(key, window, cx)
    }

    /// A key of an analysis tab's list; `true` when it was used.
    pub(super) fn list_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.tab.is_analysis() {
            return false;
        }
        let cursor = self.list_cursor();
        match (self.tab, key) {
            (_, "up" | "k") => self.move_list_cursor(-1, cx),
            (_, "down" | "j") => self.move_list_cursor(1, cx),
            (_, "pageup") => self.move_list_cursor(-10, cx),
            (_, "pagedown") => self.move_list_cursor(10, cx),
            (_, "space" | "enter") => self.toggle_row(cursor, cx),
            (Tab::Secrets, "s") => self.start_scan(cx),
            (Tab::Secrets, "r") => self.remove_findings(window, cx),
            (Tab::Size, "s") => self.start_analysis(cx),
            (Tab::Size, "v") => self.set_size_view(self.size.view.next(), cx),
            (Tab::Size, "o") => self.set_size_sort(self.size.sort.next(), cx),
            (Tab::Size, "r") => self.remove_ticked_paths(window, cx),
            (Tab::Size, "b") => self.remove_over(window, cx),
            (Tab::Identities, "m") => self.open_merge_pick(cx),
            (Tab::Identities, "r") => {
                self.identities.error = None;
                self.load_identities(cx);
            }
            _ => return false,
        }
        true
    }
}
