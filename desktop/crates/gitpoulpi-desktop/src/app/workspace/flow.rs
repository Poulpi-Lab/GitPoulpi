//! Branching workflows at the tab: keeping the daemon's workflow report fresh, the `Flow` menu, and the
//! dialogs seeded with the tab's branches, tags and issues. The report is read again whenever the refs
//! changed (a branch moved, was made or deleted) or a workflow file was saved; the daemon caches it on
//! git's own fingerprint plus the two workflow files, so asking is cheap, and the wait is on the link's
//! thread, never here. Every command reaches [`Workspace::run_flow_cmd`], so no surface drifts from
//! another.

use std::sync::Arc;

use gitpoulpi_app::flow::view::FlowView;
use gitpoulpi_app::palette::vocab::flow::FlowCmd;
use gitpoulpi_core::domain::{OperationKind, RefKind};
use gitpoulpi_core::workflow::{MergeRequestSpec, WorkflowReport};
use gitpoulpi_i18n::msg::flow as msg;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::commands::picker::{self, PickRow};
use crate::flow::dialog::{self, FlowKind, FlowSeed};
use crate::flow::{cmd, store};
use crate::ref_target::RefTarget;

/// What the tab knows about its workflow.
#[derive(Default)]
pub(in crate::app) struct FlowState {
    view: Option<Arc<FlowView>>,
    /// A report request is out.
    asking: bool,
    /// The refs moved again while one was out.
    again: bool,
}

impl Workspace {
    /// The tab's workflow report, once it arrived.
    pub fn flow_view(&self) -> Option<Arc<FlowView>> {
        self.flow.view.clone()
    }

    /// The refs the tab last listed.
    pub(crate) fn snapshot_refs(&self, cx: &gpui_kit::App) -> Vec<gitpoulpi_core::domain::Ref> {
        self.snapshot(cx).refs
    }

    /// Makes this tab's report the one the palette reads (the tab came on screen).
    pub(in crate::app) fn show_flow_report(&self) {
        store::install(self.flow.view.clone());
    }

    /// Asks the daemon for the workflow report (one request at a time; a second ask while one is out
    /// asks again when it returns).
    pub fn ask_flow_report(&mut self, cx: &mut Context<Self>) {
        if self.flow.asking {
            self.flow.again = true;
            return;
        }
        self.flow.asking = true;
        let ask = self
            .backend
            .call::<WorkflowReport>(OperationKind::Workflow, serde_json::json!({}));
        cx.spawn(async move |this, cx| {
            let answer = ask.await;
            let _ = this.update(cx, |this, cx| {
                this.flow.asking = false;
                // A failed read keeps the report already held: "could not ask" is not "no workflow".
                if let Ok(report) = answer {
                    let view = Arc::new(FlowView::new(report));
                    this.flow.view = Some(view.clone());
                    if this.active {
                        store::install(Some(view));
                    }
                    // The sidebar groups its branches by the workflow's types.
                    this.refs.update(cx, |r, cx| r.rebuild(cx));
                    // A fetch may have brought the branch of an issue a flow made.
                    this.issue_watch_asked(cx);
                    cx.notify();
                }
                if std::mem::take(&mut this.flow.again) {
                    this.ask_flow_report(cx);
                }
            });
        })
        .detach();
    }

    /// The branch selected in the sidebar, when it is a local one.
    fn selected_local_branch(&self, cx: &gpui_kit::App) -> Option<String> {
        match self.refs.read(cx).selected_target() {
            Some(RefTarget::Local(name)) => Some(name),
            _ => None,
        }
    }

    fn flow_seed(&self, kind: FlowKind, cx: &gpui_kit::App) -> Option<FlowSeed> {
        let view = self.flow.view.clone().filter(|v| v.configured())?;
        let snap = self.snapshot(cx);
        let mut branches = Vec::new();
        let mut tags = Vec::new();
        for r in &snap.refs {
            match &r.kind {
                RefKind::LocalBranch { name } => branches.push(name.clone()),
                RefKind::Tag { name } => tags.push(name.clone()),
                _ => {}
            }
        }
        branches.sort_unstable();
        let issues = self
            .refs
            .read(cx)
            .hosting()
            .read(cx)
            .ui()
            .snapshot()
            .map(|s| gitpoulpi_link::issue_ref_picker::choices(&s.issues))
            .unwrap_or_default();
        Some(FlowSeed {
            view,
            kind,
            current: snap.head().map(|(name, _)| name.to_string()),
            selected: self.selected_local_branch(cx),
            branches,
            tags,
            issues,
            user: gitpoulpi_link::live_settings::active_profile_author().map(|a| a.name),
        })
    }

    /// Runs a Flow command: the menu, the grouping toggle, the issue flows or a dialog.
    pub fn run_flow_cmd(&mut self, flow_cmd: FlowCmd, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = cmd::unavailable(flow_cmd) {
            return self.say(why, cx);
        }
        let kind = match flow_cmd {
            FlowCmd::Menu => return self.open_flow_menu(window, cx),
            FlowCmd::ToggleGrouping => return self.toggle_flow_grouping(cx),
            // The Settings page is a Settings row.
            FlowCmd::Settings => return,
            FlowCmd::NewIssueAny | FlowCmd::NewIssue(_) | FlowCmd::PickUp => {
                return self.open_issue_flow(flow_cmd, window, cx)
            }
            FlowCmd::StartAny => FlowKind::Start(None),
            FlowCmd::Start(i) => FlowKind::Start(Some(usize::from(i))),
            FlowCmd::Finish => FlowKind::Finish,
            FlowCmd::Sync => FlowKind::Sync,
            FlowCmd::Promote => FlowKind::Promote,
            FlowCmd::SetParent => FlowKind::SetParent,
            FlowCmd::Resume => FlowKind::Resume,
        };
        match self.flow_seed(kind, cx) {
            Some(seed) => {
                let actions =
                    gitpoulpi_link::flow::actions::default_actions(self.backend.requester());
                dialog::open(seed, actions, window, cx);
            }
            None => self.say(msg::WHY_NOT_CONFIGURED.get(), cx),
        }
    }

    /// The `Flow` menu: its rows in a list with a filter (the keyboard's way to the toolbar's dropdown).
    fn open_flow_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows: Vec<(String, FlowCmd)> = cmd::menu_rows();
        if rows.is_empty() {
            return self.say(msg::WHY_NOT_CONFIGURED.get(), cx);
        }
        let provider: picker::Provider = std::rc::Rc::new(move |query, _| {
            let rows = rows
                .iter()
                .map(|(label, flow_cmd)| {
                    let flow_cmd = *flow_cmd;
                    let why = cmd::unavailable(flow_cmd);
                    PickRow {
                        label: label.clone().into(),
                        shortcut: "".into(),
                        reason: why.map(Into::into),
                        dim: why.is_some(),
                        rule_above: false,
                        run: std::rc::Rc::new(move |window, cx| {
                            crate::commands::flow_ops::run(
                                crate::commands::flow_ops::FlowOp(flow_cmd),
                                window,
                                cx,
                            )
                        }),
                    }
                })
                .collect();
            crate::commands::palette::filtered(rows, query)
        });
        picker::open(
            window,
            cx,
            crate::commands::palette::simple_texts(msg::TOOLBAR.get(), msg::TOOLBAR_TIP.get()),
            provider,
        );
    }

    /// Grouped sidebar branches, or the plain trees.
    fn toggle_flow_grouping(&mut self, cx: &mut Context<Self>) {
        let plain = !store::plain();
        store::set_plain(plain);
        self.refs.update(cx, |r, cx| r.rebuild(cx));
        self.say(
            if plain {
                msg::MENU_GROUP_ON.get()
            } else {
                msg::MENU_GROUP_OFF.get()
            },
            cx,
        );
    }

    /// New issue and Pick up (`flow::issue`).
    fn open_issue_flow(&mut self, flow_cmd: FlowCmd, window: &mut Window, cx: &mut Context<Self>) {
        crate::flow::issue::open(self, flow_cmd, window, cx);
    }

    /// A merge-request finish pushed its branch: opens the Create Pull Request form for it once the refs
    /// show the push (or after a few seconds), with the target the workflow names and a title from the
    /// branch.
    pub fn offer_flow_merge_request(&mut self, spec: MergeRequestSpec, cx: &mut Context<Self>) {
        gitpoulpi_link::flow::mr::offer(spec);
        let window = self.window;
        cx.spawn(async move |this, cx| {
            for _ in 0..60 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let step = this.update(cx, |this, cx| {
                    let snap = this.snapshot(cx);
                    let pushed = |spec: &MergeRequestSpec| {
                        snap.refs.iter().any(|r| {
                            matches!(&r.kind, RefKind::LocalBranch { name } if *name == spec.source)
                                && r.upstream.is_some()
                        })
                    };
                    gitpoulpi_link::flow::mr::take_when(|spec, waited| {
                        pushed(spec) || waited > gitpoulpi_link::flow::mr::WAIT
                    })
                });
                match step {
                    Err(_) => break,
                    Ok(Some(spec)) => {
                        let _ = window.update(cx, |_, window, cx| {
                            let _ = this.update(cx, |this, cx| {
                                this.open_flow_pull_request(spec, window, cx)
                            });
                        });
                        break;
                    }
                    Ok(None) => {}
                }
            }
        })
        .detach();
    }

    fn open_flow_pull_request(
        &mut self,
        spec: MergeRequestSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        hosting.update(cx, |h, cx| {
            h.create_pull_request_from_flow(spec, window, cx)
        });
    }
}
