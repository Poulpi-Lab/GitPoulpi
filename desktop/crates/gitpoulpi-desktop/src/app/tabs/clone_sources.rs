//! The Clone form's sources (`Alt+S`, "Go to the Clone Sources"): the URL form, and one entry per connected
//! hosting account whose repositories can be listed (`gitpoulpi_link::clone_sources`). Choosing an account
//! lists its repositories in a searchable list; choosing one puts its clone URL back into the Clone form,
//! which reopens with what was typed kept. The listing runs on its own thread (`start_projects`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gitpoulpi_hosting::HostedProject;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::clone_sources::{hosted_sources, HostedSource};
use gitpoulpi_link::hosting_task::{start_projects, ClientFactory, ListPhase, ProjectsState};
use gpui_kit::{Context, Window};

use super::Shell;
use crate::commands::palette::{filtered, simple_texts};
use crate::commands::picker::{self, PickRow};
use crate::commands::status;

/// What choosing a repository does.
type Choose = Rc<dyn Fn(&HostedProject, &mut gpui_kit::App)>;

fn row(label: String, shortcut: String, run: impl Fn(&mut gpui_kit::App) + 'static) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: shortcut.into(),
        reason: None,
        dim: false,
        rule_above: false,
        run: Rc::new(move |_, cx| run(cx)),
    }
}

fn note(label: String) -> PickRow {
    PickRow {
        label: label.into(),
        shortcut: "".into(),
        reason: None,
        dim: true,
        rule_above: false,
        run: Rc::new(|_, _| {}),
    }
}

/// The rows of the repository list: the loading line, the failure, or the matching repositories.
pub fn repo_rows(state: &ProjectsState, query: &str, choose: &Choose) -> Vec<PickRow> {
    match state {
        ProjectsState::Loading => vec![note(msg::clone::LOADING.get().to_string())],
        ProjectsState::Failed(why) => vec![note(msg::clone::list_failed(why.clone()))],
        ProjectsState::Ready(list) if list.is_empty() => {
            vec![note(msg::clone::NO_REPOS.get().to_string())]
        }
        ProjectsState::Ready(list) => {
            let rows: Vec<PickRow> = list
                .iter()
                .map(|p| {
                    let (p, choose) = (p.clone(), choose.clone());
                    row(
                        p.full_name.clone(),
                        if p.private {
                            msg::clone::PRIVATE_REPO.get().to_string()
                        } else {
                            String::new()
                        },
                        move |cx| choose(&p, cx),
                    )
                })
                .collect();
            let rows = filtered(rows, query);
            if rows.is_empty() {
                vec![note(msg::clone::NO_MATCH.get().to_string())]
            } else {
                rows
            }
        }
    }
}

impl Shell {
    /// "Go to the clone sources": the URL form or a connected account's repositories. `url` and `where_to`
    /// are what the Clone form held.
    pub fn clone_sources(
        &mut self,
        url: String,
        where_to: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hooks = crate::hosting::testing::hooks(cx);
        let profiles = (hooks.profiles)();
        let sources = hosted_sources(&profiles);
        let me = cx.weak_entity();
        let (back_url, back_where) = (url.clone(), where_to.clone());
        let mut rows = vec![{
            let me = me.clone();
            row(
                msg::clone::SOURCE_URL.get().to_string(),
                String::new(),
                move |cx| {
                    let (url, where_to) = (back_url.clone(), back_where.clone());
                    reopen(&me, url, where_to, cx);
                },
            )
        }];
        if sources.is_empty() {
            rows.push(note(msg::clone::CONNECT.get().to_string()));
        }
        for source in sources {
            let (me, profiles, factory) = (me.clone(), profiles.clone(), hooks.factory.clone());
            let (url, where_to) = (url.clone(), where_to.clone());
            let label = source.label.clone();
            rows.push(row(label, String::new(), move |cx| {
                let (me, profiles, factory) = (me.clone(), profiles.clone(), factory.clone());
                let (source, url, where_to) = (source.clone(), url.clone(), where_to.clone());
                cx.defer(move |cx| {
                    let Some(window) = cx.windows().first().copied() else {
                        return;
                    };
                    let _ = window.update(cx, |_, window, cx| {
                        open_repos(&me, &source, profiles, factory, url, where_to, window, cx)
                    });
                });
            }));
        }
        let title = msg::clone::CLONE_FROM.get();
        let provider: picker::Provider = Rc::new(move |q, _| filtered(rows.clone(), q));
        picker::open(window, cx, simple_texts(title, title), provider);
    }
}

/// Reopens the Clone form on `url`.
fn reopen(me: &gpui_kit::WeakEntity<Shell>, url: String, where_to: String, cx: &mut gpui_kit::App) {
    let me = me.clone();
    cx.defer(move |cx| {
        let Some(window) = cx.windows().first().copied() else {
            return;
        };
        let _ = window.update(cx, |_, window, cx| {
            let _ = me.update(cx, |s, cx| {
                s.clone_form(&url, (!where_to.is_empty()).then_some(where_to), window, cx)
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn open_repos(
    me: &gpui_kit::WeakEntity<Shell>,
    source: &HostedSource,
    profiles: Vec<gitpoulpi_config::Integration>,
    factory: Arc<dyn ClientFactory>,
    url: String,
    where_to: String,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let _ = url;
    let Some(integration) = profiles.iter().find(|i| i.id == source.profile_id).cloned() else {
        return;
    };
    let state = Rc::new(RefCell::new(ProjectsState::Loading));
    let rx = start_projects(factory, integration, profiles, None);
    let choose: Choose = {
        let me = me.clone();
        Rc::new(move |p, cx| match p.clone_url(false) {
            Some(url) => reopen(&me, url.to_string(), where_to.clone(), cx),
            None => status::set(cx, msg::clone::no_clone_url(&p.full_name)),
        })
    };
    let provider: picker::Provider = {
        let (state, choose) = (state.clone(), choose.clone());
        Rc::new(move |q, _| repo_rows(&state.borrow(), q, &choose))
    };
    let picker = picker::open(
        window,
        cx,
        simple_texts(&source.label, msg::clone::SEARCH_HINT.get()),
        provider,
    );
    let weak = picker.downgrade();
    let notifier = crate::hosting::wake::notifier();
    let mut seen = notifier.epoch();
    cx.spawn(async move |cx| loop {
        // The listing thread pokes the notifier with each answer.
        notifier.changed(&mut seen).await;
        let mut done = false;
        while let Some(answer) = rx.try_recv() {
            *state.borrow_mut() = match answer.result {
                Ok(list) => ProjectsState::Ready(list),
                Err(why) => ProjectsState::Failed(why),
            };
            done |= answer.phase == ListPhase::Final;
        }
        if weak.update(cx, |p, cx| p.refresh(cx)).is_err() || done {
            break;
        }
    })
    .detach();
}
