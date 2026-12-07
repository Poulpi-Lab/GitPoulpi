//! Hosting in the window: what the PULL REQUESTS and ISSUES sections ask of it (their menus, checking a
//! request out, showing its branch in the Log, a branch named after an issue, the conversation of an
//! item) and the commands of the hosting menu and the palette. The state is `hosting::HostingUi`, the
//! sections are `panels::hosting`, the conversation is `panels::item`.

use gitpoulpi_app::keymap::Action as Key;
use gitpoulpi_app::palette::vocab::hosting_command::HostingCommand;
use gitpoulpi_app::palette::vocab::item::ItemCmd;
use gitpoulpi_core::domain::RefKind;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::item_target::ItemTarget;
use gitpoulpi_link::Action;
use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Entity, Focusable as _, Pixels, Point, Window,
};

use super::{Center, Workspace};
use crate::commands::hosting_ops::HostingOp;
use crate::commands::refs_ops::RefOp;
use crate::hosting::menus::HostingMenu;
use crate::hosting::{branch_target, Effect, HostingAct};
use crate::panels::hosting::HostingEvent;
use crate::panels::item::{ItemEvent, ItemView};
use crate::ref_menu::RefMenu;
use crate::ref_target::RefTarget;

impl Workspace {
    pub(super) fn on_hosting_event(
        &mut self,
        ev: &HostingEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            HostingEvent::Say(text) => self.say(text.clone(), cx),
            HostingEvent::Menu { menu, at } => {
                self.open_hosting_menu(menu.clone(), *at, window, cx)
            }
            HostingEvent::Effect(effect) => self.carry_effect(effect.clone(), window, cx),
            HostingEvent::Carried(action) => self.run_radar_pending(action.clone(), window, cx),
        }
    }

    /// An action of the Radar for this tab: the sections hold it until the refs or the host's lists are in.
    pub fn carry_radar(
        &mut self,
        action: gitpoulpi_link::radar::pending::Pending,
        cx: &mut Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        hosting.update(cx, |h, cx| h.carry(action, cx));
    }

    /// The carried actions whose forms are the window's: the new-branch prompt named after an issue, the
    /// Create worktree form on a request's branch.
    fn run_radar_pending(
        &mut self,
        action: gitpoulpi_link::radar::pending::Pending,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_link::radar::pending::Pending;
        match action {
            Pending::StartWork { branch } => {
                self.carry_effect(Effect::NewBranch(branch), window, cx)
            }
            Pending::Worktree { branch } => self.radar_worktree(&branch, window, cx),
            _ => {}
        }
    }

    /// Shows the menu of a hosting row (or of the toolbar's request chip) at `at`.
    pub fn open_hosting_menu(
        &mut self,
        menu: HostingMenu,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let HostingMenu { title, rows } = menu;
        self.show_menu(
            move |cx| RefMenu::for_hosting(title, rows, at, cx),
            // The menu acts on the hosting sections, not on a ref.
            RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// A row of a hosting menu was chosen.
    pub(super) fn run_hosting_act(
        &mut self,
        act: HostingAct,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        hosting.update(cx, |h, cx| h.run(act, cx));
    }

    /// What the hosting state asks the window to do.
    pub(super) fn carry_effect(
        &mut self,
        effect: Effect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        match effect {
            Effect::None => {}
            Effect::Message(text) => self.say(text, cx),
            Effect::OpenUrl(url) => {
                cx.open_url(&url);
                self.say(msg::hosting_ui::opened_in_browser(&url), cx);
            }
            Effect::Copy { what, text } => {
                let preview: String = text.chars().take(24).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.say(msg::input::copied(what, preview), cx);
            }
            Effect::Checkout { branch, remote } => {
                let refs = hosting.read(cx).ui().refs().to_vec();
                match branch_target(&refs, &remote, &branch) {
                    Some(name) => {
                        let local = refs.iter().any(
                            |r| matches!(&r.kind, RefKind::LocalBranch { name } if *name == branch),
                        );
                        let target = if local {
                            RefTarget::Local(name)
                        } else {
                            RefTarget::Remote(name)
                        };
                        self.run_ref_op(RefOp::Checkout, Some(target), window, cx);
                    }
                    None => {
                        let hint = gitpoulpi_app::keymap::paren(
                            &gitpoulpi_app::keymap::current(),
                            Key::GitFetchAll,
                        );
                        self.say(msg::input::branch_not_here(&branch, hint), cx);
                    }
                }
            }
            Effect::CheckoutPullRequestHead {
                remote,
                remote_ref,
                branch,
            } => {
                self.backend.submit(Action::CheckoutPullRequestHead {
                    remote,
                    remote_ref,
                    branch: branch.clone(),
                });
                self.say(msg::input::fetching_pr(&branch), cx);
            }
            Effect::ViewBranch { branch, remote } => {
                let refs = hosting.read(cx).ui().refs().to_vec();
                let tip = branch_target(&refs, &remote, &branch).and_then(|target| {
                    refs.iter()
                        .find(|r| gitpoulpi_app::refs_tree::ref_full_name(r) == target)
                        .map(|r| r.target)
                });
                match tip {
                    Some(oid) => {
                        self.show_log(cx);
                        self.log.update(cx, |l, cx| l.select_oid(oid, cx));
                        self.say(msg::input::showing_tip(&branch), cx);
                    }
                    None => {
                        let hint = gitpoulpi_app::keymap::paren(
                            &gitpoulpi_app::keymap::current(),
                            Key::GitFetchAll,
                        );
                        self.say(msg::input::branch_not_here(&branch, hint), cx);
                    }
                }
            }
            // The terminal UI's `InputMode::InlineName` with the name typed: the box in the Log's Ref column
            // on HEAD's row, as the Branch button's; the name box when the row cannot carry it.
            Effect::NewBranch(name) => self.with_head(window, cx, move |this, at, window, cx| {
                let kind = crate::panels::log::inline_name::NameKind::Branch;
                if !this.begin_inline_name(kind, at, false, Some(name.clone()), window, cx) {
                    this.new_branch_form_named(at, false, &name, window, cx)
                }
            }),
            Effect::Item(target) => self.open_item(*target, window, cx),
            Effect::Review(target) => self.open_review(*target, window, cx),
            Effect::Meta(target, field) => self.open_meta(*target, field, window, cx),
            Effect::Board(target) => self.open_board(*target, window, cx),
            Effect::Local(job) => self.run_local(*job, cx),
            Effect::Obsidian { link, shown } => {
                cx.open_url(&link);
                self.say(msg::local_issues::opening_obsidian(shown), cx);
            }
            Effect::StartPullRequest(branch) => {
                hosting.update(cx, |h, cx| {
                    h.create_pull_request_for(Some(branch), window, cx)
                });
            }
            Effect::Preferences(profile) => {
                crate::settings::open_integrations(profile.as_deref(), false, window, cx);
            }
            Effect::PushForReview { remote, branch } => {
                let line = msg::hosting_ui::sending_for_review(&branch);
                self.backend.submit(Action::PushForReview {
                    remote,
                    branch,
                    topic: None,
                });
                self.say(line, cx);
            }
        }
    }

    /// Opens the picker of one metadata field; once the host took the edit the lists are asked again.
    pub fn open_meta(
        &mut self,
        target: crate::meta::MetaTarget,
        field: crate::meta::MetaField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let factory = self.refs.read(cx).hosting().read(cx).ui().factory();
        let me = cx.entity().downgrade();
        crate::meta::view::open(
            window,
            cx,
            factory,
            target,
            field,
            move |text, window, cx| {
                let _ = me.update(cx, |ws, cx| {
                    ws.say(text, cx);
                    ws.refresh_hosting(window, cx);
                });
            },
        );
    }

    /// A write to the local notes folder, made off the window's thread.
    fn run_local(&mut self, job: crate::hosting::local::LocalJob, cx: &mut Context<Self>) {
        let factory = self.refs.read(cx).hosting().read(cx).ui().factory();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::hosting::local::run(factory, job) })
                .await;
            let _ = this.update(cx, |ws, cx| {
                match result {
                    Ok(text) => ws.say(text, cx),
                    Err(why) => {
                        let repo = ws.backend.repo_root();
                        crate::problem::report(
                            cx,
                            crate::problem::Source::Hosting,
                            &msg::local_issues::failed(why),
                            Some(&repo),
                        )
                    }
                }
                // The list shows what the folder holds now.
                let hosting = ws.refs.read(cx).hosting().clone();
                hosting.update(cx, |h, cx| {
                    h.ui_mut().demand();
                    h.kick(cx);
                });
            });
        })
        .detach();
    }

    // -- the conversation ---------------------------------------------------------------------------------

    /// Opens the conversation of an issue or a request in the centre, in place of the Log.
    pub fn open_item(&mut self, target: ItemTarget, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_open() {
            // The merge view or the editor may hold unsaved work: it is closed on purpose, never hidden.
            self.say(msg::desktop::CLOSE_THE_VIEW_FIRST.get(), cx);
            return;
        }
        let hosting = self.refs.read(cx).hosting().clone();
        let (factory, request) = {
            let ui = hosting.read(cx).ui();
            let request = (target.key.kind
                == gitpoulpi_hosting::conversation::ItemKind::PullRequest)
                .then(|| {
                    ui.snapshot().and_then(|s| {
                        s.prs
                            .iter()
                            .find(|p| p.number == target.key.number)
                            .cloned()
                    })
                })
                .flatten();
            (ui.factory(), request)
        };
        self.review = None;
        let session = self.backend.session().to_string();
        let view = cx.new(|cx| ItemView::new(target, request, factory, window, cx));
        view.update(cx, |v, _| v.set_session(session));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ItemEvent, window, cx| match ev {
                ItemEvent::Close => this.close_item(window, cx),
                ItemEvent::Say(text) => this.say(text.clone(), cx),
                ItemEvent::ShowCommit(sha) => {
                    // Leaves the conversation (and the board it came from) for the Log, the commit
                    // selected and the Log focused.
                    this.board = None;
                    this.item = None;
                    this.center = Center::Log;
                    let sha = sha.clone();
                    this.log.update(cx, |l, cx| {
                        l.show_commit_prefix(&sha, cx);
                    });
                    this.log.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                }
                ItemEvent::OpenCode(target, code) => {
                    this.open_review_on_code((**target).clone(), (**code).clone(), window, cx)
                }
                ItemEvent::Checkout(number) => this.run_hosting_act(
                    HostingAct::CheckoutPullRequest { number: *number },
                    window,
                    cx,
                ),
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.item = Some((view, sub));
        self.center = Center::Item;
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Closes the conversation and goes back to the Log.
    pub fn close_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.item.take().is_some() {
            // A card read from the board leads back to the board.
            if let Some((board, _)) = &self.board {
                self.center = Center::Board;
                board.read(cx).focus_handle(cx).focus(window, cx);
            } else {
                self.center = Center::Log;
                self.log.read(cx).focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        }
    }

    /// The open conversation, for tests and the window.
    pub fn item(&self) -> Option<&Entity<ItemView>> {
        self.item.as_ref().map(|(view, _)| view)
    }

    pub(super) fn run_item_cmd(
        &mut self,
        cmd: ItemCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.item.as_ref().map(|(v, _)| v.clone()) {
            Some(view) => {
                view.update(cx, |v, cx| v.run_cmd(cmd, window, cx));
            }
            None => self.say(msg::item_view::WHY_NO_VIEW.get(), cx),
        }
    }

    // -- the commands ---------------------------------------------------------------------------------------

    /// Runs a hosting command: of the sections (palette, Refs keys) or of the open conversation.
    pub fn run_hosting_op(&mut self, op: HostingOp, window: &mut Window, cx: &mut Context<Self>) {
        let hosting = self.refs.read(cx).hosting().clone();
        match op {
            HostingOp::Command(HostingCommand::OpenCommitReference) => {
                self.open_commit_reference(window, cx)
            }
            HostingOp::Command(HostingCommand::InsertIssueRef) => self.pick_issue_ref(window, cx),
            HostingOp::Item(cmd) => self.run_item_cmd(cmd, window, cx),
            HostingOp::Composer(cmd) => match self
                .review
                .as_ref()
                .filter(|(v, _)| v.read(cx).has_composer(cx))
                .map(|(v, _)| v.clone())
            {
                Some(view) => view.update(cx, |v, cx| v.run_composer(cmd, window, cx)),
                None => match self.item.as_ref().map(|(v, _)| v.clone()) {
                    Some(view) => view.update(cx, |v, cx| v.run_composer(cmd, window, cx)),
                    None => self.say(msg::md_editor::WHY_NO_COMPOSER.get(), cx),
                },
            },
            HostingOp::Board(cmd) => self.run_board_cmd(cmd, window, cx),
            HostingOp::SubmitForm | HostingOp::FormTool(_) => {}
            HostingOp::Command(cmd) => hosting.update(cx, |h, cx| h.run_command(cmd, window, cx)),
            HostingOp::CreateHere => hosting.update(cx, |h, cx| h.create_here(window, cx)),
            HostingOp::FilterHere => hosting.update(cx, |h, cx| h.filter_here(window, cx)),
            HostingOp::EditHere => hosting.update(cx, |h, cx| h.edit_here(cx)),
        }
    }

    /// What the palette needs to know about hosting and the open conversation.
    pub(crate) fn hosting_facts(
        &self,
        cx: &gpui_kit::App,
    ) -> (
        gitpoulpi_app::palette::vocab::hosting_command::HostingAvailability,
        Option<gitpoulpi_app::palette::vocab::item::ItemAvail>,
    ) {
        let mut avail = self.refs.read(cx).hosting().read(cx).ui().availability();
        avail.has_commit_references = !self.commit_references(cx).is_empty();
        let item = self.item.as_ref().map(|(v, _)| v.read(cx).avail(cx));
        (avail, item)
    }

    /// Refresh: the pull requests and issues are asked of the host again, and so is the open
    /// conversation.
    pub(crate) fn refresh_hosting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hosting = self.refs.read(cx).hosting().clone();
        hosting.update(cx, |h, cx| {
            h.ui_mut().demand();
            h.kick(cx);
        });
        if self.item.is_some() {
            self.run_item_cmd(ItemCmd::Refresh, window, cx);
        }
    }

    /// The conversation is on screen.
    pub fn item_is_open(&self) -> bool {
        self.center == Center::Item
    }
}
