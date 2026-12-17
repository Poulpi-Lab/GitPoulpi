//! What the palette's hosting commands do on the sections, and the New issue and Create pull request
//! forms. A command the shared rules gray out says why in the status line instead of running.

use gitpoulpi_app::palette::vocab::hosting_command::{command_unavailable_from, HostingCommand};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::HostingList;
use gpui_kit::{Context, Window};

use super::HostingSections;
use crate::hosting::{edit_url, forms, HostingAct};

impl HostingSections {
    /// Runs a hosting command of the palette (the shared vocabulary).
    pub fn run_command(
        &mut self,
        cmd: HostingCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use HostingCommand as C;
        if let Some(why) = command_unavailable_from(cmd, self.ui.availability()) {
            return self.say(why.to_string(), cx);
        }
        let head_url = self.ui.head_pr().map(|p| p.web_url.clone());
        let kind = self.ui.linked_snapshot().and_then(|s| s.kind);
        match cmd {
            C::OpenLinkedPr => {
                if let Some(url) = head_url {
                    self.run(HostingAct::OpenUrl(url), cx);
                }
            }
            C::EditLinkedPr => {
                if let Some(url) = head_url {
                    self.run(HostingAct::OpenUrl(edit_url(kind, &url)), cx);
                }
            }
            C::CopyLinkedPrUrl => {
                if let Some(text) = head_url {
                    self.run(
                        HostingAct::CopyText {
                            what: msg::hosting_ui::NOUN_PR_URL.get().into(),
                            text,
                        },
                        cx,
                    );
                }
            }
            C::RefreshHosting => {
                self.run(HostingAct::Refresh, cx);
                self.kick(cx);
            }
            C::CheckoutPullRequest => self.pick_item(
                true,
                msg::hosting_ui::CHECKOUT_PR_TITLE.get().to_string(),
                |number, _| HostingAct::CheckoutPullRequest { number },
                window,
                cx,
            ),
            C::OpenIssue => self.pick_item(
                false,
                msg::hosting_ui::OPEN_ISSUE.get().to_string(),
                |number, pr| HostingAct::OpenItem { number, pr },
                window,
                cx,
            ),
            C::OpenIssueConversation => self.pick_item(
                false,
                msg::item_view::MENU_PICK_CONVERSATION.get().to_string(),
                |number, pr| HostingAct::Conversation { number, pr },
                window,
                cx,
            ),
            C::ReviewPullRequest => self.pick_item(
                true,
                msg::hosting_ui::MENU_PICK_REVIEW.get().to_string(),
                |number, _| HostingAct::Review { number },
                window,
                cx,
            ),
            C::CreatePullRequest => self.create_pull_request(window, cx),
            C::CreateIssue => self.create_issue(window, cx),
            C::SearchPullRequests => self.focus_search(HostingList::Pulls, window, cx),
            C::SearchIssues => self.focus_search(HostingList::Issues, window, cx),
            C::ChoosePullRequestFilter => self.pick_filter(HostingList::Pulls, window, cx),
            C::ChooseIssueFilter => self.pick_filter(HostingList::Issues, window, cx),
            C::ChoosePullProvider => self.pick_provider(HostingList::Pulls, window, cx),
            C::ChoosePullRepository => self.pick_repo(HostingList::Pulls, window, cx),
            C::ChooseIssueProvider => self.pick_provider(HostingList::Issues, window, cx),
            C::ChooseIssueRepository => self.pick_repo(HostingList::Issues, window, cx),
            C::UnlinkPullSource => {
                self.run(HostingAct::UnlinkPulls, cx);
                self.kick(cx);
            }
            C::UnlinkIssueSource => {
                self.run(HostingAct::UnlinkIssues, cx);
                self.kick(cx);
            }
            C::UnlinkProfile => {
                self.run(HostingAct::AutomaticProfile, cx);
                self.kick(cx);
            }
            C::UseProfile => self.pick_profile(window, cx),
            c if super::extra::is_extra(c) => self.run_extra(c, window, cx),
            // `implemented` (hosting_ops.rs) lists what reaches this view: nothing else does.
            other => self.say(crate::strings::not_offered(&format!("{other:?}")), cx),
        }
    }

    /// `n` in the Refs sidebar: creates in the list the cursor is in.
    pub fn create_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_list() {
            HostingList::Pulls => self.run_command(HostingCommand::CreatePullRequest, window, cx),
            HostingList::Issues => self.run_command(HostingCommand::CreateIssue, window, cx),
        }
    }

    /// `v` in the Refs sidebar: the filter of the list the cursor is in.
    pub fn filter_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_list() {
            HostingList::Pulls => {
                self.run_command(HostingCommand::ChoosePullRequestFilter, window, cx)
            }
            HostingList::Issues => self.run_command(HostingCommand::ChooseIssueFilter, window, cx),
        }
    }

    /// `e` on a request row: its edit page on the host.
    pub fn edit_here(&mut self, cx: &mut Context<Self>) {
        let found = match self.cursor().map(|c| &c.row) {
            Some(gitpoulpi_link::hosting_rows::HostingRow::Pull(_, i)) => self
                .ui
                .snapshot()
                .and_then(|s| Some((s.kind, s.prs.get(*i)?.web_url.clone()))),
            _ => None,
        };
        match found {
            Some((kind, url)) => self.run(HostingAct::OpenUrl(edit_url(kind, &url)), cx),
            None => self.say(msg::hosting_ui::SELECT_PR_FIRST.get().to_string(), cx),
        }
    }

    // -- the profile this repository uses ---------------------------------------------------------------

    fn pick_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::commands::palette::{filtered, simple_texts};
        use crate::commands::picker::{self, PickRow, Provider};
        use std::rc::Rc;
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = self
            .ui
            .profiles()
            .into_iter()
            .filter(|i| i.enabled)
            .map(|i| {
                let label = if i.name.trim().is_empty() {
                    i.host().unwrap_or_else(|| i.id.clone())
                } else {
                    i.name.clone()
                };
                let (me, id) = (me.clone(), i.id.clone());
                PickRow {
                    label: label.into(),
                    shortcut: "".into(),
                    reason: None,
                    dim: false,
                    rule_above: false,
                    run: Rc::new(move |_, cx| {
                        let id = id.clone();
                        let _ = me.update(cx, |this, cx| {
                            this.run(HostingAct::UseProfile(id), cx);
                            this.kick(cx);
                        });
                    }),
                }
            })
            .collect();
        let title = msg::hosting_ui::MENU_REPO_INTEGRATION.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    // -- the forms -----------------------------------------------------------------------------------------

    fn create_issue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seed) = self.ui.issue_seed() else {
            return self.say(msg::hosting_ui::ISSUES_PICK_BOTH.get().to_string(), cx);
        };
        let me = cx.entity().downgrade();
        let (factory, root) = (self.ui.factory(), self.ui.repo_root().to_path_buf());
        forms::open_issue_form_with(
            window,
            cx,
            seed.clone(),
            factory,
            root,
            Default::default(),
            move |request, _, cx| {
                let _ = me.update(cx, |this, cx| this.submit_issue(seed.clone(), request, cx));
            },
        );
    }

    fn submit_issue(
        &mut self,
        seed: forms::IssueSeed,
        request: gitpoulpi_hosting::NewIssue,
        cx: &mut Context<Self>,
    ) {
        self.submit_issue_in(seed, request, None, std::rc::Rc::new(|_| {}), cx)
    }

    /// Makes the issue; `status` is the board column a local note starts in. `on_created` runs once the
    /// host answered well.
    pub(super) fn submit_issue_in(
        &mut self,
        seed: forms::IssueSeed,
        request: gitpoulpi_hosting::NewIssue,
        status: Option<String>,
        on_created: std::rc::Rc<dyn Fn(&mut gpui_kit::App)>,
        cx: &mut Context<Self>,
    ) {
        self.say(msg::issue_form::CREATING.get().to_string(), cx);
        let factory = self.ui.factory();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    forms::create_issue_in(factory, seed.integration, seed.all, request, status)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(created) => {
                        this.say(
                            msg::desktop::created(&created.reference, &created.web_url),
                            cx,
                        );
                        this.ui.demand();
                        this.kick(cx);
                        on_created(cx);
                    }
                    Err(why) => crate::problem::report_as(
                        cx,
                        crate::problem::Source::Hosting,
                        "Hosting request: create issue", // i18n-english
                        "",
                        &why,
                        None,
                    ),
                };
            });
        })
        .detach();
    }

    fn create_pull_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.create_pull_request_for(None, window, cx)
    }

    /// The Create pull request form for `branch` (a branch chosen in the Refs pane), or for the checked-out
    /// one when `None`.
    pub fn create_pull_request_for(
        &mut self,
        branch: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_pull_form(branch, None, window, cx)
    }

    /// The Create pull request form for the pair a drop of one branch on another named (both filled in).
    pub fn create_pull_request_for_drop(
        &mut self,
        drop: gitpoulpi_link::ref_drop::PrDrop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ui.gerrit_pulls() {
            return self.push_for_review(window, cx);
        }
        match self.ui.pull_seed_for_drop(&drop) {
            Ok(seed) => self.show_pull_form(seed, None, window, cx),
            Err(why) => self.say(why, cx),
        }
    }

    /// The Create pull request form of a merge-request finish: the branch the flow pushed, the target the
    /// workflow names and a title made from the branch.
    pub fn create_pull_request_from_flow(
        &mut self,
        spec: gitpoulpi_core::workflow::MergeRequestSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_pull_form(
            Some(spec.source.clone()),
            Some((spec.target.clone(), spec.title.clone())),
            window,
            cx,
        )
    }

    fn open_pull_form(
        &mut self,
        branch: Option<String>,
        prefill: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A Gerrit change is made by pushing, not by a form.
        if self.ui.gerrit_pulls() {
            return self.push_for_review(window, cx);
        }
        let seed = match branch {
            Some(branch) => self.ui.pull_seed_for(branch),
            None => self.ui.pull_seed(),
        };
        let seed = match seed {
            Ok(seed) => seed,
            Err(why) => return self.say(why, cx),
        };
        self.show_pull_form(seed, prefill, window, cx)
    }

    fn show_pull_form(
        &mut self,
        seed: forms::PullSeed,
        prefill: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The terminal UI's Title: the subject of the Log's first commit, else the branch name (a
        // merge-request finish names its own).
        let prefill = prefill.or_else(|| {
            let tip = self
                .subject_of
                .as_ref()
                .and_then(|f| f(cx))
                .filter(|s| !s.is_empty());
            let title = tip.unwrap_or_else(|| seed.local_branch.clone());
            Some((String::new(), title))
        });
        let me = cx.entity().downgrade();
        let (factory, root) = (self.ui.factory(), self.ui.repo_root().to_path_buf());
        forms::open_pull_form_with(
            window,
            cx,
            seed,
            factory,
            root,
            prefill,
            move |request, integration, cx| {
                let _ = me.update(cx, |this, cx| this.submit_pull(integration, request, cx));
            },
        );
    }

    fn submit_pull(
        &mut self,
        integration: gitpoulpi_config::Integration,
        request: gitpoulpi_hosting::NewPullRequest,
        cx: &mut Context<Self>,
    ) {
        let all = self.ui.profiles();
        self.say(msg::pull_request::OPENING.get().to_string(), cx);
        let factory = self.ui.factory();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(
                    async move { forms::create_pull_request(factory, integration, all, request) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(created) => {
                        this.say(
                            msg::desktop::created(format!("#{}", created.number), &created.web_url),
                            cx,
                        );
                        this.ui.demand();
                        this.kick(cx);
                    }
                    Err(why) => crate::problem::report_as(
                        cx,
                        crate::problem::Source::Hosting,
                        "Hosting request: create pull request", // i18n-english
                        "",
                        &why,
                        None,
                    ),
                };
            });
        })
        .detach();
    }
}
