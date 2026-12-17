//! The New issue and Create pull request forms as a person uses them (the terminal UI's `issue_form` and
//! `pull_request`): the dropdown some providers have (Type, List, Status), the provider tabs, the lists of
//! repositories and branches, the pickers of assignees, reviewers, labels and the milestone, the web form
//! and the description's AI help. What the host answers (the choices of the dropdown, the repositories) is
//! asked on its own thread when the form opens and lands in the open form when it arrives.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::{MetaKind, NewIssue, NewPullRequest};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::{start_issue_options, start_projects, ClientFactory};
use gpui_kit::{App, AppContext as _, Entity, Window};

use super::forms::{self, ChoiceKind, IssueSeed, MetaSel, PullSeed};
use crate::form_dialog::{self, ComboOption, Field, FormView};
use crate::meta::{self, MetaField, MetaTarget};

/// Waits for an answer a worker thread will poke the window about, then hands it to `then` (which runs on
/// the application's thread).
fn wait_for<T: 'static>(
    cx: &mut App,
    poll: impl Fn() -> Option<T> + 'static,
    then: impl FnOnce(T, &mut gpui_kit::AsyncApp) + 'static,
) {
    let notifier = super::wake::notifier();
    let mut seen = notifier.epoch();
    cx.spawn(async move |cx| {
        let got = loop {
            if let Some(v) = poll() {
                break v;
            }
            notifier.changed(&mut seen).await;
        };
        then(got, cx);
    })
    .detach();
}

/// Runs `f` on the open form `weak` points at.
fn with_form(
    cx: &mut gpui_kit::AsyncApp,
    handle: gpui_kit::AnyWindowHandle,
    weak: &gpui_kit::WeakEntity<FormView>,
    f: impl FnOnce(&mut FormView, &mut Window, &mut gpui_kit::Context<FormView>),
) {
    let _ = cx.update_window(handle, |_, window, cx| {
        if let Some(form) = weak.upgrade() {
            form.update(cx, |form, cx| f(form, window, cx));
        }
    });
}

/// The pickers' chips show what they chose (the terminal UI's `Assignees: kai +1`); the note under the
/// description says why one picker is missing.
fn refresh_note(
    form: &Entity<FormView>,
    at: usize,
    state: &Rc<RefCell<MetaSel>>,
    fields: &[MetaField],
    why: Option<String>,
    cx: &mut App,
) {
    let labels: Vec<String> = fields
        .iter()
        .map(|f| state.borrow().chip_label(*f))
        .collect();
    form.update(cx, |f, cx| {
        for (ix, label) in labels.into_iter().enumerate() {
            f.set_chip_label(ix, label, cx);
        }
        f.set_note(at, why, cx)
    });
}

/// Where a New issue form starts: the board column it was opened from.
#[derive(Debug, Clone, Default)]
pub struct IssueStart {
    /// The status / list the new issue starts in (local Markdown, Trello, Linear, YouTrack).
    pub column: Option<String>,
    /// The label to add (a host board's status label).
    pub label: Option<String>,
}

/// The New issue form's width: the terminal's 80 columns.
const ISSUE_FORM_WIDTH: f32 = 680.0;

/// The Create pull request form's width: the terminal's 86 columns.
const PULL_FORM_WIDTH: f32 = 730.0;

/// Opens the New issue form. `on_submit` gets the request and the board column to start in when the
/// dropdown has not said (it may not have arrived yet).
pub fn open_issue_form(
    window: &mut Window,
    cx: &mut App,
    seed: IssueSeed,
    factory: Arc<dyn ClientFactory>,
    root: PathBuf,
    start: IssueStart,
    on_submit: impl FnOnce(NewIssue, Option<String>, &mut App) + 'static,
) -> Entity<FormView> {
    let kind = seed.integration.kind;
    let layout = forms::issue_layout(kind);
    let uses_meta = meta::supports(kind);
    let mut spec = forms::issue_spec(&seed);
    let state = Rc::new(RefCell::new(MetaSel::default()));
    if let Some(label) = start.label.clone() {
        match layout.labels {
            Some(ix) if !uses_meta => {
                if let Some(Field::Text { value, .. }) = spec.fields.get_mut(ix) {
                    *value = label;
                }
            }
            _ => state.borrow_mut().labels.push(label),
        }
    }
    let form = form_dialog::open_sized(window, cx, spec, ISSUE_FORM_WIDTH, forms::issue_check, {
        let (seed, state, column) = (seed.clone(), state.clone(), start.column.clone());
        move |values, _, cx| {
            let request = forms::issue_request(&seed, &values, &state.borrow());
            let status = column.filter(|_| request.list_id.is_none());
            on_submit(request, status, cx)
        }
    });
    // As the terminal's form: the reason it cannot be created yet in the warning colour from the start
    // ("enter a title") and Create greyed meanwhile, then lit; the description is the Markdown editor.
    form.update(cx, |f, cx| {
        f.set_live_check(cx);
        f.set_submit_lit(cx);
        f.set_markdown(layout.body, ISSUE_FORM_WIDTH, cx);
        // The terminal UI's Type / List dropdown has its label left of it (ten wide); Title and the
        // description keep theirs above.
        if let Some((ix, _)) = layout.choice {
            f.set_beside_only(vec![ix], 10, cx);
        }
    });
    let provider = gitpoulpi_link::hosting_rows::provider_name(kind).to_string();
    forms::add_web_tool(
        &form,
        provider,
        false,
        !kind.capabilities().local_folder,
        {
            let (seed, state) = (seed.clone(), state.clone());
            move |v| forms::issue_web_url(&seed, v, &state.borrow())
        },
        cx,
    );
    forms::add_issue_write_ai(&form, &root, layout.body, cx);

    // Assignees, labels and the milestone are picked from what the project has.
    if uses_meta {
        let blocked =
            gitpoulpi_hosting::scope::assignment_blocked(&seed.integration.id, &seed.project);
        let why = blocked.then(|| msg::hosting_ui::WHY_ASSIGNMENT_BLOCKED.get().to_string());
        let weak = form.downgrade();
        let fields: Vec<MetaField> = [
            MetaField::Assignees,
            MetaField::Labels,
            MetaField::Milestone,
        ]
        .into_iter()
        .filter(|f| meta::supports_field(kind, *f))
        .filter(|f| *f != MetaField::Assignees || !blocked)
        .collect();
        let all_fields = fields.clone();
        form.update(cx, |f, cx| {
            for field in fields {
                let (seed, state, factory, weak, why, all_fields) = (
                    seed.clone(),
                    state.clone(),
                    factory.clone(),
                    weak.clone(),
                    why.clone(),
                    all_fields.clone(),
                );
                let label = state.borrow().chip_label(field);
                f.add_chip(
                    label,
                    Rc::new(move |window, cx| {
                        let target = MetaTarget {
                            integration: seed.integration.clone(),
                            all: seed.all.clone(),
                            project: seed.project.clone(),
                            kind: MetaKind::Issue,
                            number: 0,
                            caption: msg::meta_picker::CREATE_ISSUE_CAPTION.get().to_string(),
                        };
                        let initial = state.borrow().values(field);
                        let (state, weak, why, all_fields) =
                            (state.clone(), weak.clone(), why.clone(), all_fields.clone());
                        meta::view::open_collect(
                            window,
                            cx,
                            factory.clone(),
                            target,
                            field,
                            initial,
                            move |applied, _, cx| {
                                state.borrow_mut().apply(applied);
                                if let Some(form) = weak.upgrade() {
                                    refresh_note(&form, layout.body, &state, &all_fields, why, cx);
                                }
                            },
                        );
                    }),
                    cx,
                );
            }
        });
        refresh_note(&form, layout.body, &state, &all_fields, why, cx);
    }

    // The Type / List / Status choices come from the host.
    if let Some((ix, kind)) = layout.choice {
        let rx = start_issue_options(
            factory,
            seed.integration.clone(),
            seed.all.clone(),
            seed.project.clone(),
        );
        let (weak, handle) = (form.downgrade(), window.window_handle());
        let preselect = start.column.clone();
        form.update(cx, |f, cx| {
            f.set_note(
                ix,
                Some(msg::issue_form::OPTIONS_LOADING.get().to_string()),
                cx,
            )
        });
        wait_for(
            cx,
            move || rx.try_recv(),
            move |answer, cx| {
                with_form(cx, handle, &weak, move |f, window, cx| match answer {
                    Ok(options) => {
                        let (list, default) = match kind {
                            ChoiceKind::Type => (options.types, options.default_type),
                            _ => (options.lists, options.default_list),
                        };
                        let rows: Vec<ComboOption> = list
                            .iter()
                            .map(|c| ComboOption::new(c.label.clone(), c.id.clone()))
                            .collect();
                        let wanted = preselect
                            .and_then(|w| {
                                list.iter()
                                    .position(|c| c.label.trim().eq_ignore_ascii_case(w.trim()))
                            })
                            .or_else(|| default.and_then(|d| list.iter().position(|c| c.id == d)));
                        f.set_note(
                            ix,
                            list.is_empty()
                                .then(|| msg::issue_form::OPTIONS_NONE.get().to_string()),
                            cx,
                        );
                        f.set_combo_options(ix, rows, cx);
                        if let Some(at) = wanted {
                            f.pick_combo(ix, at, window, cx);
                            f.focus_field(0, window, cx);
                        }
                    }
                    Err(why) => {
                        f.set_note(ix, None, cx);
                        f.set_error(Some(why), cx);
                    }
                });
            },
        );
    }
    form
}

/// Opens the Create pull request form. `prefill` is the branch to merge into and the title a merge-request
/// finish names. `on_submit` gets the request and the provider tab it is for.
pub fn open_pull_form(
    window: &mut Window,
    cx: &mut App,
    seed: PullSeed,
    factory: Arc<dyn ClientFactory>,
    root: PathBuf,
    prefill: Option<(String, String)>,
    on_submit: impl FnOnce(NewPullRequest, Integration, &mut App) + 'static,
) -> Entity<FormView> {
    // What the terminal says in its status line when the form is made.
    crate::commands::status::set(cx, msg::pull_request::OPENING_FORM.get().to_string());
    let layout = forms::pull_layout(&seed);
    let mut seed = seed;
    let mut spec = forms::pull_spec(&seed);
    if let Some((target, title)) = prefill {
        if !target.is_empty() {
            seed.target = target.clone();
            spec = forms::pull_spec(&seed);
        }
        if let Some(Field::Text { value, .. }) = spec.fields.get_mut(layout.title) {
            *value = title;
        }
    }
    let state = Rc::new(RefCell::new(MetaSel::default()));
    let check = {
        let seed = seed.clone();
        move |v: &form_dialog::Values| forms::pull_check(&seed, v)
    };
    let form = form_dialog::open_sized(window, cx, spec, PULL_FORM_WIDTH, check, {
        let (seed, state) = (seed.clone(), state.clone());
        move |values, _, cx| {
            let request = forms::pull_request(&seed, &values, &state.borrow());
            on_submit(request, forms::pull_integration(&seed, &values), cx)
        }
    });
    // The terminal UI's form says why it cannot be created yet and greys Create meanwhile.
    form.update(cx, |f, cx| f.set_live_check(cx));
    // The keyboard starts on the Title, as the terminal UI's: the lists stay closed until asked for (the
    // form's own first focus, on the From repository list, comes before this one).
    {
        let (form, title) = (form.clone(), layout.title);
        window.defer(cx, move |window, cx| {
            form.update(cx, |f, cx| f.focus_field(title, window, cx))
        });
    }
    let provider = gitpoulpi_link::hosting_rows::provider_name(seed.integration.kind).to_string();
    form.update(cx, |f, cx| {
        f.set_submit_lit(cx);
        f.set_markdown(layout.body, PULL_FORM_WIDTH, cx);
        // The terminal UI's layout: the provider tabs on top (one tab for one provider), From and To side
        // by side with an arrow between the repositories, each branch under its repository, no cross on
        // the lists, a description eight rows tall, the pickers right before the draft box.
        let tabs = seed
            .tabs
            .iter()
            .map(|t| t.label.clone())
            .collect::<Vec<_>>();
        let tabs = if tabs.is_empty() {
            vec![gitpoulpi_link::hosting_rows::provider_name(seed.integration.kind).to_string()]
        } else {
            tabs
        };
        f.set_tab_row(tabs, layout.tab, cx);
        f.add_pair(layout.from_repo, layout.to_repo, true, cx);
        f.add_pair(layout.from_branch, layout.to_branch, false, cx);
        f.set_no_clear(cx);
        f.set_area_rows(layout.body, 8, cx);
        f.set_chips_before(layout.draft, cx);
        // "Generate title and description" at the right end of the Title row, as the terminal UI's.
        f.set_extra_on_label(layout.title, cx);
    });
    forms::add_web_tool(
        &form,
        provider,
        true,
        true,
        {
            let (seed, state) = (seed.clone(), state.clone());
            move |v| forms::pull_web_url(&seed, v, &state.borrow())
        },
        cx,
    );
    forms::add_pull_write_ai(&form, &seed, &root, cx);
    #[cfg(feature = "ai")]
    super::pull_ai::attach(&form, &seed, cx);

    let all: Vec<Integration> = seed.tabs.iter().map(|t| t.integration.clone()).collect();
    let weak = form.downgrade();
    let handle = window.window_handle();

    // Assignees, reviewers, labels and the milestone of a provider that takes them.
    if seed.tabs.iter().any(|t| meta::supports(t.integration.kind)) {
        form.update(cx, |f, cx| {
            for field in MetaField::ALL {
                let (seed, state, factory, weak, all) = (
                    seed.clone(),
                    state.clone(),
                    factory.clone(),
                    weak.clone(),
                    all.clone(),
                );
                let label = state.borrow().chip_label(field);
                f.add_chip(
                    label,
                    Rc::new(move |window, cx| {
                        let Some(form) = weak.upgrade() else { return };
                        let values = form.read(cx).values(cx);
                        let integration = forms::pull_integration(&seed, &values);
                        if !meta::supports_field(integration.kind, field) {
                            form.update(cx, |f, cx| {
                                f.set_error(
                                    Some(msg::hosting_ui::WHY_NO_META.get().to_string()),
                                    cx,
                                )
                            });
                            return;
                        }
                        let target = MetaTarget {
                            integration,
                            all: all.clone(),
                            project: values.text(layout.to_repo).to_string(),
                            kind: MetaKind::PullRequest,
                            number: 0,
                            caption: msg::meta_picker::CREATE_CAPTION.get().to_string(),
                        };
                        let initial = state.borrow().values(field);
                        let (state, weak) = (state.clone(), weak.clone());
                        meta::view::open_collect(
                            window,
                            cx,
                            factory.clone(),
                            target,
                            field,
                            initial,
                            move |applied, _, cx| {
                                state.borrow_mut().apply(applied);
                                if let Some(form) = weak.upgrade() {
                                    refresh_note(
                                        &form,
                                        layout.body,
                                        &state,
                                        &MetaField::ALL,
                                        None,
                                        cx,
                                    );
                                }
                            },
                        );
                    }),
                    cx,
                );
            }
        });
    }

    // The repositories each provider has: asked once per provider, landing in the lists as they arrive.
    let projects: Rc<RefCell<std::collections::HashMap<String, Vec<String>>>> = Rc::default();
    let asked: Rc<RefCell<HashSet<String>>> = Rc::default();
    let ensure = {
        let (seed, factory, all, projects, asked, weak) = (
            seed.clone(),
            factory.clone(),
            all.clone(),
            projects.clone(),
            asked.clone(),
            weak.clone(),
        );
        Rc::new(move |tab: usize, cx: &mut App| {
            let Some(integration) = seed.tabs.get(tab).map(|t| t.integration.clone()) else {
                return;
            };
            if !asked.borrow_mut().insert(integration.id.clone()) {
                return;
            }
            let rx = start_projects(factory.clone(), integration.clone(), all.clone(), None);
            let (seed, projects, weak) = (seed.clone(), projects.clone(), weak.clone());
            wait_for(
                cx,
                move || rx.try_recv(),
                move |answer, cx| {
                    with_form(cx, handle, &weak, move |f, _, cx| match answer.result {
                        Ok(list) => {
                            projects.borrow_mut().insert(
                                answer.profile_id.clone(),
                                list.into_iter().map(|p| p.full_name).collect(),
                            );
                            let values = f.values(cx);
                            let l = forms::pull_layout(&seed);
                            if forms::pull_integration(&seed, &values).id == answer.profile_id {
                                let rows =
                                    repo_rows(&seed, tab, &projects.borrow(), &answer.profile_id);
                                f.set_combo_options(l.from_repo, rows.clone(), cx);
                                f.set_combo_options(l.to_repo, rows, cx);
                            }
                        }
                        Err(why) => {
                            crate::problem::report(cx, crate::problem::Source::Hosting, &why, None);
                            f.set_error(Some(msg::pull_request::repos_list_failed(&why)), cx)
                        }
                    });
                },
            );
        })
    };
    ensure(seed.tab, cx);

    // A branch not pushed yet leaves the source empty: the note says what to do (the form still opens).
    if seed.source_branch.is_empty() && !seed.local_branch.is_empty() {
        let note = msg::pull_request::push_first(&seed.local_branch);
        form.update(cx, |f, cx| f.set_note(layout.from_branch, Some(note), cx));
    }

    // Another provider: its own repositories, the choices of the other one are forgotten.
    form.update(cx, |f, _| {
        f.set_on_edit(Rc::new({
            let (seed, state, projects, ensure, weak) = (
                seed.clone(),
                state.clone(),
                projects.clone(),
                ensure.clone(),
                weak.clone(),
            );
            move |ix, window, cx| {
                // A source typed or picked ends the "not pushed yet" note.
                if ix == layout.from_branch {
                    if let Some(form) = weak.upgrade() {
                        if !form.read(cx).values(cx).text(ix).is_empty() {
                            form.update(cx, |f, cx| f.set_note(ix, None, cx));
                        }
                    }
                    return;
                }
                if Some(ix) != layout.tab {
                    return;
                }
                let Some(form) = weak.upgrade() else { return };
                let tab = form.read(cx).values(cx).choice(ix);
                *state.borrow_mut() = MetaSel::default();
                let id = seed
                    .tabs
                    .get(tab)
                    .map(|t| t.integration.id.clone())
                    .unwrap_or_default();
                let rows = repo_rows(&seed, tab, &projects.borrow(), &id);
                let home = if tab == seed.tab {
                    seed.project.clone()
                } else {
                    String::new()
                };
                form.update(cx, |f, cx| {
                    for at in [layout.from_repo, layout.to_repo] {
                        f.set_combo_options(at, rows.clone(), cx);
                        f.set_combo_text(at, &home, window, cx);
                    }
                    f.set_note(layout.body, None, cx);
                });
                // The chips forget the other provider's choices too.
                refresh_note(&form, layout.body, &state, &MetaField::ALL, None, cx);
                ensure(tab, cx);
            }
        }));
    });
    form
}

/// The rows of the repository lists on provider tab `tab`: the repository the remote points at (on its own
/// tab), then what the provider listed.
fn repo_rows(
    seed: &PullSeed,
    tab: usize,
    projects: &std::collections::HashMap<String, Vec<String>>,
    id: &str,
) -> Vec<ComboOption> {
    let mut names: Vec<String> = projects.get(id).cloned().unwrap_or_default();
    if tab == seed.tab && !names.contains(&seed.project) {
        names.insert(0, seed.project.clone());
    }
    names
        .into_iter()
        .map(|n| ComboOption::new(n.clone(), n))
        .collect()
}
