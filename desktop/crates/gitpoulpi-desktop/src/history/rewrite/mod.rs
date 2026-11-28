//! The history-rewrite workbench, in the centre of the window: a recipe of rules (authors, dates, messages,
//! content, paths, LFS, scripts, signatures) previewed first and applied as one undo entry.
//!
//! The rules list and its operations are `gitpoulpi_link::rewrite_rules`, one rule's fields and how an edit
//! lands in it are `gitpoulpi_app::rewrite_rules::form`, both shared with the terminal UI. This file is the
//! workbench model around them (the recipe, the preview and apply requests to the daemon, the questions, save
//! and load); `detail.rs` is the widgets of a rule's fields, `render.rs` the screen, `scope.rs` the scope
//! and the protected branches. Every command is a `rewrite.*` registry action or a `Rewrite: ...` palette row
//! run through the dispatcher (`commands::history_ops`).
//!
//! What stayed in the terminal UI: the Secrets, Identities and Size tabs, the push and purge screens, the
//! script editor with its check and test, the host's branch-protection how-to and the AI dialogs.

mod detail;
mod render;
pub mod scope;

use std::path::PathBuf;
use std::time::Instant;

use gitpoulpi_app::palette::vocab::rewrite_view::{RewriteEntry, RuleTemplate};
use gitpoulpi_app::rewrite_rules::form::{DetailForm, FieldId, FieldInput, FieldValue};
use gitpoulpi_core::domain::rewrite::CommitChange;
use gitpoulpi_core::domain::rewrite::{
    PruneEmpty, Recipe, RewriteOutcome, RewritePlan, RewriteRefusal, RewriteTools, Rule, RuleKind,
    SignaturePolicy,
};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::TypedError;
use gitpoulpi_i18n::msg::{self, rewrite_view as t};
use gitpoulpi_ipc::rewrite::{ApplyArgs, DiscardArgs, RowFilter, RowsArgs, RowsPage};
use gitpoulpi_link::rewrite_rules::{
    self as rules_model, RuleList, RuleRow, RuleTemplateKit as _, Validation,
};
use gitpoulpi_session::RecipePlace;
use gpui_kit::component::input::InputState;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window,
};

use crate::commands::history_ops::RewriteCmd;
use crate::daemon::Shared;
use crate::dialogs::{self, Choice, Spec};
use detail::DetailWidgets;
use scope::{ProtectedEntry, ScopeContext, ScopeKind};

/// The key context of the workbench.
pub const CONTEXT: &str = "GpRewrite";

/// Rows asked of the daemon per request.
const PAGE: usize = 200;

/// What the workbench tells the window.
pub enum RewriteEvent {
    Close,
    Say(String),
}

/// How the plan on screen relates to the recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanState {
    /// No preview yet.
    None,
    /// The plan is the recipe's.
    Current,
    /// The recipe changed since: Preview again before Apply.
    OutOfDate,
    /// The repository changed since (the daemon said so).
    Stale,
}

/// What the daemon is doing for this workbench.
pub enum Run {
    Idle,
    Previewing {
        since: Instant,
    },
    Applying {
        since: Instant,
    },
    /// An apply finished: the result replaces the preview.
    Done(RewriteOutcome),
}

impl Run {
    pub fn is_busy(&self) -> bool {
        matches!(self, Run::Previewing { .. } | Run::Applying { .. })
    }
}

/// The tabs of the preview pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Summary,
    Commits,
    Refs,
    Impact,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Summary, Tab::Commits, Tab::Refs, Tab::Impact];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Summary => t::TAB_SUMMARY,
            Tab::Commits => t::TAB_COMMITS,
            Tab::Refs => t::TAB_REFS,
            Tab::Impact => t::TAB_IMPACT,
        }
        .get()
    }
}

/// A line under the preview: information or a refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

/// A saved recipe Load offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRecipe {
    pub name: String,
    pub place: RecipePlace,
    pub path: PathBuf,
}

/// Where recipes are saved.
#[derive(Debug, Clone, Default)]
pub struct RecipeStore {
    pub repo_root: PathBuf,
    /// The user's config dir (`None`: only-for-me saves are refused).
    pub config_dir: Option<PathBuf>,
}

impl RecipeStore {
    fn dir(&self, place: RecipePlace) -> Option<PathBuf> {
        match place {
            RecipePlace::Shared => Some(gitpoulpi_session::shared_recipes_dir(&self.repo_root)),
            RecipePlace::Mine => self
                .config_dir
                .as_deref()
                .map(gitpoulpi_session::my_recipes_dir),
        }
    }
}

/// The commits of the plan, paged in from the daemon.
#[derive(Default)]
pub struct Rows {
    pub total: usize,
    pub loaded: Vec<CommitChange>,
    pending: bool,
}

pub struct RewriteView {
    backend: Shared,
    recipe: Recipe,
    rules: RuleList,
    detail: DetailForm,
    widgets: Option<DetailWidgets>,
    scope_ctx: ScopeContext,
    run: Run,
    plan: Option<RewritePlan>,
    plan_state: PlanState,
    tab: Tab,
    rows: Rows,
    notice: Option<Notice>,
    store: RecipeStore,
    tools: Option<RewriteTools>,
    /// The Add menu is open, and the highlighted template.
    add_menu: Option<usize>,
    /// The Load list, while it is open.
    load_menu: Option<Vec<SavedRecipe>>,
    /// The answer to the signature question, for this run only (never saved).
    signatures: Option<SignaturePolicy>,
    /// Bumped by every request: an answer from an older one is dropped.
    generation: u64,
    name: Entity<InputState>,
    window: gpui_kit::AnyWindowHandle,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl EventEmitter<RewriteEvent> for RewriteView {}

impl RewriteView {
    pub fn new(
        backend: Shared,
        store: RecipeStore,
        entry: RewriteEntry,
        scope_ctx: ScopeContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        let subs = vec![cx.subscribe_in(
            &name,
            window,
            |this: &mut RewriteView,
             input,
             ev: &gpui_kit::component::input::InputEvent,
             window,
             cx| {
                use gpui_kit::component::input::InputEvent as E;
                match ev {
                    E::Change => {
                        this.recipe.name = input.read(cx).value().to_string();
                    }
                    E::PressEnter { .. } => this.focus.focus(window, cx),
                    _ => {}
                }
            },
        )];
        let mut view = Self {
            backend,
            recipe: Recipe::new(
                "",
                gitpoulpi_core::domain::rewrite::Scope::CurrentBranch { since: None },
                Vec::new(),
            ),
            rules: RuleList::default(),
            detail: DetailForm::default(),
            widgets: None,
            scope_ctx,
            run: Run::Idle,
            plan: None,
            plan_state: PlanState::None,
            tab: Tab::Summary,
            rows: Rows::default(),
            notice: None,
            store,
            tools: None,
            add_menu: None,
            load_menu: None,
            signatures: None,
            generation: 0,
            name,
            window: window.window_handle(),
            focus: cx.focus_handle(),
            _subs: subs,
        };
        if view.scope_ctx.use_selection {
            scope::set_kind(&mut view.recipe, &view.scope_ctx, ScopeKind::Selection);
        } else if view.scope_ctx.since.is_some() {
            scope::set_since(&mut view.recipe, view.scope_ctx.since);
        }
        view.request_tools(false, cx);
        match entry {
            RewriteEntry::Rule(template) => view.add_template(template, window, cx),
            RewriteEntry::Workbench
            | RewriteEntry::SelectedCommits
            | RewriteEntry::FromSelectedCommit => {}
            // The purge, identities and AI entries are the terminal UI's screens.
            RewriteEntry::Purge
            | RewriteEntry::Identities
            | RewriteEntry::ScriptAi
            | RewriteEntry::RulesAi => {}
        }
        view
    }

    // ---- reading (render and tests) ------------------------------------------------------------------

    pub fn recipe(&self) -> &Recipe {
        &self.recipe
    }

    pub fn rule_rows(&self) -> Vec<RuleRow> {
        rules_model::rows(&self.recipe.rules)
    }

    pub fn cursor(&self) -> usize {
        self.rules.cursor
    }

    pub fn plan(&self) -> Option<&RewritePlan> {
        self.plan.as_ref()
    }

    pub fn plan_state(&self) -> PlanState {
        self.plan_state
    }

    pub fn run_state(&self) -> &Run {
        &self.run
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn rows(&self) -> &Rows {
        &self.rows
    }

    pub fn validation(&self) -> Validation {
        rules_model::validation(&self.recipe)
    }

    pub fn can_restore(&self) -> bool {
        self.rules.can_restore()
    }

    pub fn busy(&self) -> bool {
        self.run.is_busy()
    }

    pub fn protected(&self) -> Vec<ProtectedEntry> {
        self.plan
            .as_ref()
            .map(|p| scope::protected_entries(&self.recipe, p))
            .unwrap_or_default()
    }

    pub fn add_menu_open(&self) -> bool {
        self.add_menu.is_some()
    }

    pub fn load_menu_open(&self) -> bool {
        self.load_menu.is_some()
    }

    pub fn scope_kind(&self) -> Option<ScopeKind> {
        ScopeKind::of(&self.recipe.scope)
    }

    /// The first reason Apply is not available, `None` when it is.
    pub fn apply_blocker(&self) -> Option<String> {
        if self.busy() {
            return Some(t::B_BUSY.get().to_string());
        }
        if let Validation::Invalid { text, .. } = self.validation() {
            return Some(text);
        }
        match (&self.plan, self.plan_state) {
            (None, _) | (_, PlanState::None) => Some(t::B_PREVIEW_FIRST.get().to_string()),
            (Some(_), PlanState::OutOfDate) => Some(t::B_PREVIEW_AGAIN.get().to_string()),
            (Some(_), PlanState::Stale) => Some(t::B_STALE.get().to_string()),
            (Some(plan), PlanState::Current) => {
                (plan.counts.commits_changed == 0).then(|| t::B_NOTHING_CHANGES.get().to_string())
            }
        }
    }

    fn say(&mut self, text: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice {
            text: text.into(),
            error,
        });
        cx.notify();
    }

    // ---- the recipe ------------------------------------------------------------------------------------

    /// A recipe edit: the plan on screen no longer matches it.
    fn touch(&mut self) {
        if self.plan.is_some() && self.plan_state == PlanState::Current {
            self.plan_state = PlanState::OutOfDate;
        }
        if matches!(self.run, Run::Done(_)) {
            self.run = Run::Idle;
        }
        self.notice = None;
    }

    /// Re-lists the detail pane when the cursor moved to another rule.
    fn sync_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rules.clamp(&self.recipe.rules);
        match self.recipe.rules.get(self.rules.cursor) {
            Some(rule) => {
                let prune = self.recipe.options.prune_empty;
                if self.detail.rule != self.rules.cursor || self.detail.fields.is_empty() {
                    self.detail = DetailForm::for_rule(self.rules.cursor, rule);
                }
                self.detail.run_prune = prune;
                self.detail.run_hashes = self.recipe.options.update_message_hashes;
                self.detail.rebuild(rule);
            }
            None => self.detail = DetailForm::default(),
        }
        self.rebuild_widgets(window, cx);
        cx.notify();
    }

    fn reset_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.detail = DetailForm::default();
        self.widgets = None;
        self.sync_detail(window, cx);
    }

    /// Appends a rule of `template`; a Script rule is refused when the build has no script runtime.
    pub fn add_template(
        &mut self,
        template: RuleTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_menu = None;
        if let Some(why) = template.disabled_reason_with(cfg!(feature = "rewrite-scripts")) {
            return self.say(
                format!("{}: {}", template.label().get(), why.get()),
                true,
                cx,
            );
        }
        self.rules.add(&mut self.recipe.rules, template);
        self.touch();
        self.reset_detail(window, cx);
    }

    pub fn toggle_rule(&mut self, cx: &mut Context<Self>) {
        if self.rules.toggle(&mut self.recipe.rules) {
            self.touch();
            cx.notify();
        }
    }

    pub fn move_rule(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.move_rule(&mut self.recipe.rules, delta) {
            self.touch();
            self.reset_detail(window, cx);
        }
    }

    pub fn delete_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.remove(&mut self.recipe.rules) {
            self.touch();
            self.reset_detail(window, cx);
        }
    }

    pub fn restore_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.restore(&mut self.recipe.rules) {
            self.touch();
            self.reset_detail(window, cx);
        }
    }

    pub fn duplicate_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.duplicate(&mut self.recipe.rules) {
            self.touch();
            self.reset_detail(window, cx);
        }
    }

    pub fn select_rule(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.recipe.rules.len().saturating_sub(1);
        self.rules.cursor = ix.min(last);
        self.sync_detail(window, cx);
    }

    pub fn move_cursor(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.rules.move_cursor(&self.recipe.rules, delta);
        self.sync_detail(window, cx);
    }

    /// Puts `input` into field `at` of the detail pane.
    pub fn edit_field(
        &mut self,
        at: usize,
        input: FieldInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.detail.fields.get(at).map(|f| f.id);
        if id == Some(FieldId::PruneEmpty) {
            if let FieldInput::Choice(i) = input {
                self.recipe.options.prune_empty = if i == 0 {
                    PruneEmpty::Auto
                } else {
                    PruneEmpty::Never
                };
                self.touch();
                self.sync_detail(window, cx);
            }
            return;
        }
        if id == Some(FieldId::UpdateHashes) {
            if let FieldInput::Toggle(on) = input {
                self.recipe.options.update_message_hashes = on;
                self.touch();
                self.sync_detail(window, cx);
            }
            return;
        }
        let Some(rule) = self.recipe.rules.get_mut(self.rules.cursor) else {
            return;
        };
        if self.detail.edit(rule, at, input) {
            self.touch();
        }
        // A choice may add or remove fields: the widgets follow; a text keeps its own.
        self.rebuild_widgets(window, cx);
        cx.notify();
    }

    /// Cycles a choice field by `delta` (wrapping), or flips a toggle.
    pub fn step_field(
        &mut self,
        at: usize,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = match self.detail.fields.get(at).map(|f| &f.value) {
            Some(FieldValue::Choice { options, index }) => {
                let n = options.len() as isize;
                FieldInput::Choice(((*index as isize + delta).rem_euclid(n)) as usize)
            }
            Some(FieldValue::Toggle(on)) => FieldInput::Toggle(!on),
            _ => return,
        };
        self.edit_field(at, input, window, cx);
    }

    pub fn set_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.recipe.name = name.to_string();
        self.name
            .update(cx, |s, cx| s.set_value(name.to_string(), window, cx));
        cx.notify();
    }

    pub fn focus_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.name.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    pub fn set_scope_kind(&mut self, kind: ScopeKind, cx: &mut Context<Self>) {
        if scope::set_kind(&mut self.recipe, &self.scope_ctx, kind) {
            self.touch();
        } else {
            self.notice = Some(Notice {
                text: t::S_SELECTION.get().to_string(),
                error: true,
            });
        }
        cx.notify();
    }

    pub fn toggle_since(&mut self, cx: &mut Context<Self>) {
        let on = scope::since(&self.recipe).is_some();
        let since = if on { None } else { self.scope_ctx.since };
        if scope::set_since(&mut self.recipe, since) {
            self.touch();
        }
        cx.notify();
    }

    pub fn toggle_tags(&mut self, cx: &mut Context<Self>) {
        scope::toggle_tags(&mut self.recipe);
        self.touch();
        cx.notify();
    }

    pub fn toggle_protected(&mut self, name: &str, cx: &mut Context<Self>) {
        scope::toggle_protected(&mut self.recipe, name);
        self.touch();
        cx.notify();
    }

    /// "Include all protected branches".
    pub fn protected_all(&mut self, cx: &mut Context<Self>) {
        if let Some(plan) = &self.plan {
            if scope::check_all_protected(&mut self.recipe, plan) {
                self.touch();
            }
        }
        cx.notify();
    }

    /// "Leave out all protected branches".
    pub fn protected_none(&mut self, cx: &mut Context<Self>) {
        if scope::uncheck_all_protected(&mut self.recipe) {
            self.touch();
        }
        cx.notify();
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    pub fn step_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        let at = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0) as isize;
        self.tab = Tab::ALL[(at + delta).rem_euclid(Tab::ALL.len() as isize) as usize];
        cx.notify();
    }

    // ---- the tools -------------------------------------------------------------------------------------

    fn request_tools(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let fut = self.backend.call_typed::<RewriteTools>(
            OperationKind::RewriteTools,
            serde_json::json!({ "fresh": fresh }),
        );
        cx.spawn(async move |this, cx| {
            if let Ok(tools) = fut.await {
                let _ = this.update(cx, |this, cx| {
                    this.tools = Some(tools);
                    if fresh {
                        let text = match this.missing_tool_for_run() {
                            Some(name) => t::needs_tool(name),
                            None => crate::strings::history::TOOLS_OK.to_string(),
                        };
                        this.notice = Some(Notice { text, error: false });
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// `rewrite.check_tools`: asks the daemon to probe the tools afresh.
    pub fn check_tools(&mut self, cx: &mut Context<Self>) {
        self.request_tools(true, cx);
    }

    /// The first tool an enabled rule needs that the machine lacks.
    fn missing_tool_for_run(&self) -> Option<String> {
        let tools = self.tools.as_ref()?;
        self.recipe
            .rules
            .iter()
            .filter(|r| r.enabled)
            .find_map(|r| {
                rules_model::rule_tools_unmet(r, tools)
                    .first()
                    .map(|t| format!("{t:?}"))
            })
    }

    // ---- preview ---------------------------------------------------------------------------------------

    /// The recipe as the daemon gets it: the answer of this run filled in.
    fn request_recipe(&self) -> Recipe {
        let mut recipe = self.recipe.clone();
        if recipe.options.signatures.is_none() {
            recipe.options.signatures = self.signatures;
        }
        recipe
    }

    /// Runs the preview, unless the recipe is invalid or one is running.
    pub fn preview(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.notice = None;
        match self.validation() {
            Validation::Invalid { text, .. } => return self.say(text, true, cx),
            Validation::NeedsExtractMode => {
                return self.say(crate::strings::history::EXTRACT_NOT_HERE, true, cx)
            }
            Validation::Ok => {}
        }
        if let Some(name) = self.missing_tool_for_run() {
            return self.say(t::needs_tool(name), true, cx);
        }
        self.generation += 1;
        let generation = self.generation;
        self.run = Run::Previewing {
            since: Instant::now(),
        };
        self.rows = Rows::default();
        let fut = self.backend.call_typed::<RewritePlan>(
            OperationKind::RewritePreview,
            serde_json::json!({ "recipe": self.request_recipe(), "vouched": [] }),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.on_preview(answer, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn on_preview(
        &mut self,
        answer: Result<RewritePlan, gitpoulpi_core::Error>,
        cx: &mut Context<Self>,
    ) {
        self.run = Run::Idle;
        match answer {
            Ok(plan) => {
                self.rows = Rows {
                    total: plan.counts.commits_changed as usize,
                    ..Rows::default()
                };
                self.plan = Some(plan);
                self.plan_state = PlanState::Current;
                self.notice = None;
                self.want_rows(cx);
            }
            Err(error) => self.on_error(&error, cx),
        }
        cx.notify();
    }

    /// What a refusal or failure does to the screen: a question, the stale marker, or a line with the reason.
    fn on_error(&mut self, error: &gitpoulpi_core::Error, cx: &mut Context<Self>) {
        match error.typed() {
            Some(TypedError::RewriteRefused(RewriteRefusal::SignatureChoiceNeeded, _)) => {
                self.ask_signatures(cx)
            }
            Some(TypedError::RewriteRefused(RewriteRefusal::Stale, _)) => {
                self.plan_state = PlanState::Stale;
                self.say(t::B_STALE.get(), true, cx);
            }
            Some(TypedError::NeedsConfirmation(prompt)) => self.ask_pushed(prompt, cx),
            Some(TypedError::Canceled { .. }) => self.say(t::PREVIEW_CANCELED.get(), false, cx),
            _ => self.say(crate::daemon::host::failure_text(error), true, cx),
        }
    }

    /// Cancels the running preview: the daemon's job stops, and its answer is dropped.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.run, Run::Previewing { .. }) {
            return;
        }
        self.generation += 1;
        self.run = Run::Idle;
        let jobs: Vec<u64> = crate::daemon::activity::cancellable_jobs()
            .into_iter()
            .filter(|j| j.kind == OperationKind::RewritePreview)
            .map(|j| j.id)
            .collect();
        for id in jobs {
            let fut = self.backend.cancel_job(id);
            cx.spawn(async move |_, _| {
                let _ = fut.await;
            })
            .detach();
        }
        self.say(t::PREVIEW_CANCELED.get(), false, cx);
    }

    /// Asks for the first page of commits (and the next ones while the list is short of the total).
    fn want_rows(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = &self.plan else {
            return;
        };
        if self.rows.pending || self.rows.loaded.len() >= self.rows.total {
            return;
        }
        self.rows.pending = true;
        let run = plan.run.clone();
        let offset = self.rows.loaded.len();
        let generation = self.generation;
        let fut = self.backend.call_typed::<RowsPage>(
            OperationKind::RewriteRows,
            serde_json::to_value(RowsArgs {
                run: run.clone(),
                filter: RowFilter::Changed,
                offset,
                limit: PAGE,
            })
            .unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let page = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.rows.pending = false;
                let same = this.generation == generation
                    && this.plan.as_ref().is_some_and(|p| p.run == run);
                if let (true, Ok(page)) = (same, page) {
                    if page.offset == this.rows.loaded.len() {
                        this.rows.total = page.total;
                        this.rows.loaded.extend(page.rows);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// "Load more" of the Commits tab.
    pub fn more_rows(&mut self, cx: &mut Context<Self>) {
        self.want_rows(cx);
    }

    // ---- apply -----------------------------------------------------------------------------------------

    /// Applies the previewed plan (one undo entry). A plan that moves pushed refs asks first.
    pub fn apply(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.apply_blocker() {
            return self.say(why, true, cx);
        }
        self.send_apply(false, cx);
    }

    fn send_apply(&mut self, confirmed: bool, cx: &mut Context<Self>) {
        let Some(plan) = &self.plan else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        let args = ApplyArgs {
            run: plan.run.clone(),
            digest: plan.digest.clone(),
            confirmed,
            target: None,
        };
        self.run = Run::Applying {
            since: Instant::now(),
        };
        self.notice = None;
        let fut = self.backend.call_typed::<RewriteOutcome>(
            OperationKind::RewriteApply,
            serde_json::to_value(args).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.run = Run::Idle;
                match answer {
                    Ok(outcome) => this.finish_apply(outcome, cx),
                    Err(error) => this.on_error(&error, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_apply(&mut self, outcome: RewriteOutcome, cx: &mut Context<Self>) {
        self.backend.with_link(|l| l.request_refresh());
        cx.emit(RewriteEvent::Say(t::done_summary(outcome.commits_changed)));
        self.run = Run::Done(outcome);
        self.plan_state = PlanState::None;
        self.signatures = None;
    }

    /// Drops the plan on screen and its run in the daemon.
    pub fn discard(&mut self, cx: &mut Context<Self>) {
        if let Some(plan) = self.plan.take() {
            let fut = self.backend.call_typed::<()>(
                OperationKind::RewriteDiscard,
                serde_json::to_value(DiscardArgs { run: plan.run }).unwrap_or_default(),
            );
            cx.spawn(async move |_, _| {
                let _ = fut.await;
            })
            .detach();
        }
        self.plan_state = PlanState::None;
        self.rows = Rows::default();
        self.run = Run::Idle;
    }

    // ---- the questions (no default answer to any) ------------------------------------------------------

    fn ask_signatures(&mut self, cx: &mut Context<Self>) {
        let choices = [
            (SignaturePolicy::Strip, t::Q_SIGN_STRIP),
            (SignaturePolicy::ResignSigned, t::Q_SIGN_RESIGN_SIGNED),
            (SignaturePolicy::ResignAll, t::Q_SIGN_RESIGN_ALL),
        ];
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: t::Q_SIGN_TITLE.get().to_string(),
            lines: vec![t::Q_SIGN_PROMPT.get().to_string()],
            choices: choices.iter().map(|(_, m)| Choice::new(m.get())).collect(),
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        self.ask(cx, spec, move |ix, cx| {
            let Some((policy, _)) = choices.get(ix) else {
                return;
            };
            let policy = *policy;
            let _ = me.update(cx, |this, cx| {
                this.signatures = Some(policy);
                this.preview(cx);
            });
        });
    }

    fn ask_pushed(&mut self, prompt: String, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: t::Q_PUSHED_TITLE.get().to_string(),
            lines: vec![prompt],
            choices: vec![
                Choice::destructive(t::Q_PUSHED_YES.get()),
                Choice::new(t::Q_PUSHED_NO.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: true,
        };
        self.ask(cx, spec, move |ix, cx| {
            if ix == 0 {
                let _ = me.update(cx, |this, cx| this.send_apply(true, cx));
            }
        });
    }

    /// Opens a question dialog on the window that has the workbench.
    fn ask(
        &mut self,
        cx: &mut Context<Self>,
        spec: Spec,
        answered: impl FnOnce(usize, &mut gpui_kit::App) + 'static,
    ) {
        let window = self.window;
        cx.spawn(async move |_, cx| {
            let _ = cx.update_window(window, |_, window, cx| {
                dialogs::open(window, cx, spec, answered, || {});
            });
        })
        .detach();
    }

    // ---- save and load ---------------------------------------------------------------------------------

    /// The recipe as it is written to disk: no secret, no answer of a run.
    fn saved_recipe(&self) -> Recipe {
        let mut recipe = self.recipe.saved();
        recipe.options.signatures = None;
        recipe
    }

    /// Writes the recipe to the repository (shared) or only for this user. A recipe needs a name.
    pub fn save(&mut self, place: RecipePlace, cx: &mut Context<Self>) {
        if self.recipe.name.trim().is_empty() {
            return self.say(t::E_NAME_NEEDED.get(), true, cx);
        }
        let Some(dir) = self.store.dir(place) else {
            return self.say(t::E_NO_CONFIG_DIR.get(), true, cx);
        };
        let holds_secrets = self.recipe.holds_secrets();
        match gitpoulpi_session::save_recipe(&dir, place, &self.saved_recipe()) {
            Ok(path) => {
                let shown = path.display();
                let text = if holds_secrets {
                    t::saved_without_secrets(shown)
                } else {
                    match place {
                        RecipePlace::Shared => t::saved_shared(shown),
                        RecipePlace::Mine => t::saved_mine(shown),
                    }
                };
                self.say(text, false, cx);
            }
            Err(error) => self.say(t::save_failed(error), true, cx),
        }
    }

    /// Every saved recipe: the repository's, then the user's.
    pub fn saved_recipes(&self) -> Vec<SavedRecipe> {
        let mut out = Vec::new();
        for place in [RecipePlace::Shared, RecipePlace::Mine] {
            if let Some(dir) = self.store.dir(place) {
                out.extend(gitpoulpi_session::list_recipes(&dir).into_iter().map(|e| {
                    SavedRecipe {
                        name: e.name,
                        place,
                        path: e.path,
                    }
                }));
            }
        }
        out
    }

    /// `rewrite.load`: lists the saved recipes.
    pub fn open_load(&mut self, cx: &mut Context<Self>) {
        let items = self.saved_recipes();
        if items.is_empty() {
            return self.say(t::E_NO_SAVED.get(), false, cx);
        }
        self.add_menu = None;
        self.load_menu = Some(items);
        cx.notify();
    }

    /// Replaces the recipe with the saved one.
    pub fn load(&mut self, saved: &SavedRecipe, window: &mut Window, cx: &mut Context<Self>) {
        self.load_menu = None;
        match gitpoulpi_session::load_recipe(&saved.path) {
            Ok(recipe) => {
                self.recipe = recipe;
                self.rules.reset();
                self.signatures = None;
                self.discard(cx);
                let name = self.recipe.name.clone();
                self.name
                    .update(cx, |s, cx| s.set_value(name.clone(), window, cx));
                self.reset_detail(window, cx);
                self.say(t::loaded(&name), false, cx);
            }
            Err(error) => self.say(t::load_failed(error), true, cx),
        }
    }

    // ---- the Add menu ----------------------------------------------------------------------------------

    pub fn open_add_menu(&mut self, cx: &mut Context<Self>) {
        self.load_menu = None;
        self.add_menu = Some(0);
        cx.notify();
    }

    pub fn close_menus(&mut self, cx: &mut Context<Self>) {
        self.add_menu = None;
        self.load_menu = None;
        cx.notify();
    }

    // ---- keys ------------------------------------------------------------------------------------------

    /// The workbench's own keys (the arrows and Esc); the `rewrite.*` ones are registry actions. `true`
    /// when the key was used.
    pub fn own_key(
        &mut self,
        key: &str,
        in_field: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(at) = self.add_menu {
            let n = RuleTemplate::ALL.len();
            match key {
                "up" => self.add_menu = Some(at.saturating_sub(1)),
                "down" => self.add_menu = Some((at + 1).min(n - 1)),
                "enter" => self.add_template(RuleTemplate::ALL[at], window, cx),
                "escape" => self.add_menu = None,
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if let Some(items) = self.load_menu.clone() {
            match key {
                "escape" => self.load_menu = None,
                "enter" => {
                    if let Some(first) = items.first() {
                        self.load(first, window, cx);
                    }
                }
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if in_field {
            return false;
        }
        match key {
            "up" => self.move_cursor(-1, window, cx),
            "down" => self.move_cursor(1, window, cx),
            "escape" => cx.emit(RewriteEvent::Close),
            _ => return false,
        }
        true
    }

    /// Runs a `rewrite.*` command.
    pub fn run(&mut self, cmd: RewriteCmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            RewriteCmd::Preview => self.preview(cx),
            RewriteCmd::Apply => self.apply(cx),
            RewriteCmd::Cancel => self.cancel(cx),
            RewriteCmd::AddRule => self.open_add_menu(cx),
            RewriteCmd::ToggleRule => self.toggle_rule(cx),
            RewriteCmd::MoveUp => self.move_rule(-1, window, cx),
            RewriteCmd::MoveDown => self.move_rule(1, window, cx),
            RewriteCmd::DeleteRule => self.delete_rule(window, cx),
            RewriteCmd::RestoreRule => self.restore_rule(window, cx),
            RewriteCmd::DuplicateRule => self.duplicate_rule(window, cx),
            RewriteCmd::NextTab => self.step_tab(1, cx),
            RewriteCmd::PrevTab => self.step_tab(-1, cx),
            RewriteCmd::SaveShared => self.save(RecipePlace::Shared, cx),
            RewriteCmd::SaveMine => self.save(RecipePlace::Mine, cx),
            RewriteCmd::Load => self.open_load(cx),
            RewriteCmd::Name => self.focus_name(window, cx),
            RewriteCmd::ProtectedAll => self.protected_all(cx),
            RewriteCmd::ProtectedNone => self.protected_none(cx),
            RewriteCmd::CheckTools => self.check_tools(cx),
        }
    }

    /// The rule under the cursor, if any (tests).
    pub fn current_rule(&self) -> Option<&Rule> {
        self.recipe.rules.get(self.rules.cursor)
    }

    /// Whether the rule under the cursor is a removal of paths (tests).
    pub fn current_is_remove_paths(&self) -> bool {
        matches!(
            self.current_rule().map(|r| &r.kind),
            Some(RuleKind::RemovePaths { .. })
        )
    }

    /// The labels of the detail pane's fields (tests).
    pub fn field_labels(&self) -> Vec<String> {
        self.detail
            .fields
            .iter()
            .map(|f| f.title().to_string())
            .collect()
    }

    /// Types `text` into the detail field whose label is `label` (tests).
    pub fn type_into(
        &mut self,
        label: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(at) = self.detail.fields.iter().position(|f| f.title() == label) else {
            return false;
        };
        self.edit_field(at, FieldInput::Text(text.to_string()), window, cx);
        true
    }
}

impl Focusable for RewriteView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Opens the workbench from the Log (see `Workspace::open_rewrite`).
pub fn scope_for(
    entry: RewriteEntry,
    selected: Option<gitpoulpi_core::domain::Oid>,
    marked: Vec<gitpoulpi_core::domain::Oid>,
    parent_of_selected: Option<gitpoulpi_core::domain::Oid>,
) -> ScopeContext {
    let mut ctx = ScopeContext {
        selection: if marked.len() > 1 { marked } else { Vec::new() },
        ..ScopeContext::default()
    };
    match entry {
        RewriteEntry::SelectedCommits => {
            if ctx.selection.is_empty() {
                ctx.selection = selected.into_iter().collect();
            }
            ctx.use_selection = true;
        }
        // The commit and everything after it: the scope starts after its (first) parent; a root commit
        // starts at the beginning.
        RewriteEntry::FromSelectedCommit => ctx.since = parent_of_selected,
        _ => {}
    }
    ctx
}
