//! The choosers of the hosting sections: the state filter, the provider and the repository of each list,
//! and the lists of requests and issues the palette offers (check out, open, conversation). Each is the
//! shared searchable list dialog (`commands::picker`); choosing a row runs on the sections entity.

use std::rc::Rc;

use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::{provider_name, HostingList};
use gitpoulpi_link::hosting_task::{IssueView, PrView, ProjectsState};
use gpui_kit::{App, Context, Entity, Window};

use super::HostingSections;
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};
use crate::hosting::HostingAct;

/// How many requests or issues a list chooser offers (the sidebar is the place for more).
const LIST_LIMIT: usize = 40;

fn row(label: String, shortcut: String, run: impl Fn(&mut Window, &mut App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: shortcut.into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(run),
    }
}

fn dim(label: String, why: String) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: "".into(),
        reason: Some(why.into()),
        dim: true,
        rule_above: false,
        run: Rc::new(|_, _| {}),
    }
}

/// The project list of the profile whose repository chooser is open, as the chooser sees it.
#[derive(Clone, Default)]
pub(super) struct RepoChoices {
    pub(super) names: Vec<String>,
    pub(super) loading: bool,
    pub(super) failed: Option<String>,
}

/// What a chooser's rows do on the sections entity.
type Choose = Rc<dyn Fn(&mut HostingSections, &str, &mut Context<HostingSections>)>;

fn chooser(
    me: &Entity<HostingSections>,
    value: String,
    choose: Choose,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let me = me.downgrade();
    move |_, cx| {
        let (value, choose) = (value.clone(), choose.clone());
        let _ = me.update(cx, |this, cx| choose(this, &value, cx));
    }
}

impl HostingSections {
    /// Copies the open chooser's project list from the state.
    pub(super) fn sync_repo_choices(&self) {
        let Some(profile) = self.repo_profile.as_deref() else {
            return;
        };
        let mut cell = self.repo_choices.borrow_mut();
        match self.ui.projects_of(profile) {
            Some(ProjectsState::Ready(list)) => {
                cell.names = list.iter().map(|p| p.full_name.clone()).collect();
                cell.loading = false;
                cell.failed = None;
            }
            Some(ProjectsState::Failed(why)) => cell.failed = Some(why.clone()),
            _ => cell.loading = true,
        }
    }

    fn me(&self, cx: &mut Context<Self>) -> Entity<Self> {
        cx.entity()
    }

    // -- the state filter ------------------------------------------------------------------------------

    pub fn pick_filter(&mut self, list: HostingList, window: &mut Window, cx: &mut Context<Self>) {
        let me = self.me(cx);
        let (current, labels): (&'static str, Vec<&'static str>) = match list {
            HostingList::Pulls => (
                self.ui.pr_view().label(),
                PrView::ALL.iter().map(|v| v.label()).collect(),
            ),
            HostingList::Issues => (
                self.ui.issue_view().label(),
                IssueView::ALL.iter().map(|v| v.label()).collect(),
            ),
        };
        let choose: Choose = Rc::new(move |this, value, cx| {
            let said = match list {
                HostingList::Pulls => PrView::ALL.iter().find(|v| v.label() == value).map(|v| {
                    this.ui.set_pr_view(*v);
                    msg::hosting_ui::pulls_filter_set(v.label())
                }),
                HostingList::Issues => {
                    IssueView::ALL.iter().find(|v| v.label() == value).map(|v| {
                        this.ui.set_issue_view(*v);
                        msg::hosting_ui::issues_filter_set(v.label())
                    })
                }
            };
            if let Some(said) = said {
                this.say(said, cx);
                this.kick(cx);
            }
        });
        let rows: Vec<PickRow> = labels
            .into_iter()
            .map(|l| {
                let shortcut = if l == current { "\u{2713}" } else { "" };
                row(
                    l.to_string(),
                    shortcut.to_string(),
                    chooser(&me, l.to_string(), choose.clone()),
                )
            })
            .collect();
        let title = msg::sidebar::FILTER_TITLE.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    // -- the provider -------------------------------------------------------------------------------------

    pub fn pick_provider(
        &mut self,
        list: HostingList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pulls = list == HostingList::Pulls;
        let Some(snap) = self.ui.snapshot().cloned() else {
            return self.say(msg::hosting_ui::PICK_NO_INTEGRATION.get().to_string(), cx);
        };
        let profiles = if pulls {
            &snap.pull_profiles
        } else {
            &snap.issue_profiles
        };
        if profiles.is_empty() {
            return self.say(msg::hosting_ui::PICK_NO_INTEGRATION.get().to_string(), cx);
        }
        let me = self.me(cx);
        let choose: Choose = Rc::new(move |this, value, cx| this.apply_provider(list, value, cx));
        let mut rows = Vec::new();
        let linked = if pulls {
            self.ui.pulls_linked()
        } else {
            self.ui.issues_linked()
        };
        if linked {
            rows.push(row(
                msg::hosting_ui::UNLINK_OPTION.get().to_string(),
                String::new(),
                chooser(&me, String::new(), choose.clone()),
            ));
        }
        // What the remotes propose comes first: one pick links the provider and the repository. Nothing
        // here is applied before the user picks.
        for s in snap
            .suggestions
            .iter()
            .filter(|s| profiles.iter().any(|p| p.id == s.profile.id))
        {
            rows.push(row(
                format!(
                    "{}  \u{00B7} {} \u{00B7} {} {}",
                    s.project,
                    s.remote,
                    provider_name(s.profile.kind),
                    s.profile.label
                ),
                String::new(),
                chooser(
                    &me,
                    format!("@{}\u{1f}{}", s.profile.id, s.project),
                    choose.clone(),
                ),
            ));
        }
        let current = if pulls {
            snap.pulls_target.as_ref()
        } else {
            snap.issues_target.as_ref()
        }
        .map(|t| t.profile.id.clone());
        for p in profiles {
            let mark = if current.as_deref() == Some(p.id.as_str()) {
                "\u{2713}"
            } else {
                ""
            };
            rows.push(row(
                format!("{} \u{00B7} {}", provider_name(p.kind), p.label),
                mark.to_string(),
                chooser(&me, p.id.clone(), choose.clone()),
            ));
        }
        let title = msg::hosting_ui::SELECT_PROVIDER.get();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }

    /// A provider row was chosen: `""` unlinks, `@profile<US>project` links both, else the profile
    /// alone (a repository is then asked for).
    fn apply_provider(&mut self, list: HostingList, value: &str, cx: &mut Context<Self>) {
        let pulls = list == HostingList::Pulls;
        let said = if value.is_empty() {
            if pulls {
                self.ui.clear_pulls_source();
                msg::hosting_ui::PULLS_UNLINKED.get().to_string()
            } else {
                self.ui.clear_issues_source();
                msg::hosting_ui::ISSUES_UNLINKED.get().to_string()
            }
        } else if let Some(rest) = value.strip_prefix('@') {
            let (profile, project) = rest.split_once('\u{1f}').unwrap_or((rest, ""));
            self.ui.ensure_projects(profile);
            if pulls {
                self.ui.set_pulls_source(profile, project.to_string());
                msg::hosting_ui::pulls_come_from(project)
            } else {
                self.ui.set_issues_source(profile, project.to_string());
                msg::hosting_ui::issues_come_from(project)
            }
        } else {
            let snap = self.ui.snapshot();
            let same = snap
                .and_then(|s| {
                    if pulls {
                        s.pulls_target.as_ref()
                    } else {
                        s.issues_target.as_ref()
                    }
                })
                .filter(|t| t.profile.id == value)
                .map(|t| t.project.clone())
                .unwrap_or_default();
            self.ui.ensure_projects(value);
            if pulls {
                self.ui.set_pulls_source(value, same);
                msg::hosting_ui::PULLS_PICK_REPO.get().to_string()
            } else {
                self.ui.set_issues_source(value, same);
                msg::hosting_ui::ISSUES_PICK_REPO.get().to_string()
            }
        };
        self.say(said, cx);
        self.kick(cx);
    }

    // -- the repository ---------------------------------------------------------------------------------

    pub fn pick_repo(&mut self, list: HostingList, window: &mut Window, cx: &mut Context<Self>) {
        let pulls = list == HostingList::Pulls;
        let target = self
            .ui
            .snapshot()
            .and_then(|s| {
                if pulls {
                    s.pulls_target.as_ref()
                } else {
                    s.issues_target.as_ref()
                }
            })
            .map(|t| (t.profile.id.clone(), t.project.clone()));
        let Some((profile, current)) = target else {
            let why = if pulls {
                msg::hosting_ui::WHY_PULLS_PICK_PROVIDER.get()
            } else {
                msg::hosting_ui::WHY_ISSUES_PICK_PROVIDER.get()
            };
            return self.say(why.to_string(), cx);
        };
        self.ui.ensure_projects(&profile);
        let me = self.me(cx);
        let choose: Choose = Rc::new(move |this, value, cx| {
            let profile_id = this
                .ui
                .snapshot()
                .and_then(|s| {
                    if pulls {
                        s.pulls_target.as_ref()
                    } else {
                        s.issues_target.as_ref()
                    }
                })
                .map(|t| t.profile.id.clone());
            if let Some(profile_id) = profile_id {
                let said = if pulls {
                    this.ui.set_pulls_source(&profile_id, value.to_string());
                    msg::hosting_ui::pulls_come_from(value)
                } else {
                    this.ui.set_issues_source(&profile_id, value.to_string());
                    msg::hosting_ui::issues_come_from(value)
                };
                this.say(said, cx);
                this.kick(cx);
            }
        });
        // The chooser reads the project list from a shared cell the sections keep up to date: the
        // sections entity is being updated while the chooser is built, so it cannot be read from here.
        let hosting = me.clone();
        let cell = self.repo_choices.clone();
        *cell.borrow_mut() = RepoChoices::default();
        self.repo_profile = Some(profile.clone());
        self.sync_repo_choices();
        let provider: Provider = Rc::new(move |q, _| {
            let choices = cell.borrow().clone();
            let mut rows = if let Some(why) = choices.failed {
                vec![dim(msg::hosting_ui::SELECT.get().to_string(), why)]
            } else if choices.loading {
                vec![dim(
                    msg::pull_request::LOADING.get().to_string(),
                    String::new(),
                )]
            } else {
                choices
                    .names
                    .iter()
                    .map(|name| {
                        let mark = if *name == current { "\u{2713}" } else { "" };
                        row(
                            name.clone(),
                            mark.to_string(),
                            chooser(&hosting, name.clone(), choose.clone()),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            rows = filtered(rows, q);
            // A repository the list does not hold (a path typed in) is taken as typed.
            let typed = q.trim();
            if !typed.is_empty() && !rows.iter().any(|r| r.label.as_ref() == typed) {
                rows.push(row(
                    typed.to_string(),
                    String::new(),
                    chooser(&hosting, typed.to_string(), choose.clone()),
                ));
            }
            rows
        });
        let title = msg::hosting_ui::SELECT_REPOSITORY.get();
        let picker = picker::open(window, cx, simple_texts(title, title), provider);
        self.repo_picker = Some(picker.downgrade());
    }

    // -- the requests and issues of a list ------------------------------------------------------------

    /// A chooser over the listed requests (`pr`) or issues: choosing one runs `act` on it.
    pub fn pick_item(
        &mut self,
        pr: bool,
        title: String,
        act: fn(u64, bool) -> HostingAct,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = self.me(cx);
        let rows: Vec<(u64, String, String)> = match self.ui.snapshot() {
            Some(s) if pr => s
                .prs
                .iter()
                .take(LIST_LIMIT)
                .map(|p| (p.number, p.iid_label.clone(), p.title.clone()))
                .collect(),
            Some(s) => s
                .issues
                .iter()
                .take(LIST_LIMIT)
                .map(|i| (i.number, i.iid_label.clone(), i.title.clone()))
                .collect(),
            None => Vec::new(),
        };
        let rows: Vec<PickRow> = rows
            .into_iter()
            .map(|(number, label, text)| {
                let me = me.downgrade();
                row(format!("{label}  {text}"), String::new(), move |_, cx| {
                    let _ = me.update(cx, |this, cx| this.run(act(number, pr), cx));
                })
            })
            .collect();
        let provider: Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(&title, &title), provider);
    }
}
