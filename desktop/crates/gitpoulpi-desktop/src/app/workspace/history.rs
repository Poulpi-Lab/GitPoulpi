//! What the window does about the history-rewriting commands: the popups of reword, amend and the
//! interactive rebase open from the Log's selected commit, "Continue" of a stopped rebase, and the centre
//! views of the split editor and the rewrite workbench (`crate::history`). The rules are `history/`'s.

use gitpoulpi_core::domain::OperationState;
use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, Context, Entity, Focusable as _, Subscription, Window};

use super::{Center, Workspace};
use crate::commands::history_ops::{HistoryOp, SplitCmd};
use crate::history::split::{SplitEvent, SplitView};
use crate::history::{rebase, reword};

/// The centre views of the history commands, and what they replaced.
#[derive(Default)]
pub struct HistoryViews {
    pub split: Option<Entity<SplitView>>,
    /// The interactive rebase / cherry-pick view (the terminal UI's takes the Log's column).
    pub rebase: Option<Entity<rebase::RebaseView>>,
    #[cfg(feature = "history-rewrite")]
    pub rewrite: Option<Entity<crate::history::rewrite::RewriteView>>,
    under: Option<Center>,
    subs: Vec<Subscription>,
}

impl Workspace {
    /// Runs a history command: the popups and views open on the Log's selected commit.
    pub fn run_history_op(&mut self, op: HistoryOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            HistoryOp::EditMessage => self.start_reword(
                gitpoulpi_app::palette::vocab::reword_ui::AmendScope::Message,
                window,
                cx,
            ),
            HistoryOp::Amend(scope) => self.start_reword(scope, window, cx),
            HistoryOp::InteractiveRebase => {
                let Some(commit) = self.selected_history_commit(cx) else {
                    return;
                };
                let (graph, refs) = self.log.read(cx).history_facts();
                if let Some(view) =
                    rebase::start_from(cx, self.backend.clone(), &graph, &refs, commit)
                {
                    self.show_rebase(view, window, cx);
                }
            }
            HistoryOp::RebaseContinue => self.continue_rebase(cx),
            HistoryOp::SplitCommit => {
                let Some(commit) = self.selected_history_commit(cx) else {
                    return;
                };
                self.open_split(commit, None, window, cx);
            }
            HistoryOp::Split(cmd) => self.run_split_cmd(cmd, window, cx),
            HistoryOp::Rewrite(entry) => self.open_rewrite(entry, window, cx),
            HistoryOp::RewriteKey(cmd) => self.run_rewrite_cmd(cmd, window, cx),
            // The popups' own keys are routed by `commands::history_ops::run`.
            HistoryOp::Rebase(_) | HistoryOp::Reword(_) => {}
        }
    }

    /// The Log's selected commit, or a line saying there is none.
    pub(crate) fn selected_history_commit(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gitpoulpi_core::domain::Oid> {
        let commit = self.log.read(cx).selected_commit();
        if commit.is_none() {
            self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx);
        }
        commit
    }

    fn start_reword(
        &mut self,
        scope: gitpoulpi_app::palette::vocab::reword_ui::AmendScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(commit) = self.selected_history_commit(cx) else {
            return;
        };
        let (graph, refs) = self.log.read(cx).history_facts();
        reword::start(window, cx, self.backend.clone(), graph, refs, commit, scope);
    }

    /// `Rebase: Continue` from the palette: sends it when a rebase is stopped.
    fn continue_rebase(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.operation, Some(OperationState::Rebase(_))) {
            return self.say(msg::merge::MSG_NO_OPERATION.get(), cx);
        }
        self.backend.submit(gitpoulpi_link::Action::RebaseContinue);
        self.say(msg::input::CONTINUING_REBASE.get(), cx);
    }

    // ---- the split editor ------------------------------------------------------------------------------

    /// Opens the split editor on `commit`; `back_to` is the rebase popup's upstream to return to.
    pub fn open_split(
        &mut self,
        commit: gitpoulpi_core::domain::Oid,
        back_to: Option<gitpoulpi_core::domain::Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (graph, refs) = self.log.read(cx).history_facts();
        if let Err(why) = gitpoulpi_app::reword::split_precheck(&graph, &refs, commit) {
            return self.say(why, cx);
        }
        let backend = self.backend.clone();
        let view = cx.new(|cx| SplitView::new(backend, commit, back_to, window, cx));
        self.show_split(view, window, cx);
    }

    /// The split editor on what the AI proposed for the selected commit (`gitpoulpi_link::ai_request`'s
    /// `Split` answer): the plan is loaded into the editor as parts the user reviews and edits, and nothing is
    /// split until they apply it (one undo entry, like a hand split).
    #[cfg(feature = "ai")]
    pub fn open_ai_split(
        &mut self,
        source: gitpoulpi_core::domain::SplitSource,
        plan: Result<Vec<gitpoulpi_core::domain::SplitPart>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_i18n::msg::split_ui as m;
        let said = match &plan {
            Ok(_) => m::AI_PLAN_READY.get().to_string(),
            Err(why) => m::ai_failed(why),
        };
        let backend = self.backend.clone();
        let view = cx.new(|cx| SplitView::from_ai(backend, source, plan, window, cx));
        self.show_split(view, window, cx);
        self.say(said, cx);
    }

    /// Puts the interactive rebase view in the Log's column, as the terminal UI does (a full view, not a
    /// popup); it leaves again on Start, Cancel or "split...".
    pub(super) fn show_rebase(
        &mut self,
        view: Entity<rebase::RebaseView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hist.subs.clear();
        self.hist.subs.push(cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &rebase::RebaseEvent, window, cx| match ev {
                rebase::RebaseEvent::Close => this.close_history(window, cx),
            },
        ));
        self.hist.split = None;
        #[cfg(feature = "history-rewrite")]
        {
            self.hist.rewrite = None;
        }
        self.hist.rebase = Some(view);
        self.enter_history(window, cx);
    }

    /// The interactive rebase view, while it is open.
    pub fn rebase_view(&self) -> Option<&Entity<rebase::RebaseView>> {
        self.hist.rebase.as_ref()
    }

    pub(super) fn show_split(
        &mut self,
        view: Entity<SplitView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hist.subs.clear();
        self.hist.subs.push(cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &SplitEvent, window, cx| this.on_split_event(ev, window, cx),
        ));
        #[cfg(feature = "history-rewrite")]
        {
            self.hist.rewrite = None;
        }
        self.hist.rebase = None;
        self.hist.split = Some(view);
        self.enter_history(window, cx);
    }

    fn on_split_event(&mut self, ev: &SplitEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            SplitEvent::Close { back_to } => {
                let back_to = *back_to;
                self.close_history(window, cx);
                if let Some(upstream) = back_to {
                    let (graph, refs) = self.log.read(cx).history_facts();
                    if let Some(view) =
                        rebase::start_from(cx, self.backend.clone(), &graph, &refs, upstream)
                    {
                        self.show_rebase(view, window, cx);
                    }
                }
            }
            SplitEvent::Say(text) => self.say(text.clone(), cx),
        }
    }

    fn run_split_cmd(&mut self, cmd: SplitCmd, window: &mut Window, cx: &mut Context<Self>) {
        match self.hist.split.clone() {
            Some(view) if self.center == Center::Rewrite => {
                view.update(cx, |v, cx| v.run(cmd, window, cx))
            }
            _ => self.say(msg::desktop::HISTORY_NO_SPLIT_OPEN.get(), cx),
        }
    }

    // ---- the centre ------------------------------------------------------------------------------------

    fn enter_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.center != Center::Rewrite {
            self.hist.under = Some(self.center);
        }
        self.center = Center::Rewrite;
        if let Some(view) = &self.hist.split {
            view.read(cx).focus_handle(cx).focus(window, cx);
        }
        if let Some(view) = &self.hist.rebase {
            view.read(cx).focus_handle(cx).focus(window, cx);
        }
        #[cfg(feature = "history-rewrite")]
        if let Some(view) = &self.hist.rewrite {
            view.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// Closes the split editor or the workbench and goes back to what they replaced.
    pub fn close_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hist.split = None;
        self.hist.rebase = None;
        #[cfg(feature = "history-rewrite")]
        {
            self.hist.rewrite = None;
        }
        self.hist.subs.clear();
        if self.center == Center::Rewrite {
            self.center = self.hist.under.take().unwrap_or(Center::Log);
            self.log.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// Whether a history view is in the centre.
    pub fn history_open(&self) -> bool {
        self.center == Center::Rewrite
    }

    /// The split editor, while it is open.
    pub fn split_view(&self) -> Option<&Entity<SplitView>> {
        self.hist.split.as_ref()
    }

    /// The centre pane of an open history view.
    pub(super) fn history_element(&self) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::IntoElement as _;
        if let Some(split) = &self.hist.split {
            return Some(split.clone().into_any_element());
        }
        if let Some(rebase) = &self.hist.rebase {
            return Some(rebase.clone().into_any_element());
        }
        #[cfg(feature = "history-rewrite")]
        if let Some(rewrite) = &self.hist.rewrite {
            return Some(rewrite.clone().into_any_element());
        }
        None
    }

    /// The key context of the history view that has the keyboard, for the shared keymap.
    pub(super) fn history_key_context(
        &self,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> Option<gitpoulpi_app::keymap::Ctx> {
        if self.center != Center::Rewrite {
            return None;
        }
        if let Some(split) = &self.hist.split {
            if split.read(cx).focus_handle(cx).contains_focused(window, cx) {
                return Some(gitpoulpi_app::keymap::Ctx::Split);
            }
        }
        #[cfg(feature = "history-rewrite")]
        if let Some(rewrite) = &self.hist.rewrite {
            if rewrite
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
            {
                return Some(gitpoulpi_app::keymap::Ctx::Rewrite);
            }
        }
        None
    }
}

#[cfg(feature = "history-rewrite")]
impl Workspace {
    /// Opens the workbench, as the palette row or the Log menu row says: a new recipe whose scope is the
    /// current branch, the Log's selection, or the selected commit and everything after it.
    pub fn open_rewrite(
        &mut self,
        entry: gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::history::rewrite::{RecipeStore, RewriteEvent, RewriteView};
        use gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry as E;
        let selected = self.log.read(cx).selected_commit();
        if matches!(entry, E::SelectedCommits | E::FromSelectedCommit) && selected.is_none() {
            return self.say(msg::input::SELECT_COMMIT_NOT_WIP.get(), cx);
        }
        let marked = if self.log.read(cx).marked_count() > 1 {
            self.log.read(cx).target_commits()
        } else {
            Vec::new()
        };
        let (graph, refs) = self.log.read(cx).history_facts();
        let refs = refs.unwrap_or_default();
        let parent = selected.and_then(|c| {
            graph
                .iter()
                .flat_map(|g| g.nodes.iter())
                .find(|n| n.id == c)
                .and_then(|n| n.parents.first().copied())
        });
        let nodes = graph.as_ref().map(|g| g.nodes.as_slice()).unwrap_or(&[]);
        let ctx = crate::history::rewrite::scope_for(entry, selected, marked, parent, nodes, &refs);
        let store = RecipeStore {
            repo_root: self.backend.repo_root(),
            config_dir: crate::prefs::PrefsStore::get(cx)
                .paths()
                .map(|p| p.config_dir().to_path_buf()),
        };
        let backend = self.backend.clone();
        let view = cx.new(|cx| RewriteView::new(backend, store, entry, ctx, window, cx));
        self.hist.subs.clear();
        self.hist.subs.push(cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &RewriteEvent, window, cx| match ev {
                RewriteEvent::Close => this.close_history(window, cx),
                RewriteEvent::Say(text) => this.say(text.clone(), cx),
            },
        ));
        self.hist.split = None;
        self.hist.rebase = None;
        self.hist.rewrite = Some(view.clone());
        self.give_rewrite_host(&view, cx);
        self.enter_history(window, cx);
    }

    /// Hands the workbench the repository's host (what its branch protection is, and the lookup of it for a
    /// linked repository) once the repository's remotes are known.
    fn give_rewrite_host(
        &self,
        view: &Entity<crate::history::rewrite::RewriteView>,
        cx: &mut Context<Self>,
    ) {
        if !view.read(cx).wants_host() {
            return;
        }
        let hosting = self.refs.read(cx).hosting().clone();
        let wish = hosting.read(cx).ui().rewrite_host();
        if let Some(wish) = wish {
            view.update(cx, |v, cx| v.set_host(wish, cx));
        }
    }

    /// The workbench, while it is open.
    pub fn rewrite_view(&self) -> Option<&Entity<crate::history::rewrite::RewriteView>> {
        self.hist.rewrite.as_ref()
    }

    /// A plain key the workbench's analysis list owns while it has the keys, although a global action is
    /// bound to it (`r`). `true` when the list took it.
    pub fn rewrite_list_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.hist.rewrite.clone() {
            // The purge screen owns `r` (check again) while it is open, as an analysis list does.
            Some(view) if self.center == Center::Rewrite && view.read(cx).purge_open() => {
                view.update(cx, |v, cx| v.purge_key(key, cx))
            }
            Some(view) if self.center == Center::Rewrite && view.read(cx).preview_focused() => {
                view.update(cx, |v, cx| v.press_list_key(key, window, cx))
            }
            _ => false,
        }
    }

    /// Runs a `rewrite.*` key on the open workbench.
    pub fn run_rewrite_cmd(
        &mut self,
        cmd: crate::commands::history_ops::RewriteCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.hist.rewrite.clone() {
            Some(view) if self.center == Center::Rewrite => {
                self.give_rewrite_host(&view, cx);
                view.update(cx, |v, cx| v.run(cmd, window, cx))
            }
            _ => self.say(msg::desktop::HISTORY_NO_REWRITE_OPEN.get(), cx),
        }
    }
}

#[cfg(not(feature = "history-rewrite"))]
impl Workspace {
    pub fn rewrite_list_key(&mut self, _: &str, _: &mut Window, _: &mut Context<Self>) -> bool {
        false
    }

    pub fn open_rewrite(
        &mut self,
        _entry: gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    pub fn run_rewrite_cmd(
        &mut self,
        _cmd: crate::commands::history_ops::RewriteCmd,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }
}
