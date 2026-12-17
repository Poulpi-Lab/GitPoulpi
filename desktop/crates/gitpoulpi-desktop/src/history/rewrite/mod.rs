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
//! The Secrets, Identities and Size tabs are `analysis.rs` (the model, over `gitpoulpi_app::rewrite_analysis`
//! and `gitpoulpi_link::rewrite_analysis`) and `render_analysis.rs` (the screen).
//!
//! The Script rule's editor (live check, test on selection, the AI that writes one) is `script.rs` and
//! `script_ai.rs`.
//!
//! The purge screen is `purge.rs`, the host's branch-protection how-to `howto.rs`, the Commits tab's blob diff
//! drill-in `drill.rs`, extracting a folder into a new repository (its question and folder) `paths.rs`.
//!
//! The result's push list (push with leases, the note for collaborators, the commit map) is `push.rs`.
//!
//! The Script editor overlay (the terminal UI's "Lua script" panel) is `script_editor.rs`.

#[cfg(feature = "ai")]
mod ai_rules;
#[cfg(feature = "ai")]
pub use ai_rules::dialog as rules_ai_dialog;
mod analysis;
mod detail;
pub mod drill;
mod howto;
mod menus;
pub mod paths;
mod preview_text;
mod purge;
pub mod push;
pub mod question;
mod render;
mod render_analysis;
pub mod scope;
mod script;
#[cfg(feature = "ai")]
mod script_ai;
#[cfg(feature = "ai")]
pub mod script_ai_dialog;
pub mod script_editor;
pub mod tools;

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

use crate::agent_view::proposal::Mark;
use crate::commands::history_ops::RewriteCmd;
use crate::daemon::Shared;
use crate::dialogs::{self, Spec};
use detail::DetailWidgets;
pub use gitpoulpi_link::rewrite_model::{
    apply_blocker, save_recipe, saved_recipes, Notice, PlanState, RecipeStore, SavedRecipe,
};
pub use gitpoulpi_link::rewrite_script::{result_lines, CheckView, ResultLine};
pub use howto::HostState;
pub use purge::{fix_of, Fix, PurgeScreen};
use scope::{ProtectedEntry, ScopeContext, ScopeKind};

/// The key context of the workbench.
pub const CONTEXT: &str = "GpRewrite";

gpui_kit::actions!(gp_rewrite, [ZoneNext, ZonePrev]);

/// Tab and Shift+Tab walk the workbench's zones (Scope, Rules, Preview) as the terminal UI's `cycle_focus`;
/// they win over the framework's focus walk, which a text field keeps.
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", ZoneNext, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("shift-tab", ZonePrev, Some(CONTEXT)),
    ]);
    script_editor::init(cx);
}

/// How many of the newest commits "Test on selection" runs on when nothing is selected.
const TEST_SAMPLE: usize = 20;

/// Rows asked of the daemon per request.
const PAGE: usize = 200;

/// The most commits whose author, date and subject the AI form may send as a sample.
const SAMPLE_MAX: usize = 20;

/// What the workbench tells the window.
pub enum RewriteEvent {
    Close,
    Say(String),
    /// The repository an extraction made: it opens in a tab.
    OpenRepo(std::path::PathBuf),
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
    Secrets,
    Identities,
    Size,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Summary,
        Tab::Commits,
        Tab::Refs,
        Tab::Impact,
        Tab::Secrets,
        Tab::Identities,
        Tab::Size,
    ];

    /// The tabs that read the history on their own (a scan, a list, an analysis) instead of showing the plan.
    pub fn is_analysis(self) -> bool {
        matches!(self, Tab::Secrets | Tab::Identities | Tab::Size)
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Summary => t::TAB_SUMMARY,
            Tab::Commits => t::TAB_COMMITS,
            Tab::Refs => t::TAB_REFS,
            Tab::Impact => t::TAB_IMPACT,
            Tab::Secrets => gitpoulpi_i18n::msg::rewrite_secrets::TAB,
            Tab::Identities => gitpoulpi_i18n::msg::rewrite_identities::TAB,
            Tab::Size => gitpoulpi_i18n::msg::rewrite_size::TAB,
        }
        .get()
    }
}

/// The commits of the plan, paged in from the daemon.
#[derive(Default)]
pub struct Rows {
    /// Which commits the Commits tab lists (the terminal UI's Filter dropdown).
    pub filter: RowFilter,
    /// Rows matching the filter in the whole plan (as the daemon counted).
    pub total: usize,
    pub loaded: Vec<CommitChange>,
    /// The row under the cursor (the terminal UI's `RowsState::cursor`).
    pub cursor: usize,
    pending: bool,
    /// A page came back for this filter: `total` is the daemon's count, not the plan's guess.
    answered: bool,
}

/// How close to the end of the loaded rows the cursor asks for the next page (the terminal UI's `LOOKAHEAD`).
const LOOKAHEAD: usize = 40;

/// The filters of the Commits tab, in menu order (the terminal UI's `ROW_FILTERS`,
/// `crates/gitpoulpi-tui/src/rewrite_view/popup.rs`).
pub const ROW_FILTERS: [(RowFilter, gitpoulpi_i18n::M); 4] = [
    (RowFilter::Changed, t::FILTER_CHANGED),
    (RowFilter::Dropped, t::FILTER_DROPPED),
    (RowFilter::Pushed, t::FILTER_PUSHED),
    (RowFilter::All, t::FILTER_ALL),
];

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
    /// The notice is a refusal of the daemon (the terminal's `refusal`): a step to another tab clears it.
    refused: bool,
    store: RecipeStore,
    tools: Option<RewriteTools>,
    /// The Add menu is open, and the highlighted template.
    add_menu: Option<usize>,
    /// The dropdown of a choice of the rule editor is open: the field and the highlighted option.
    choice_menu: Option<(usize, usize)>,
    /// The Load list, while it is open.
    load_menu: Option<Vec<SavedRecipe>>,
    /// The highlighted row of the Load list.
    load_cursor: usize,
    /// The Scope dropdown is open, and its highlighted kind.
    scope_menu: Option<usize>,
    /// The Save dropdown (to the repository / for me only) is open, and its highlighted row.
    save_menu: Option<usize>,
    /// The branches and tags checklist of a refs scope is open, and its highlighted row.
    refs_menu: Option<usize>,
    /// The Commits tab's Filter dropdown is open, and its highlighted row.
    filter_menu: Option<usize>,
    /// When a click outside closed a dropdown: the click that lands on its own button right after must not
    /// open it again (the terminal UI's popup shield takes that click).
    menu_closed_at: Option<(Instant, &'static str)>,
    /// The answer to the signature question, for this run only (never saved).
    signatures: Option<SignaturePolicy>,
    /// The question the run waits on, drawn over the workbench.
    question: Option<question::Question>,
    /// The signature question's "Check signing" smoke test.
    sign_check: question::SignCheck,
    /// Bumped by every request: an answer from an older one is dropped.
    generation: u64,
    secrets: gitpoulpi_link::rewrite_analysis::SecretsState,
    size: gitpoulpi_link::rewrite_analysis::SizeState,
    identities: gitpoulpi_link::rewrite_analysis::IdentitiesState,
    /// The keys go to the list of the analysis tab on screen, not to the rules.
    preview_focus: bool,
    /// The rule's settings pane is the one in focus (a rule was just picked from the Add list).
    detail_focus: bool,
    /// The Scope bar has the keys (the terminal UI's `Focus::Scope`): Left / Right change the kind, Enter or
    /// Down open its list, Space includes the tags, `r` the branches and tags list, `o` "since".
    scope_focus: bool,
    script: script::ScriptState,
    /// The purge screen, in place of the body while it is open.
    purge: Option<PurgeScreen>,
    /// The blob diff drill-in of the Commits tab, when open.
    drill: Option<drill::Drill>,
    /// The extract question's answer and where the new repository goes.
    paths: paths::PathsState,
    /// The result's push list, once an apply finished.
    push: push::PushPanel,
    /// The host's branch protection and its how-to.
    host: HostState,
    /// Follows the cursor of the list of an analysis tab.
    list_scroll: gpui_kit::ScrollHandle,
    /// The task that collects the answers of the analysis tabs is running.
    pumping: bool,
    /// An agent's proposal filled the workbench in: it hears when the user applies the recipe.
    proposal: Option<Mark>,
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
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(t::RECIPE_UNNAMED.get()));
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
            choice_menu: None,
            load_menu: None,
            load_cursor: 0,
            scope_menu: None,
            save_menu: None,
            refs_menu: None,
            filter_menu: None,
            menu_closed_at: None,
            signatures: None,
            question: None,
            sign_check: question::SignCheck::default(),
            generation: 0,
            secrets: Default::default(),
            size: Default::default(),
            identities: Default::default(),
            preview_focus: false,
            detail_focus: false,
            scope_focus: false,
            refused: false,
            script: Default::default(),
            purge: None,
            drill: None,
            paths: paths::PathsState::default(),
            push: push::PushPanel::default(),
            host: HostState::default(),
            list_scroll: gpui_kit::ScrollHandle::new(),
            pumping: false,
            proposal: None,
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
            RewriteEntry::Identities => view.show_identities(cx),
            // The form opens once the window has the workbench on screen (it takes the focus then).
            RewriteEntry::RulesAi => {
                let me = cx.entity().downgrade();
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |view, cx| view.open_ai_rules(window, cx));
                });
            }
            RewriteEntry::ScriptAi => {
                #[cfg(feature = "ai")]
                {
                    let me = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        let _ = me.update(cx, |view, cx| view.open_ai_script_new(window, cx));
                    });
                }
            }
            RewriteEntry::Purge => view.open_purge(true, cx),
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
        scope::kind_of(&self.recipe.scope)
    }

    /// The first reason Apply is not available, `None` when it is.
    pub fn apply_blocker(&self) -> Option<String> {
        apply_blocker(
            self.busy(),
            &self.validation(),
            self.plan.as_ref(),
            self.plan_state,
        )
    }

    fn say(&mut self, text: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice {
            text: text.into(),
            error,
        });
        self.refused = false;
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
        self.schedule_check(cx);
        self.sync_script_editor(window, cx);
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
        // The new rule's settings are the pane in focus, as the terminal UI's `Focus::Detail` after a pick
        // (`rewrite_view/popup.rs`); typing still waits for a click in a field, as its Enter.
        self.preview_focus = false;
        self.detail_focus = true;
        // A new script opens its editor at once (the terminal UI's `with_rule` and Add list).
        if template == RuleTemplate::Script {
            self.open_script_editor(window, cx);
        }
        cx.notify();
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
        self.preview_focus = false;
        self.detail_focus = false;
        self.scope_focus = false;
        let last = self.recipe.rules.len().saturating_sub(1);
        self.rules.cursor = ix.min(last);
        self.sync_detail(window, cx);
    }

    pub fn move_cursor(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.detail_focus = false;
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
        if self.script_ref().is_some() {
            // Only text typed into the script is vouched for: a template a language choice put there is
            // not (the terminal UI's `note_authored`, called by the editor's keys alone).
            if id == Some(FieldId::ScriptText) && !self.script.loading {
                self.note_authored();
            }
            self.script_edited(cx);
        }
        // A choice may add or remove fields: the widgets follow; a text keeps its own.
        self.rebuild_widgets(window, cx);
        // The editor overlay follows a text that came from elsewhere and a new header.
        self.sync_script_editor(window, cx);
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

    /// Whether the Scope bar has the keys (a click or Tab put them on the preview or a rule's settings since
    /// takes them away).
    pub fn scope_focused(&self) -> bool {
        self.scope_focus && !self.preview_focus && !self.detail_focus
    }

    /// The Scope bar has the keys (a click on it, as the terminal UI's).
    pub fn focus_scope(&mut self, cx: &mut Context<Self>) {
        self.preview_focus = false;
        self.detail_focus = false;
        self.scope_focus = true;
        cx.notify();
    }

    /// Left / Right in the Scope bar: the previous or next kind the dropdown offers, round the end.
    pub fn step_scope_kind(&mut self, delta: isize, cx: &mut Context<Self>) {
        let kinds = self.scope_kinds();
        if kinds.is_empty() {
            return;
        }
        let at = kinds
            .iter()
            .position(|k| Some(*k) == self.scope_kind())
            .unwrap_or(0) as isize;
        let next = kinds[(at + delta).rem_euclid(kinds.len() as isize) as usize];
        self.set_scope_kind(next, cx);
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

    /// A click on a tab: the tab shows, the keyboard goes to the preview pane (the terminal's
    /// `RewriteHit::Tab`), and a refusal on screen goes.
    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.clear_refusal();
        self.tab = tab;
        self.enter_tab(cx);
        self.preview_focus = true;
        cx.notify();
    }

    /// `rewrite.next_tab` / `rewrite.prev_tab`: the next tab; a refusal on screen goes (`step_tab`).
    pub fn step_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.clear_refusal();
        let at = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0) as isize;
        self.tab = Tab::ALL[(at + delta).rem_euclid(Tab::ALL.len() as isize) as usize];
        self.enter_tab(cx);
        cx.notify();
    }

    fn clear_refusal(&mut self) {
        if std::mem::take(&mut self.refused) {
            self.notice = None;
        }
    }

    /// Whether the notice on screen is a refusal of the daemon (tests).
    pub fn refused(&self) -> bool {
        self.refused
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
                            Some(line) => line,
                            None => msg::desktop::HISTORY_TOOLS_OK.get().to_string(),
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

    /// The tools the whole run (its rules and its signature choice) needs that the machine lacks (the
    /// terminal UI's `missing_tools_for_run`).
    pub fn missing_tools_for_run(&self) -> Vec<tools::MissingTool> {
        let format = self
            .tools
            .as_ref()
            .map(|t| t.signing_format)
            .unwrap_or_default();
        tools::missing_for_recipe(self.tools.as_ref(), &self.request_recipe(), format)
    }

    /// The tools rule `index` needs that the machine lacks: the rule is greyed and says so.
    pub fn missing_tools(&self, index: usize) -> Vec<tools::MissingTool> {
        self.recipe
            .rules
            .get(index)
            .map(|r| tools::missing_for_rule(self.tools.as_ref(), r))
            .unwrap_or_default()
    }

    /// The first tool the run needs that the machine lacks, as the terminal UI's line.
    fn missing_tool_for_run(&self) -> Option<String> {
        self.missing_tools_for_run().first().map(|m| m.line())
    }

    // ---- preview ---------------------------------------------------------------------------------------

    /// The recipe as the daemon gets it: the answer of this run filled in.
    fn request_recipe(&self) -> Recipe {
        let mut recipe = self.recipe.clone();
        if recipe.options.signatures.is_none() {
            recipe.options.signatures = self.signatures;
        }
        // What the host protects counts as protected names (only once it was asked).
        recipe.scope_options.host_protection = self.host().filter(|h| h.asked).cloned();
        if let Some(mode) = self.paths.mode {
            for rule in &mut recipe.rules {
                if let RuleKind::MovePaths(
                    gitpoulpi_core::domain::rewrite::PathMove::ExtractSubdir { mode: m, .. },
                ) = &mut rule.kind
                {
                    m.get_or_insert(mode);
                }
            }
        }
        recipe
    }

    /// Runs the preview, unless the recipe is invalid or one is running.
    pub fn preview(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.notice = None;
        self.host.refused = false;
        match self.validation() {
            Validation::Invalid { text, .. } => return self.say(text, true, cx),
            // How to extract is asked first (the terminal UI's `preview`).
            Validation::NeedsExtractMode if self.paths.mode.is_none() => {
                return self.open_question(question::Question::ExtractMode { cursor: 0 }, cx)
            }
            Validation::Ok | Validation::NeedsExtractMode => {}
        }
        if let Some(line) = self.missing_tool_for_run() {
            return self.say(line, true, cx);
        }
        self.generation += 1;
        let generation = self.generation;
        self.run = Run::Previewing {
            since: Instant::now(),
        };
        self.rows = Rows::default();
        let fut = self.backend.call_typed::<RewritePlan>(
            OperationKind::RewritePreview,
            serde_json::json!({ "recipe": self.request_recipe(), "vouched": self.vouched_hashes() }),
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
                // Previewing the rule "Remove from history" added: the counts are on the Summary, not under
                // the findings (the terminal UI's `take_plan`).
                if matches!(self.tab, Tab::Secrets | Tab::Size) {
                    self.tab = Tab::Summary;
                }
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
            Some(TypedError::RewriteRefused(RewriteRefusal::SignatureChoiceNeeded, detail)) => {
                // The daemon's "N signed commits would be rewritten" leads with the count.
                let count = detail
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse().ok());
                self.open_question(question::Question::Signatures { count, cursor: 0 }, cx)
            }
            Some(TypedError::RewriteRefused(RewriteRefusal::Stale, _)) => {
                self.plan_state = PlanState::Stale;
                self.say(t::B_STALE.get(), true, cx);
            }
            // A finding id the history no longer holds: the secrets scan is old.
            Some(TypedError::RewriteRefused(RewriteRefusal::InvalidRule, _))
                if self.secrets.result.is_some() =>
            {
                self.secrets.stale = true;
                self.say(crate::daemon::host::failure_text(error), true, cx);
            }
            Some(TypedError::RewriteRefused(RewriteRefusal::ExtractModeNeeded, _)) => {
                self.open_question(question::Question::ExtractMode { cursor: 0 }, cx)
            }
            // A script nobody trusted yet: asked, then the preview runs again (the terminal UI's
            // `classify_error`).
            Some(TypedError::RewriteRefused(RewriteRefusal::ScriptNotTrusted, hash)) => {
                self.ask_trust(hash, question::AfterTrust::Preview, cx)
            }
            Some(TypedError::NeedsConfirmation(prompt)) => {
                self.open_question(question::Question::ConfirmPushed { prompt }, cx)
            }
            // A protected ref in the way: when the host protects it, its how-to is the way out.
            Some(TypedError::RewriteRefused(RewriteRefusal::ProtectedRef, _)) => {
                self.host.refused = true;
                self.say(crate::daemon::host::failure_text(error), true, cx);
            }
            Some(TypedError::Canceled { .. }) => self.say(t::PREVIEW_CANCELED.get(), false, cx),
            _ => self.say(crate::daemon::host::failure_text(error), true, cx),
        }
        self.refused = self.notice.as_ref().is_some_and(|n| n.error);
    }

    /// Cancels the running preview: the daemon's job stops, and its answer is dropped.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.cancel_analysis(cx) {
            return;
        }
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
        if self.rows.pending || (self.rows.answered && self.rows.loaded.len() >= self.rows.total) {
            return;
        }
        self.rows.pending = true;
        let run = plan.run.clone();
        let offset = self.rows.loaded.len();
        let filter = self.rows.filter;
        let generation = self.generation;
        let fut = self.backend.call_typed::<RowsPage>(
            OperationKind::RewriteRows,
            serde_json::to_value(RowsArgs {
                run: run.clone(),
                filter,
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
                    && this.rows.filter == filter
                    && this.plan.as_ref().is_some_and(|p| p.run == run);
                if let (true, Ok(page)) = (same, page) {
                    if page.offset == this.rows.loaded.len() {
                        this.rows.answered = true;
                        this.rows.total = page.total;
                        this.rows.loaded.extend(page.rows);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Moves the Commits tab's cursor by `delta` rows (the terminal UI's `move_preview_cursor`); the next
    /// page is asked for when the cursor nears the end of what is loaded.
    pub fn move_commit_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let last = self
            .rows
            .total
            .max(self.rows.loaded.len())
            .saturating_sub(1);
        self.rows.cursor = (self.rows.cursor as isize + delta).clamp(0, last as isize) as usize;
        if self.rows.cursor + LOOKAHEAD >= self.rows.loaded.len() {
            self.want_rows(cx);
        }
        self.list_scroll.scroll_to_item(self.rows.cursor);
        cx.notify();
    }

    /// A press on row `index` of the Commits tab: the keys go to the preview, the cursor to that row.
    pub fn click_commit_row(&mut self, index: usize, cx: &mut Context<Self>) {
        self.preview_focus = true;
        self.rows.cursor = index;
        cx.notify();
    }

    /// A key of the Commits tab's list; `true` when it was used.
    fn commit_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match key {
            "up" | "k" => self.move_commit_cursor(-1, cx),
            "down" | "j" => self.move_commit_cursor(1, cx),
            "pageup" => self.move_commit_cursor(-10, cx),
            "pagedown" => self.move_commit_cursor(10, cx),
            "enter" => self.open_drill(self.rows.cursor, cx),
            _ => return false,
        }
        true
    }

    /// "Load more" of the Commits tab.
    pub fn more_rows(&mut self, cx: &mut Context<Self>) {
        self.want_rows(cx);
    }

    /// The Commits tab lists other commits (the terminal UI's `set_row_filter`): the list is asked again.
    pub fn set_row_filter(&mut self, filter: RowFilter, cx: &mut Context<Self>) {
        self.filter_menu = None;
        if self.rows.filter != filter {
            self.rows = Rows {
                filter,
                ..Rows::default()
            };
            self.want_rows(cx);
        }
        cx.notify();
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
        if let Some(mark) = &self.proposal {
            mark.confirm(&self.recipe_text());
        }
        self.generation += 1;
        let generation = self.generation;
        let args = ApplyArgs {
            run: plan.run.clone(),
            digest: plan.digest.clone(),
            confirmed,
            target: self.extract_target(),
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
                    Err(error) => {
                        this.paths_apply_failed();
                        this.on_error(&error, cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_apply(&mut self, outcome: RewriteOutcome, cx: &mut Context<Self>) {
        self.backend.with_link(|l| l.request_refresh());
        let lfs = self.plan.as_ref().is_some_and(|p| p.counts.lfs_run);
        self.push = push::PushPanel::of(&outcome, lfs);
        self.paths_applied(cx);
        cx.emit(RewriteEvent::Say(
            self.result_headline(outcome.commits_changed),
        ));
        self.run = Run::Done(outcome);
        self.plan_state = PlanState::None;
        self.signatures = None;
        // The history the findings were read in is gone.
        self.secrets.stale = true;
        self.size.stale = true;
        self.identities.loaded = None;
        self.identities.done = None;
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

    /// Writes the recipe to the repository (shared) or only for this user. A recipe needs a name.
    pub fn save(&mut self, place: RecipePlace, cx: &mut Context<Self>) {
        let notice = save_recipe(&self.store, place, &self.recipe);
        self.say(notice.text, notice.error, cx);
    }

    /// Every saved recipe: the repository's, then the user's.
    pub fn saved_recipes(&self) -> Vec<SavedRecipe> {
        saved_recipes(&self.store)
    }

    /// `rewrite.load`: lists the saved recipes.
    pub fn open_load(&mut self, cx: &mut Context<Self>) {
        let items = self.saved_recipes();
        if items.is_empty() {
            return self.say(t::E_NO_SAVED.get(), false, cx);
        }
        self.close_all_menus();
        self.load_menu = Some(items);
        self.load_cursor = 0;
        cx.notify();
    }

    /// What a recipe reads as, for "edited" to compare.
    fn recipe_text(&self) -> String {
        serde_json::to_string(&self.recipe).unwrap_or_default()
    }

    /// An agent's proposal: `recipe` becomes the workbench's, marked as proposed. Nothing is previewed, applied,
    /// purged or pushed: the user previews and applies.
    pub fn propose(
        &mut self,
        recipe: Recipe,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recipe = recipe;
        self.rules.reset();
        self.signatures = None;
        self.discard(cx);
        let name = self.recipe.name.clone();
        self.name.update(cx, |s, cx| s.set_value(name, window, cx));
        self.reset_detail(window, cx);
        mark.set_proposed(&self.recipe_text());
        self.proposal = Some(mark);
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
        self.close_all_menus();
        self.add_menu = Some(0);
        cx.notify();
    }

    pub fn close_menus(&mut self, cx: &mut Context<Self>) {
        self.close_all_menus();
        cx.notify();
    }

    fn close_all_menus(&mut self) {
        self.add_menu = None;
        self.choice_menu = None;
        self.load_menu = None;
        self.scope_menu = None;
        self.save_menu = None;
        self.refs_menu = None;
        self.filter_menu = None;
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
        if self.question_open() {
            self.question_key(key, window, cx);
            return true;
        }
        // The script editor overlay owns the keyboard: its parts take their keys (`script_editor.rs`), the
        // workbench behind it none.
        if self.script.editor.is_some() {
            return !in_field;
        }
        if self.drill.is_some() {
            self.drill_key(key, cx);
            return true;
        }
        if self.purge_open() && self.purge_key(key, cx) {
            return true;
        }
        if self.howto_open() && self.howto_key(key, cx) {
            return true;
        }
        if let Some((field, at)) = self.choice_menu {
            let n = self.choice_count(field);
            match key {
                "up" => self.choice_menu = Some((field, at.saturating_sub(1))),
                "down" => self.choice_menu = Some((field, (at + 1).min(n.saturating_sub(1)))),
                "enter" => self.pick_choice(field, at, window, cx),
                "escape" => self.choice_menu = None,
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if let Some(at) = self.add_menu {
            let order = add_menu_order();
            let n = order.len();
            match key {
                "up" => self.add_menu = Some(at.saturating_sub(1)),
                "down" => self.add_menu = Some((at + 1).min(n - 1)),
                "enter" => self.add_template(order[at], window, cx),
                "escape" => self.add_menu = None,
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if let Some(items) = self.load_menu.clone() {
            let at = self.load_cursor.min(items.len().saturating_sub(1));
            match key {
                "up" => self.load_cursor = at.saturating_sub(1),
                "down" => self.load_cursor = (at + 1).min(items.len().saturating_sub(1)),
                "escape" => self.load_menu = None,
                "enter" => {
                    if let Some(item) = items.get(at) {
                        self.load(item, window, cx);
                    }
                }
                _ => return false,
            }
            cx.notify();
            return true;
        }
        if self.small_menu_key(key, window, cx) {
            return true;
        }
        if in_field {
            return false;
        }
        if self.scope_focused() {
            match key {
                // The terminal UI's cycle: Scope, Rules, (Detail), Preview, back to Scope.
                "tab" => self.scope_focus = false,
                "shift-tab" => {
                    self.scope_focus = false;
                    self.preview_focus = true;
                }
                "left" => self.step_scope_kind(-1, cx),
                "right" => self.step_scope_kind(1, cx),
                "enter" | "down" => self.toggle_scope_menu(cx),
                "space" => self.toggle_tags(cx),
                "r" => self.toggle_refs_menu(cx),
                "o" => self.toggle_since(cx),
                _ => return false,
            }
            cx.notify();
            return true;
        }
        // The rule's settings (the terminal UI's `Focus::Detail`): their field cursor, Tab on to the preview,
        // Shift+Tab back to the rules.
        if self.detail_focus && !self.preview_focus {
            match key {
                "tab" => {
                    self.detail_focus = false;
                    self.preview_focus = true;
                    cx.notify();
                    return true;
                }
                "shift-tab" => {
                    self.detail_focus = false;
                    cx.notify();
                    return true;
                }
                _ if self.detail_key(key, window, cx) => return true,
                _ => {}
            }
        }
        // Shift+Tab from the rules, and Tab from the preview, go to the Scope bar.
        if (key == "shift-tab" && !self.preview_focus && !self.detail_focus)
            || (key == "tab" && self.preview_focus)
        {
            self.preview_focus = false;
            self.detail_focus = false;
            self.scope_focus = true;
            cx.notify();
            return true;
        }
        if key == "shift-tab" && self.preview_focus {
            self.preview_focus = false;
            cx.notify();
            return true;
        }
        // Tab moves the keys between the rules and the list of an analysis tab.
        if key == "tab" && self.tab.is_analysis() {
            self.preview_focus = !self.preview_focus;
            self.detail_focus = false;
            cx.notify();
            return true;
        }
        if self.preview_focused() && self.list_key(key, window, cx) {
            return true;
        }
        if self.result_key(key, window, cx) {
            return true;
        }
        if self.keys_in_preview() && self.tab == Tab::Commits && self.commit_key(key, cx) {
            return true;
        }
        match key {
            "up" => self.move_cursor(-1, window, cx),
            "down" => self.move_cursor(1, window, cx),
            // Enter on a rule puts the keys in its settings (the terminal UI's `Focus::Detail`).
            "enter" if !self.recipe.rules.is_empty() && !self.preview_focus => {
                self.detail_focus = true;
                cx.notify();
            }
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
            // Space ticks the row of the analysis list that has the keys, else it switches the rule.
            // Space in the Scope bar includes (or leaves out) the tags.
            RewriteCmd::ToggleRule if self.scope_focused() => self.toggle_tags(cx),
            // Space in the rule's settings opens the field under the cursor, as Enter.
            RewriteCmd::ToggleRule if self.detail_focus && !self.keys_in_preview() => {
                let at = self.detail.cursor;
                self.open_field(at, window, cx)
            }
            RewriteCmd::ToggleRule if self.preview_focused() => {
                let at = self.list_cursor();
                self.toggle_row(at, cx)
            }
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
            RewriteCmd::Analyze => self.analyse_from_anywhere(cx),
            RewriteCmd::AiRules => self.open_ai_rules(window, cx),
            RewriteCmd::HostHowto => self.open_howto(cx),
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

    /// The daemon's last answer about the tools (tests).
    pub fn tools(&self) -> Option<&RewriteTools> {
        self.tools.as_ref()
    }

    /// Puts `tools` in place of the daemon's answer, as if the machine had them (tests).
    pub fn set_tools(&mut self, tools: RewriteTools, cx: &mut Context<Self>) {
        self.tools = Some(tools);
        cx.notify();
    }

    /// The text of the detail field labelled `label`, `None` when it is not a text field (tests).
    pub fn field_text(&self, label: &str) -> Option<String> {
        self.detail
            .fields
            .iter()
            .find(|f| f.title() == label)
            .and_then(|f| match &f.value {
                FieldValue::Text(text) => Some(text.clone()),
                _ => None,
            })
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

impl RewriteView {
    /// Whether the workbench offers "Create Rules with AI": AI is built and turned on.
    pub fn ai_rules_offered(&self) -> bool {
        #[cfg(feature = "ai")]
        {
            crate::ai::enabled()
        }
        #[cfg(not(feature = "ai"))]
        {
            false
        }
    }
}

#[cfg(not(feature = "ai"))]
impl RewriteView {
    /// A build without AI has no drafting.
    pub fn open_ai_rules(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    /// Nor does a script get written by a model.
    pub fn script_ai_offered(&self) -> bool {
        false
    }

    pub fn open_ai_script(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}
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
    graph: &[gitpoulpi_core::domain::CommitNode],
    refs: &[gitpoulpi_core::domain::Ref],
) -> ScopeContext {
    use gitpoulpi_core::domain::RefKind;
    let mut ctx = ScopeContext {
        selection: if marked.len() > 1 { marked } else { Vec::new() },
        ..ScopeContext::default()
    };
    // "Test on selection" (a Script rule) runs on what is selected, else on the newest commits the Log shows.
    let picked: Vec<gitpoulpi_core::domain::Oid> = if ctx.selection.len() > 1 {
        ctx.selection.clone()
    } else {
        selected.into_iter().collect()
    };
    ctx.test_from_selection = !picked.is_empty();
    ctx.test_commits = if picked.is_empty() {
        graph.iter().take(TEST_SAMPLE).map(|n| n.id).collect()
    } else {
        picked
    };
    // What the AI may be sent when its box is ticked: author, date and subject of the newest commits the
    // Log shows (never anything else about them), and the branch and tag names.
    ctx.sample = graph
        .iter()
        .take(SAMPLE_MAX)
        .map(|n| gitpoulpi_app::rewrite_scope::SampleRow {
            author_name: n.author_name.clone(),
            author_email: n.author_email.clone(),
            timestamp: n.timestamp,
            subject: n.summary.clone(),
        })
        .collect();
    for r in refs {
        match &r.kind {
            RefKind::LocalBranch { name } => {
                if r.is_head {
                    ctx.head_branch = Some(name.clone());
                }
                ctx.branches.push(name.clone());
            }
            RefKind::Tag { name } => ctx.tags.push(name.clone()),
            RefKind::RemoteBranch { .. } => {}
        }
    }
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

/// The templates in the order the Add menu lists them: `RuleTemplate::ALL`, as the terminal UI's dropdown.
pub(crate) fn add_menu_order() -> Vec<RuleTemplate> {
    use gitpoulpi_link::rewrite_rules::RuleTemplateKit as _;
    RuleTemplate::ALL.to_vec()
}
