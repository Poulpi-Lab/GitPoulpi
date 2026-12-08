//! The New / Edit workspace form, a dialog: a name, a description, a colour, a default profile, the
//! repositories the workspace groups (the ones the session knows, checked or not, and `Add folder...`)
//! and, while AI is on, the AI instructions of the workspace. The terminal UI's `workspace_ui::dialog` over
//! the toolkit's fields; the draft is the shared `gitpoulpi_link::workspace_task::Draft`.
//!
//! The terminal UI's layout: the labels in a column on the left, Name, Color, Description and Profile one
//! row each (the colour and the profile are comboboxes), the repositories under them, the key line and the
//! buttons at the bottom.
//!
//! Keyboard: Tab moves between the fields, Enter in the name (or `Ctrl+S`) saves, `Ctrl+B` adds a folder,
//! Escape and the close control cancel; the AI scope and its way of combining are radio groups, the
//! repositories check boxes. The AI text is one text area switched between "every action" and each action
//! by the scope group; empty text means nothing there.

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::Movable as _;
use crate::zoom::zpx;
use gitpoulpi_config::WorkspaceAi;
use gitpoulpi_i18n::msg::workspace_ai as ai_m;
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_link::workspace_task::Draft;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    select::{Select, SelectEvent, SelectItem, SelectState},
    v_flex, IndexPath, WindowExt as _,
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

/// One entry of the Color or the Profile combobox: the stored value (empty for "none") and its label.
#[derive(Clone)]
pub struct Choice {
    value: String,
    title: SharedString,
}

impl SelectItem for Choice {
    type Value = String;
    fn title(&self) -> SharedString {
        self.title.clone()
    }
    fn value(&self) -> &String {
        &self.value
    }
}

/// The two comboboxes' entries and the one in force.
fn color_choices(current: Option<&str>) -> (Vec<Choice>, usize) {
    let rows: Vec<Choice> = COLORS
        .iter()
        .map(|(key, name)| Choice {
            value: key.to_string(),
            title: name.get().into(),
        })
        .collect();
    let at = rows
        .iter()
        .position(|c| c.value == current.unwrap_or("accent"))
        .unwrap_or(0);
    (rows, at)
}

fn profile_choices(seed: &Seed) -> (Vec<Choice>, usize) {
    let mut rows = vec![Choice {
        value: String::new(),
        title: m::PROFILE_NONE.get().into(),
    }];
    rows.extend(seed.profiles.iter().map(|(id, name)| Choice {
        value: id.clone(),
        title: name.clone().into(),
    }));
    // A profile the config no longer has stays listed, so saving does not drop it silently.
    if let Some(p) = seed
        .profile
        .as_ref()
        .filter(|p| !seed.profiles.iter().any(|(id, _)| id == *p))
    {
        rows.push(Choice {
            value: p.clone(),
            title: m::profile_gone(p).into(),
        });
    }
    let current = seed.profile.clone().unwrap_or_default();
    let at = rows.iter().position(|c| c.value == current).unwrap_or(0);
    (rows, at)
}

struct Open(WeakEntity<WsForm>);
impl Global for Open {}

pub struct WsForm {
    seed: Seed,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    color: Option<String>,
    profile: Option<String>,
    color_box: Entity<SelectState<Vec<Choice>>>,
    profile_box: Entity<SelectState<Vec<Choice>>>,
    /// Every listed repository, with whether it is checked.
    repos: Vec<(PathBuf, String, bool)>,
    /// The AI instructions as edited so far: the "Edit..." popup writes its set back when it is applied.
    ai: Option<WorkspaceAi>,
    error: Option<String>,
    on_save: Option<Saved>,
    _subs: Vec<Subscription>,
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
                // One line, as the terminal UI's field; it grows while the text wraps.
                let mut s = TextareaState::new(window, cx)
                    .auto_grow(1, 5)
                    .placeholder(hint);
                s.set_value(value, window, cx);
                s
            })
        };
        let ai = seed.ai.clone();
        let color_box = {
            let (rows, at) = color_choices(seed.color.as_deref());
            cx.new(|cx| SelectState::new(rows, Some(IndexPath::new(at)), window, cx))
        };
        let profile_box = {
            let (rows, at) = profile_choices(&seed);
            cx.new(|cx| SelectState::new(rows, Some(IndexPath::new(at)), window, cx))
        };
        let subs = vec![
            cx.subscribe_in(
                &color_box,
                window,
                |this: &mut WsForm, _, ev: &SelectEvent<Vec<Choice>>, _, cx| {
                    let SelectEvent::Confirm(Some(value)) = ev else {
                        return;
                    };
                    this.color = Some(value.clone()).filter(|c| c != "accent");
                    cx.notify();
                },
            ),
            cx.subscribe_in(
                &profile_box,
                window,
                |this: &mut WsForm, _, ev: &SelectEvent<Vec<Choice>>, _, cx| {
                    let SelectEvent::Confirm(value) = ev;
                    this.profile = value.clone().filter(|p| !p.is_empty());
                    cx.notify();
                },
            ),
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
            color_box,
            profile_box,
            seed,
            name,
            description,
            repos,
            ai,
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

    /// The colour in force: what the Color combobox shows.
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// The profile in force: what the Profile combobox shows.
    pub fn profile(&self) -> Option<&str> {
        self.profile.as_deref()
    }

    /// The key line under the form, as the terminal UI's (`Tab next · Space toggle · Enter save · Ctrl+B
    /// browse`).
    pub fn hint_pairs() -> Vec<(String, String)> {
        use gitpoulpi_i18n::msg::dialog as d;
        let km = gitpoulpi_app::keymap::current();
        vec![
            ("Tab".to_string(), d::HINT_NEXT.get().to_string()),
            ("Space".to_string(), d::HINT_TOGGLE.get().to_string()),
            ("Enter".to_string(), m::HINT_SAVE.get().to_string()),
            (
                km.shown(gitpoulpi_app::keymap::Action::DialogBrowse)
                    .to_string(),
                d::HINT_BROWSE.get().to_string(),
            ),
        ]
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

    /// Whether the form shows the AI instructions (AI is on).
    pub fn has_ai(&self) -> bool {
        self.ai.is_some()
    }

    /// How many instruction texts the form holds (the row's summary).
    pub fn ai_sets(&self) -> usize {
        self.ai.as_ref().map_or(0, |a| {
            usize::from(!a.general.text.trim().is_empty())
                + a.actions
                    .values()
                    .filter(|e| !e.text.trim().is_empty())
                    .count()
        })
    }

    /// The row's "Edit..." button: the popup with the scope and mode lists and the instructions text (the
    /// terminal UI's `workspace_ui::ai_box`).
    pub fn edit_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ai) = self.ai.clone() else {
            return;
        };
        let me = cx.weak_entity();
        super::ai_box::open(ai, window, cx, move |ai, _, cx| {
            let _ = me.update(cx, |this, cx| {
                this.ai = Some(ai);
                cx.notify();
            });
        });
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The comboboxes show the colour and the profile in force (a choice made by a command too).
        let color = self.color.clone().unwrap_or_else(|| "accent".to_string());
        if self.color_box.read(cx).selected_value() != Some(&color) {
            self.color_box
                .update(cx, |s, cx| s.set_selected_value(&color, window, cx));
        }
        let profile = self.profile.clone().unwrap_or_default();
        if self.profile_box.read(cx).selected_value() != Some(&profile) {
            self.profile_box
                .update(cx, |s, cx| s.set_selected_value(&profile, window, cx));
        }
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let label = |text: SharedString| div().text_xs().text_color(skin.muted).child(text);

        // The terminal UI's label column: as wide as the longest label.
        let label_w = zpx(110.0);
        let row = |id: &'static str, name: &'static str, field: gpui_kit::AnyElement| {
            h_flex()
                .debug_selector(move || id.to_string())
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_none()
                        .w(label_w)
                        .text_sm()
                        .text_color(skin.muted)
                        .child(name),
                )
                .child(div().flex_1().min_w_0().child(field))
        };
        let combo_w = zpx(240.0);
        let color_field = div()
            .debug_selector(|| "ws-color-field".to_string())
            .w(combo_w)
            .child(Select::new(&self.color_box).id("ws-color-box"))
            .nav_spot()
            .into_any_element();
        let profile_field = div()
            .debug_selector(|| "ws-profile-field".to_string())
            .w(combo_w)
            .child(Select::new(&self.profile_box).id("ws-profile-box"))
            .nav_spot()
            .into_any_element();
        let hints = {
            let (accent, muted) = (skin.accent, skin.muted);
            let mut line = h_flex()
                .debug_selector(|| "ws-form-hints".to_string())
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs();
            for (i, (key, what)) in Self::hint_pairs().into_iter().enumerate() {
                let sep = if i == 0 { "" } else { " \u{00b7} " };
                line = line
                    .child(div().text_color(muted).child(sep))
                    .child(div().text_color(accent).child(format!("{key} ")))
                    .child(div().text_color(muted).child(what));
            }
            line
        };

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
                        div()
                            .child(
                                Checkbox::new(("ws-repo", ix))
                                    .label(name.clone())
                                    .checked(*on)
                                    .on_click(move |on, _, cx| {
                                        let (on, p) = (*on, p.clone());
                                        let _ =
                                            me.update(cx, |this, cx| this.set_member(&p, on, cx));
                                    }),
                            )
                            .nav_spot_row("ws-repos"),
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
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .when(primary, |d| crate::theme::primary_button(d, &skin))
                .child(text)
        };
        let ai_block = self.ai.is_some().then(|| {
            let sets = self.ai_sets();
            let me = me.clone();
            // The terminal UI's row, under Profile: the sparkle and the field's name in the names' column,
            // then the Edit... button and how many texts.
            h_flex()
                .debug_selector(|| "ws-row-ai".to_string())
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_none()
                        .w(label_w)
                        .text_sm()
                        .text_color(skin.muted)
                        .child(format!(
                            "{} {}",
                            crate::agent_view::SPARK,
                            ai_m::FIELD.get()
                        )),
                )
                .child(
                    button("ws-ai-edit", ai_m::EDIT.get().to_string(), false).on_click(
                        move |_, window, cx| {
                            let _ = me.update(cx, |this, cx| this.edit_ai(window, cx));
                        },
                    ),
                )
                .child(label(if sets == 0 {
                    ai_m::NONE.get().to_string().into()
                } else {
                    ai_m::sets(sets as u64).into()
                }))
        });
        let (me_ok, me_cancel, me_add) = (me.clone(), me.clone(), me.clone());
        let title = if self.seed.id.is_some() {
            m::DIALOG_TITLE_EDIT.get()
        } else {
            m::DIALOG_TITLE_NEW.get()
        };
        v_flex()
            .key_context("GpForm")
            // `Ctrl+B` adds a folder, the terminal UI's browse key.
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let action = crate::commands::keys::chord_of(&ev.keystroke).and_then(|chord| {
                        gitpoulpi_app::keymap::current()
                            .action_exact(gitpoulpi_app::keymap::Ctx::Dialog, chord)
                    });
                    if action == Some(gitpoulpi_app::keymap::Action::DialogBrowse) {
                        cx.stop_propagation();
                        this.add_folder(window, cx);
                    }
                }),
            )
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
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
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(title),
            )
            // Name, Color, Description, Profile: the terminal UI's rows, in its order.
            .child(row(
                "ws-row-name",
                m::FIELD_NAME.get(),
                div()
                    .child(Input::new(&self.name).cleanable(true))
                    .nav_spot()
                    .into_any_element(),
            ))
            .child(row("ws-row-color", m::FIELD_COLOR.get(), color_field))
            .child(row(
                "ws-row-description",
                m::FIELD_DESCRIPTION.get(),
                div()
                    .child(Textarea::new(&self.description))
                    .nav_spot()
                    .into_any_element(),
            ))
            .child(row("ws-row-profile", m::FIELD_PROFILE.get(), profile_field))
            .when_some(ai_block, |d, block| d.child(block))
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
                                    .nav_spot()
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
                    .items_center()
                    .child(hints)
                    .child(
                        button(
                            "ws-form-cancel",
                            gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
                            false,
                        )
                        .nav_spot()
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
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(720.0))
            // Over the window's centre, as the terminal UI's.
            .centered()
            .p_0()
            .framed(
                crate::movable::Frame::movable("workspace_form").centered(),
                view.clone(),
                window,
                cx,
            )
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
