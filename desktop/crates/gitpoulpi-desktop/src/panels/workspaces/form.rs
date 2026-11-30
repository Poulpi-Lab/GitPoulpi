//! The New / Edit workspace form, a dialog: a name, a description, a colour, a default profile, the
//! repositories the workspace groups (the ones the session knows, checked or not, and `Add folder...`)
//! and, while AI is on, the AI instructions of the workspace. The terminal UI's `workspace_ui::dialog` over
//! the toolkit's fields; the draft is the shared `gitpoulpi_link::workspace_task::Draft`.
//!
//! Keyboard: Tab moves between the fields, Enter in the name (or `Ctrl+S`) saves, Escape and the close
//! control cancel; the colour, the profile, the AI scope and its way of combining are radio groups, the
//! repositories check boxes. The AI text is one text area switched between "every action" and each action
//! by the scope group; empty text means nothing there.

use crate::zoom::zpx;
use gitpoulpi_config::{AiAction, RepoAiInstructions, RepoInstructionsMode, WorkspaceAi};
use gitpoulpi_i18n::msg::workspace_ai as ai_m;
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_link::workspace_task::Draft;
use gpui_kit::component::{
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    radio::Radio,
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};
use std::path::PathBuf;

use super::data::{name_problem, COLORS};
use crate::theme::Skin;

/// What the form starts from.
#[derive(Debug, Clone, Default)]
pub struct Seed {
    /// `None`: a new workspace.
    pub id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub description: String,
    pub profile: Option<String>,
    /// The repositories the workspace has (or the open tabs, for "from open tabs").
    pub members: Vec<PathBuf>,
    /// Every repository the session knows: tabs, favorites, recent.
    pub known: Vec<(PathBuf, String)>,
    /// `[[profiles]]` as (id, name).
    pub profiles: Vec<(String, String)>,
    /// The names of the other workspaces.
    pub taken_names: Vec<String>,
    /// The workspace's AI instructions; `None` while AI is off (the form then never shows them and a save
    /// leaves what the workspace has).
    pub ai: Option<WorkspaceAi>,
}

type Saved = Box<dyn FnOnce(Draft, &mut Window, &mut App)>;

struct Open(WeakEntity<WsForm>);
impl Global for Open {}

pub struct WsForm {
    seed: Seed,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    color: Option<String>,
    profile: Option<String>,
    /// Every listed repository, with whether it is checked.
    repos: Vec<(PathBuf, String, bool)>,
    /// The AI instructions as edited so far (the scope on screen is written back by [`Self::ai_commit`]).
    ai: Option<WorkspaceAi>,
    /// `""`: every action, else an action key.
    ai_scope: String,
    ai_mode: RepoInstructionsMode,
    ai_text: Entity<TextareaState>,
    error: Option<String>,
    on_save: Option<Saved>,
    _subs: Vec<Subscription>,
}

/// The actions the scope group lists, in the registry's order.
fn ai_actions() -> Vec<(&'static str, &'static str)> {
    #[cfg(feature = "ai")]
    {
        AiAction::ALL
            .iter()
            .map(|a| (a.key(), gitpoulpi_link::ai_request::action_label(*a)))
            .collect()
    }
    #[cfg(not(feature = "ai"))]
    {
        let _ = AiAction::ALL;
        Vec::new()
    }
}

impl WsForm {
    fn new(seed: Seed, on_save: Saved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = {
            let (hint, value) = (m::NAME_HINT.get(), seed.name.clone());
            cx.new(|cx| {
                let mut s = InputState::new(window, cx).placeholder(hint);
                s.set_value(value, window, cx);
                s
            })
        };
        let description = {
            let (hint, value) = (m::DESCRIPTION_HINT.get(), seed.description.clone());
            cx.new(|cx| {
                let mut s = TextareaState::new(window, cx)
                    .auto_grow(2, 5)
                    .placeholder(hint);
                s.set_value(value, window, cx);
                s
            })
        };
        let ai_text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder(ai_m::PLACEHOLDER.get())
        });
        let ai = seed.ai.clone();
        let ai_mode = ai
            .as_ref()
            .map(|a| a.general.mode)
            .unwrap_or(RepoInstructionsMode::Add);
        if let Some(a) = &ai {
            let text = a.general.text.clone();
            ai_text.update(cx, |t, cx| t.set_value(text, window, cx));
        }
        let subs = vec![
            cx.subscribe_in(
                &name,
                window,
                |this: &mut WsForm, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        this.error = None;
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.save(window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &description,
                window,
                |this: &mut WsForm, _, ev: &InputEvent, window, cx| {
                    // Enter adds a line; Ctrl+Enter saves.
                    if matches!(
                        ev,
                        InputEvent::PressEnter {
                            secondary: true,
                            ..
                        }
                    ) {
                        this.save(window, cx);
                    }
                },
            ),
        ];
        // The listed repositories: the known ones, then the members the session has never heard of.
        let mut repos: Vec<(PathBuf, String, bool)> = seed
            .known
            .iter()
            .map(|(p, n)| (p.clone(), n.clone(), contains(&seed.members, p)))
            .collect();
        for p in &seed.members {
            if !repos
                .iter()
                .any(|(q, _, _)| gitpoulpi_session::same_repo_path(q, p))
            {
                repos.push((p.clone(), super::data::label(p), true));
            }
        }
        Self {
            color: seed.color.clone().filter(|c| c != "accent"),
            profile: seed.profile.clone(),
            seed,
            name,
            description,
            repos,
            ai,
            ai_scope: String::new(),
            ai_mode,
            ai_text,
            error: None,
            on_save: Some(on_save),
            _subs: subs,
        }
    }

    pub fn set_name(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.name
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
    }

    pub fn set_description(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.description
            .update(cx, |a, cx| a.set_value(text.to_string(), window, cx));
    }

    pub fn set_color(&mut self, color: Option<&str>, cx: &mut Context<Self>) {
        self.color = color.filter(|c| *c != "accent").map(str::to_string);
        cx.notify();
    }

    pub fn set_profile(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        self.profile = id.map(str::to_string);
        cx.notify();
    }

    /// Checks or unchecks the listed repository `path`.
    pub fn set_member(&mut self, path: &std::path::Path, on: bool, cx: &mut Context<Self>) {
        if let Some(r) = self
            .repos
            .iter_mut()
            .find(|(p, _, _)| gitpoulpi_session::same_repo_path(p, path))
        {
            r.2 = on;
            cx.notify();
        }
    }

    /// Lists `path` (a folder just added) and checks it.
    pub fn add_member(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        match self
            .repos
            .iter_mut()
            .find(|(p, _, _)| gitpoulpi_session::same_repo_path(p, &path))
        {
            Some(r) => r.2 = true,
            None => {
                let name = super::data::label(&path);
                self.repos.push((path, name, true));
            }
        }
        cx.notify();
    }

    /// The checked repositories, in the listed order.
    pub fn members(&self) -> Vec<PathBuf> {
        self.repos
            .iter()
            .filter(|(_, _, on)| *on)
            .map(|(p, _, _)| p.clone())
            .collect()
    }

    // ---- the AI instructions -------------------------------------------------------------------------

    /// Writes the scope on screen (text and way of combining) back into the set.
    fn ai_commit(&mut self, cx: &App) {
        let text = self.ai_text.read(cx).value().to_string();
        let mode = self.ai_mode;
        let scope = self.ai_scope.clone();
        if let Some(ai) = self.ai.as_mut() {
            let entry = RepoAiInstructions { text, mode };
            if scope.is_empty() {
                ai.general = entry;
            } else {
                ai.actions.insert(scope, entry);
            }
        }
    }

    /// Shows the instructions of `scope` (`""`: every action).
    pub fn set_ai_scope(&mut self, scope: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai.is_none() {
            return;
        }
        self.ai_commit(cx);
        self.ai_scope = scope.to_string();
        let entry = self
            .ai
            .as_ref()
            .map(|a| {
                if scope.is_empty() {
                    a.general.clone()
                } else {
                    a.actions.get(scope).cloned().unwrap_or_default()
                }
            })
            .unwrap_or_default();
        self.ai_mode = entry.mode;
        self.ai_text
            .update(cx, |t, cx| t.set_value(entry.text, window, cx));
        cx.notify();
    }

    pub fn set_ai_mode(&mut self, mode: RepoInstructionsMode, cx: &mut Context<Self>) {
        self.ai_mode = mode;
        cx.notify();
    }

    pub fn set_ai_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.ai_text
            .update(cx, |t, cx| t.set_value(text.to_string(), window, cx));
    }

    /// The scope on screen: `""` for every action, else an action key.
    pub fn ai_scope(&self) -> &str {
        &self.ai_scope
    }

    /// Whether the form shows the AI instructions (AI is on).
    pub fn has_ai(&self) -> bool {
        self.ai.is_some()
    }

    /// How many instruction texts the form holds, the scope on screen included.
    pub fn ai_sets(&mut self, cx: &App) -> usize {
        self.ai_commit(cx);
        self.ai.as_ref().map_or(0, |a| {
            usize::from(!a.general.text.trim().is_empty())
                + a.actions
                    .values()
                    .filter(|e| !e.text.trim().is_empty())
                    .count()
        })
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The listed repositories' names, in order (tests).
    pub fn listed(&self) -> Vec<String> {
        self.repos.iter().map(|(_, n, _)| n.clone()).collect()
    }

    /// What the form holds, or why it cannot be saved.
    pub fn draft(&mut self, cx: &App) -> Result<Draft, String> {
        let name = self.name.read(cx).value().trim().to_string();
        if let Some(why) = name_problem(&name, &self.seed.taken_names) {
            return Err(why);
        }
        self.ai_commit(cx);
        Ok(Draft {
            id: self.seed.id.clone(),
            name,
            color: self.color.clone(),
            description: self.description.read(cx).value().trim().to_string(),
            profile: self.profile.clone().filter(|p| !p.is_empty()),
            repos: self.members(),
            ai: self.ai.clone(),
        })
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = match self.draft(cx) {
            Ok(d) => d,
            Err(why) => {
                self.error = Some(why);
                cx.notify();
                return;
            }
        };
        let Some(done) = self.on_save.take() else {
            return;
        };
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| done(draft, window, cx));
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_save = None;
        window.close_dialog(cx);
    }

    /// `Add folder...`: a repository chosen in the folder picker joins the list, checked.
    fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        crate::folder_picker::open(
            window,
            cx,
            crate::folder_picker::Spec::open_repository(),
            "",
            move |chosen, _, cx| match crate::daemon::find_root(&chosen) {
                Some(root) => {
                    let _ = me.update(cx, |this, cx| this.add_member(root, cx));
                }
                None => crate::commands::status::set(
                    cx,
                    gitpoulpi_i18n::msg::repo_dialogs::not_a_repo(chosen.display()),
                ),
            },
        );
    }
}

fn contains(list: &[PathBuf], path: &std::path::Path) -> bool {
    list.iter()
        .any(|p| gitpoulpi_session::same_repo_path(p, path))
}

impl Focusable for WsForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.read(cx).focus_handle(cx)
    }
}

impl Render for WsForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let label = |text: SharedString| div().text_xs().text_color(skin.muted).child(text);

        let colors = h_flex()
            .gap_3()
            .flex_wrap()
            .children(COLORS.iter().map(|(key, name)| {
                let me = me.clone();
                let key: &'static str = key;
                let on = self.color.as_deref().unwrap_or("accent") == key;
                Radio::new((
                    "ws-color",
                    COLORS.iter().position(|(k, _)| *k == key).unwrap_or(0),
                ))
                .label(name.get())
                .checked(on)
                .on_click(move |_, _, cx| {
                    let _ = me.update(cx, |this, cx| this.set_color(Some(key), cx));
                })
            }));

        let mut profiles = vec![(String::new(), m::PROFILE_NONE.get().to_string())];
        profiles.extend(self.seed.profiles.iter().cloned());
        // A profile the config no longer has stays listed, so saving does not drop it silently.
        if let Some(p) = self
            .profile
            .as_ref()
            .filter(|p| !self.seed.profiles.iter().any(|(id, _)| id == *p))
        {
            profiles.push((p.clone(), m::profile_gone(p)));
        }
        let profile_row =
            h_flex()
                .gap_3()
                .flex_wrap()
                .children(profiles.into_iter().enumerate().map(|(ix, (id, name))| {
                    let me = me.clone();
                    let on = self.profile.clone().unwrap_or_default() == id;
                    Radio::new(("ws-profile", ix))
                        .label(name)
                        .checked(on)
                        .on_click(move |_, _, cx| {
                            let id = id.clone();
                            let _ = me.update(cx, |this, cx| {
                                this.set_profile((!id.is_empty()).then_some(id.as_str()), cx)
                            });
                        })
                }));

        let checked = self.repos.iter().filter(|(_, _, on)| *on).count();
        let repo_rows = self
            .repos
            .iter()
            .enumerate()
            .map(|(ix, (path, name, on))| {
                let (me, p) = (me.clone(), path.clone());
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Checkbox::new(("ws-repo", ix))
                            .label(name.clone())
                            .checked(*on)
                            .on_click(move |on, _, cx| {
                                let (on, p) = (*on, p.clone());
                                let _ = me.update(cx, |this, cx| this.set_member(&p, on, cx));
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(path.display().to_string()),
                    )
            })
            .collect::<Vec<_>>();

        let button = |id: &'static str, text: String, primary: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if primary { skin.accent } else { skin.border })
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(text)
        };
        let ai_block = self.ai.is_some().then(|| {
            let sets = self.ai_sets(cx);
            let mut scopes: Vec<(String, String)> =
                vec![(String::new(), ai_m::SCOPE_ALL.get().to_string())];
            scopes.extend(
                ai_actions()
                    .into_iter()
                    .map(|(key, name)| (key.to_string(), name.to_string())),
            );
            let scope_row =
                h_flex()
                    .gap_3()
                    .flex_wrap()
                    .children(scopes.into_iter().enumerate().map(|(ix, (key, name))| {
                        let me = me.clone();
                        let on = self.ai_scope == key;
                        Radio::new(("ws-ai-scope", ix))
                            .label(name)
                            .checked(on)
                            .on_click(move |_, window, cx| {
                                let key = key.clone();
                                let _ =
                                    me.update(cx, |this, cx| this.set_ai_scope(&key, window, cx));
                            })
                    }));
            let mode_row = h_flex().gap_3().flex_wrap().children(
                [
                    (RepoInstructionsMode::Add, ai_m::MODE_ADD.get()),
                    (RepoInstructionsMode::Replace, ai_m::MODE_REPLACE.get()),
                ]
                .into_iter()
                .enumerate()
                .map(|(ix, (mode, name))| {
                    let me = me.clone();
                    Radio::new(("ws-ai-mode", ix))
                        .label(name)
                        .checked(self.ai_mode == mode)
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |this, cx| this.set_ai_mode(mode, cx));
                        })
                }),
            );
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(label(ai_m::FIELD.get().into()))
                        .child(div().flex_1())
                        .child(label(if sets == 0 {
                            ai_m::NONE.get().to_string().into()
                        } else {
                            ai_m::sets(sets as u64).into()
                        })),
                )
                .child(label(ai_m::BOX_HELP.get().into()))
                .child(label(ai_m::SCOPE.get().into()))
                .child(scope_row)
                .child(label(ai_m::MODE.get().into()))
                .child(mode_row)
                .child(Textarea::new(&self.ai_text))
        });
        let (me_ok, me_cancel, me_add) = (me.clone(), me.clone(), me.clone());
        let title = if self.seed.id.is_some() {
            m::DIALOG_TITLE_EDIT.get()
        } else {
            m::DIALOG_TITLE_NEW.get()
        };
        v_flex()
            .key_context("GpForm")
            .on_action(
                cx.listener(|this, _: &crate::form_dialog::Submit, window, cx| {
                    this.save(window, cx)
                }),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(m::FIELD_NAME.get().into()))
                    .child(Input::new(&self.name).cleanable(true)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(m::FIELD_DESCRIPTION.get().into()))
                    .child(Textarea::new(&self.description)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(m::FIELD_COLOR.get().into()))
                    .child(colors),
            )
            .when(
                !self.seed.profiles.is_empty() || self.profile.is_some(),
                |d| {
                    d.child(
                        v_flex()
                            .gap_1()
                            .child(label(m::FIELD_PROFILE.get().into()))
                            .child(profile_row),
                    )
                },
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(label(m::FIELD_REPOSITORIES.get().into()))
                            .child(div().flex_1())
                            .child(label(m::selected_count(checked as u64).into()))
                            .child(
                                button("ws-add-folder", m::BROWSE_ADD.get().to_string(), false)
                                    .on_click(move |_, window, cx| {
                                        let _ = me_add
                                            .update(cx, |this, cx| this.add_folder(window, cx));
                                    }),
                            ),
                    )
                    .child(if repo_rows.is_empty() {
                        div()
                            .text_sm()
                            .text_color(skin.muted)
                            .child(m::REPOS_EMPTY.get())
                            .into_any_element()
                    } else {
                        v_flex()
                            .id("ws-repos")
                            .max_h(zpx(220.0))
                            .overflow_y_scroll()
                            .gap_1()
                            .children(repo_rows)
                            .into_any_element()
                    }),
            )
            .when_some(ai_block, |d, block| d.child(block))
            .when_some(self.error.clone(), |d, why| {
                d.child(
                    div()
                        .id("ws-form-error")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(why),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        button(
                            "ws-form-cancel",
                            gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
                            false,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = me_cancel.update(cx, |this, cx| this.cancel(window, cx));
                        }),
                    )
                    .child(
                        button("ws-form-save", m::BTN_SAVE.get().to_string(), true).on_click(
                            move |_, window, cx| {
                                let _ = me_ok.update(cx, |this, cx| this.save(window, cx));
                            },
                        ),
                    ),
            )
    }
}

/// Opens the form. `on_save` runs with the draft once the dialog is gone.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    seed: Seed,
    on_save: impl FnOnce(Draft, &mut Window, &mut App) + 'static,
) -> Entity<WsForm> {
    let on_save: Saved = Box::new(on_save);
    let view = cx.new(|cx| WsForm::new(seed, on_save, window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(520.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// The open form, if any.
pub fn current(cx: &App) -> Option<Entity<WsForm>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}
