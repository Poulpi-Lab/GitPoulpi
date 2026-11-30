//! More palette commands of the hosting sections: the metadata pickers over a request or an issue, the local
//! issue acts (close, reopen, Obsidian, the Base), push for review, the Kanban board, the issue source's
//! extra query and the New issue form in a board column.

use std::rc::Rc;

use gitpoulpi_app::palette::vocab::hosting_command::HostingCommand;
use gitpoulpi_hosting::IssueState;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::provider_name;
use gpui_kit::{App, Context, Window};

use super::HostingSections;
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};
use crate::form_dialog::{self, Field, FormSpec};
use crate::hosting::{forms, HostingAct};
use crate::meta::MetaField;
use crate::panels::board::model::NewIn;

/// Whether `cmd` is one of the commands [`HostingSections::run_extra`] runs.
pub fn is_extra(cmd: HostingCommand) -> bool {
    use HostingCommand as C;
    matches!(
        cmd,
        C::EditAssignees
            | C::EditReviewers
            | C::EditLabels
            | C::SetMilestone
            | C::CloseIssue
            | C::ReopenIssue
            | C::OpenInObsidian
            | C::CreateObsidianBase
            | C::PushForReview
            | C::OpenBoard
            | C::EditIssueQuery
    )
}

fn row(label: String, run: impl Fn(&mut Window, &mut App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: "".into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(run),
    }
}

impl HostingSections {
    /// A chooser over `(label, act)` pairs: choosing one runs its act.
    fn pick_acts(
        &mut self,
        title: String,
        rows: Vec<(String, HostingAct)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = rows
            .into_iter()
            .map(|(label, act)| {
                let me = me.clone();
                row(label, move |_, cx| {
                    let act = act.clone();
                    let _ = me.update(cx, |this, cx| this.run(act, cx));
                })
            })
            .collect();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(&title, &title), provider);
    }

    /// Runs a command of [`is_extra`]. The shared availability rules were checked by the caller.
    pub fn run_extra(&mut self, cmd: HostingCommand, window: &mut Window, cx: &mut Context<Self>) {
        use HostingCommand as C;
        match cmd {
            C::EditAssignees => self.pick_meta(MetaField::Assignees, window, cx),
            C::EditReviewers => self.pick_meta(MetaField::Reviewers, window, cx),
            C::EditLabels => self.pick_meta(MetaField::Labels, window, cx),
            C::SetMilestone => self.pick_meta(MetaField::Milestone, window, cx),
            C::CloseIssue => self.pick_local(
                msg::local_issues::PICK_CLOSE.get().to_string(),
                |i| i.state != IssueState::Closed,
                |i| HostingAct::LocalState {
                    number: i.number,
                    closed: true,
                },
                window,
                cx,
            ),
            C::ReopenIssue => self.pick_local(
                msg::local_issues::PICK_REOPEN.get().to_string(),
                |i| i.state == IssueState::Closed,
                |i| HostingAct::LocalState {
                    number: i.number,
                    closed: false,
                },
                window,
                cx,
            ),
            C::OpenInObsidian => self.pick_local(
                msg::local_issues::PICK_OBSIDIAN.get().to_string(),
                |_| true,
                |i| HostingAct::OpenObsidian(i.web_url.clone()),
                window,
                cx,
            ),
            C::CreateObsidianBase => self.run(HostingAct::CreateObsidianBase, cx),
            C::PushForReview => self.push_for_review(window, cx),
            C::OpenBoard => {
                let effect = self.ui.board_effect();
                self.emit_effect(effect, cx);
            }
            C::EditIssueQuery => self.edit_issue_query(window, cx),
            _ => {}
        }
    }

    /// The palette command for `field`: the requests and issues to choose from, then the picker.
    fn pick_meta(&mut self, field: MetaField, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.ui.meta_choices(field);
        if choices.is_empty() {
            return self.say(msg::hosting_ui::WHY_NO_META.get().to_string(), cx);
        }
        let rows = choices
            .into_iter()
            .map(|(pr, number, label)| (label, HostingAct::EditMeta { field, pr, number }))
            .collect();
        self.pick_acts(
            msg::hosting_ui::MENU_PICK_ITEM.get().to_string(),
            rows,
            window,
            cx,
        );
    }

    /// A chooser over the listed local issues `wanted` says yes to.
    fn pick_local(
        &mut self,
        title: String,
        wanted: impl Fn(&gitpoulpi_hosting::IssueSummary) -> bool,
        act: impl Fn(&gitpoulpi_hosting::IssueSummary) -> HostingAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows: Vec<(String, HostingAct)> = self
            .ui
            .snapshot()
            .map(|s| {
                s.issues
                    .iter()
                    .filter(|i| wanted(i))
                    .take(crate::hosting::meta::LIST_LIMIT)
                    .map(|i| (format!("{}  {}", i.iid_label, i.title), act(i)))
                    .collect()
            })
            .unwrap_or_default();
        if rows.is_empty() {
            return self.say(msg::hosting_ui::WHY_NO_ISSUES.get().to_string(), cx);
        }
        self.pick_acts(title, rows, window, cx);
    }

    /// The branches a Gerrit change can target; the pick pushes `HEAD` to its review ref.
    pub fn push_for_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self
            .ui
            .review_branches()
            .into_iter()
            .map(|branch| (branch.clone(), HostingAct::PushForReview { branch }))
            .collect();
        self.pick_acts(
            msg::hosting_ui::MENU_PUSH_REVIEW.get().to_string(),
            rows,
            window,
            cx,
        );
    }

    // -- the issue source's extra query ---------------------------------------------------------------------------

    /// The ISSUES section's query row: Jira JQL, Azure WIQL, YouTrack text, or Trello's list names.
    pub fn edit_issue_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = crate::hosting::issue_query_placeholder(self.ui.issues_family());
        let current = self
            .ui
            .issues_source()
            .and_then(|s| s.filter.clone())
            .unwrap_or_default();
        let spec = FormSpec {
            title: placeholder.to_string(),
            intro: Vec::new(),
            fields: vec![Field::text(placeholder, placeholder, &current)],
            submit: msg::meta_picker::APPLY.get().to_string(),
            cancel: msg::meta_picker::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |values, _, cx| {
                let typed = values.text(0).to_string();
                let _ = me.update(cx, |this, cx| {
                    let said = this
                        .ui
                        .set_issue_query((!typed.is_empty()).then_some(typed));
                    this.say(said, cx);
                    this.kick(cx);
                });
            },
        );
    }

    // -- the New issue form in a board column -----------------------------------------------------------------------

    /// The New issue form for `seed`, starting in the board column `at` names; `on_created` runs once the
    /// host made the issue.
    pub fn create_issue_in(
        &mut self,
        seed: forms::IssueSeed,
        at: NewIn,
        on_created: Rc<dyn Fn(&mut App)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let (web_seed, provider) = (seed.clone(), provider_name(seed.integration.kind));
        let form = form_dialog::open(
            window,
            cx,
            forms::issue_spec(&seed),
            forms::issue_check,
            move |values, _, cx| {
                let mut request = forms::issue_request(&seed, &values);
                if let Some(label) = at.label.clone() {
                    request.labels.push(label);
                }
                let (seed, status) = (seed.clone(), at.column.clone());
                let on_created = on_created.clone();
                let _ = me.update(cx, |this, cx| {
                    this.submit_issue_in(seed, request, status, on_created, cx)
                });
            },
        );
        forms::add_web_tool(
            &form,
            provider.to_string(),
            move |v| forms::issue_web_url(&web_seed, v),
            cx,
        );
        forms::add_issue_write_ai(&form, self.ui.repo_root(), cx);
    }
}
