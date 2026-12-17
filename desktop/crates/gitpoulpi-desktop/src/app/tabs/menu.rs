//! The repository menu: the rows a tab (right-click, or `Ctrl+T`) and a Home row (`...` button, menu
//! key) get. The terminal UI's own list and order (`repo_menu.rs`), one vocabulary
//! ([`RepoMenuAction`]) for both, and the small view that shows them.
//!
//! Rows the desktop cannot run yet (SSH and credentials, sparse checkout) stay listed, dimmed with the
//! reason. Keyboard: Up / Down move, Enter or Right runs (or opens a submenu beside the menu, as the pointer
//! resting on its row does: `menu::cascade`), Left or Escape closes the submenu, Escape on the menu closes
//! it; a click outside closes.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::repo_menu::RepoMenuAction;
use gitpoulpi_i18n::msg::menu_repo as m;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::menu::cascade::{self, Cascade, Cascading};
use crate::theme::Skin;

/// One row of the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRow {
    pub label: String,
    pub key: Option<String>,
    /// Why the row cannot run now.
    pub disabled: Option<String>,
    pub act: Option<RepoMenuAction>,
    /// A submenu's rows (`act` is `None`).
    pub sub: Vec<MenuRow>,
    pub separator: bool,
}

impl MenuRow {
    fn blank() -> Self {
        Self {
            label: String::new(),
            key: None,
            disabled: None,
            act: None,
            sub: Vec::new(),
            separator: false,
        }
    }

    pub fn act(label: impl Into<String>, act: RepoMenuAction) -> Self {
        Self {
            label: label.into(),
            act: Some(act),
            ..Self::blank()
        }
    }

    pub fn separator() -> Self {
        Self {
            separator: true,
            ..Self::blank()
        }
    }

    pub fn submenu(label: impl Into<String>, sub: Vec<MenuRow>) -> Self {
        Self {
            label: label.into(),
            sub,
            ..Self::blank()
        }
    }

    pub fn keyed(mut self, action: Action) -> Self {
        let shown = gitpoulpi_app::keymap::current().shown(action);
        self.key = (!shown.is_empty()).then_some(shown);
        self
    }

    /// Neither a rule nor a grayed row (the terminal UI's `Entry::is_selectable`).
    fn selectable(&self) -> bool {
        !self.separator && self.disabled.is_none()
    }
}

/// What the rows depend on.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuCtx {
    /// Opened from the tab bar (else from a Home row).
    pub from_tab_bar: bool,
    /// The repository's tab index, when it is open.
    pub tab: Option<usize>,
    pub tab_count: usize,
    pub favorite: bool,
    /// The repository is in the recent list.
    pub recent: bool,
    /// A workspace is active: `Some(true)` when the repository is in it (the membership rows).
    pub workspace: Option<bool>,
}

/// The rows of a repository's menu, in the terminal UI's order. `open_in` are the "Open in" entries
/// (`ui.open_in`), the submenu is left out when there are none.
pub fn repo_menu_rows(ctx: MenuCtx, open_in: &[String]) -> Vec<MenuRow> {
    use RepoMenuAction as A;
    let mut rows = Vec::new();
    if ctx.from_tab_bar {
        rows.push(MenuRow::act(m::NEW_TAB.get(), A::NewTab).keyed(Action::GlobalNewTab));
        rows.push(MenuRow::separator());
    } else {
        rows.push(MenuRow::act(
            if ctx.tab.is_some() {
                m::SWITCH_TO_TAB.get()
            } else {
                m::OPEN.get()
            },
            A::Open,
        ));
        rows.push(MenuRow::separator());
    }
    if let Some(tab) = ctx.tab {
        rows.push(MenuRow::act(m::CLOSE_TAB.get(), A::Close).keyed(Action::GlobalCloseTab));
        if ctx.tab_count > 1 {
            rows.push(MenuRow::act(m::CLOSE_OTHERS.get(), A::CloseOthers));
        }
        if tab + 1 < ctx.tab_count {
            rows.push(MenuRow::act(m::CLOSE_RIGHT.get(), A::CloseToTheRight));
        }
        rows.push(MenuRow::separator());
    }
    rows.push(MenuRow::act(
        if ctx.favorite {
            m::REMOVE_FAVORITE.get()
        } else {
            m::ADD_FAVORITE.get()
        },
        A::ToggleFavorite,
    ));
    if ctx.recent && !ctx.from_tab_bar {
        rows.push(MenuRow::act(m::REMOVE_RECENT.get(), A::RemoveFromRecent));
    }
    if !ctx.from_tab_bar {
        rows.push(MenuRow::act(m::REMOVE_LIST.get(), A::RemoveFromList));
    }
    match ctx.workspace {
        Some(false) => rows.push(MenuRow::act(
            gitpoulpi_i18n::msg::workspaces::MENU_ADD_TO.get(),
            A::AddToWorkspace,
        )),
        Some(true) => rows.push(MenuRow::act(
            gitpoulpi_i18n::msg::workspaces::MENU_REMOVE_FROM.get(),
            A::RemoveFromWorkspace,
        )),
        None => {}
    }
    rows.push(MenuRow::separator());
    rows.push(MenuRow::act(m::COPY_PATH.get(), A::CopyPath));
    if !open_in.is_empty() {
        rows.push(MenuRow::submenu(
            gitpoulpi_i18n::msg::open_in_bar::BUTTON.get(),
            open_in
                .iter()
                .enumerate()
                .map(|(i, label)| MenuRow::act(label.clone(), A::OpenIn(i)))
                .collect(),
        ));
    }
    rows.push(MenuRow::separator());
    rows.push(MenuRow::act(
        gitpoulpi_i18n::msg::repo_auth::MENU_ROW.get(),
        A::SshKey,
    ));
    rows.push(MenuRow::act(
        gitpoulpi_i18n::msg::sparse::MENU.get(),
        A::Sparse,
    ));
    rows
}

/// The `+` menu of the tab bar (and `Tab: New...`): what a click on the `+` offers, as the terminal UI's
/// `new_menu_entries`: New tab, then the Radar and Workspaces tabs while they are closed.
pub fn new_menu_rows(radar_closed: bool, workspaces_closed: bool) -> Vec<MenuRow> {
    use RepoMenuAction as A;
    let mut rows = vec![
        MenuRow::act(gitpoulpi_i18n::msg::tab_bar::PLUS_NEW_TAB.get(), A::NewTab)
            .keyed(Action::GlobalNewTab),
    ];
    if radar_closed {
        rows.push(
            MenuRow::act(gitpoulpi_i18n::msg::tab_bar::PLUS_RADAR.get(), A::OpenRadar)
                .keyed(Action::GlobalRadar),
        );
    }
    if workspaces_closed {
        rows.push(
            MenuRow::act(
                gitpoulpi_i18n::msg::workspaces::PAGE_WORKSPACES.get(),
                A::OpenWorkspaces,
            )
            .keyed(Action::GlobalWorkspaces),
        );
    }
    rows
}

/// What the menu tells its owner.
pub enum PopEvent {
    /// Run the action on the menu's repository, and close.
    Run(RepoMenuAction, std::path::PathBuf),
    /// A row that cannot run was chosen: say why (the menu stays open).
    Refused(String),
    Close,
}

impl EventEmitter<PopEvent> for PopMenu {}

pub struct PopMenu {
    pub path: std::path::PathBuf,
    /// The rows of each open level: the menu, then each submenu opened beside the one before. The keyboard
    /// acts on the last.
    levels: Vec<Vec<MenuRow>>,
    selected: Vec<usize>,
    /// Where the levels and rows were drawn, and what the pointer resting on a row will do.
    cascade: Cascade,
    pub position: Point<Pixels>,
    focus: FocusHandle,
    /// The line over the rows: the repository's name (the terminal UI's menu frame title).
    title: Option<String>,
}

impl PopMenu {
    pub fn new(
        path: std::path::PathBuf,
        rows: Vec<MenuRow>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = rows.iter().position(MenuRow::selectable).unwrap_or(0);
        Self {
            path,
            levels: vec![rows],
            selected: vec![first],
            cascade: Cascade::default(),
            position,
            focus: cx.focus_handle(),
            title: None,
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The rows of the deepest level open (the one the keyboard acts on).
    pub fn rows(&self) -> &[MenuRow] {
        self.levels.last().map(Vec::as_slice).unwrap_or(&[])
    }

    /// The rows of level `depth` (0: the menu itself).
    pub fn rows_at(&self, depth: usize) -> &[MenuRow] {
        self.levels.get(depth).map(Vec::as_slice).unwrap_or(&[])
    }

    /// How many levels are open: 1, and one more per submenu open beside it.
    pub fn depth(&self) -> usize {
        self.levels.len()
    }

    /// The lit row of level `depth`: the cursor on the deepest level, the row whose submenu is open above.
    pub fn selected_at(&self, depth: usize) -> Option<usize> {
        self.selected.get(depth).copied()
    }

    pub fn labels(&self) -> Vec<String> {
        self.rows().iter().map(|r| r.label.clone()).collect()
    }

    pub fn selected(&self) -> usize {
        self.selected.last().copied().unwrap_or(0)
    }

    pub fn move_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        let rows = self.rows();
        let Some(at) = crate::menu::look::step(rows.len(), self.selected(), delta, false, |i| {
            rows[i].selectable()
        }) else {
            return;
        };
        if let Some(s) = self.selected.last_mut() {
            *s = at;
        }
        cx.notify();
    }

    /// The caption over the menu: the repository's name (a submenu opens beside its parent, so the path
    /// into it is on screen).
    pub fn caption(&self) -> Option<String> {
        self.title.clone()
    }

    /// Enter, Right or a click on the `ix`th row of the deepest level.
    pub fn activate(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.activate_at(self.levels.len() - 1, ix, cx);
    }

    /// A click on the `ix`th row of level `depth`: a submenu opens beside it at once, a row runs.
    pub fn activate_at(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows_at(depth).get(ix).cloned() else {
            return;
        };
        if let Some(s) = self.selected.get_mut(depth) {
            *s = ix;
        }
        cx.notify();
        if row.separator {
            return;
        }
        if !row.sub.is_empty() {
            return self.open_at(depth, ix, cx);
        }
        match (row.disabled, row.act) {
            (Some(why), _) => cx.emit(PopEvent::Refused(format!(
                "{} - {}",
                row.label,
                why.to_lowercase()
            ))),
            (None, Some(act)) => cx.emit(PopEvent::Run(act, self.path.clone())),
            _ => {}
        }
    }

    /// Opens the submenu of row `ix` of level `depth` beside it (whatever was open under `depth` closes);
    /// the cursor goes to its first row.
    fn open_at(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let Some(sub) = self
            .rows_at(depth)
            .get(ix)
            .map(|r| r.sub.clone())
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        self.truncate_to(depth);
        if let Some(s) = self.selected.get_mut(depth) {
            *s = ix;
        }
        let first = sub.iter().position(MenuRow::selectable).unwrap_or(0);
        self.levels.push(sub);
        self.selected.push(first);
        cx.notify();
    }

    /// Keeps the levels up to `depth`.
    fn truncate_to(&mut self, depth: usize) {
        self.levels.truncate(depth + 1);
        self.selected.truncate(depth + 1);
        self.cascade.forget_below(depth);
    }

    /// Left or Escape: the deepest submenu closes; `false` on the first level.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.levels.len() > 1 {
            self.truncate_to(self.levels.len() - 2);
            cx.notify();
            true
        } else {
            false
        }
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(PopEvent::Close);
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        match ks.key.as_str() {
            "up" => self.move_by(-1, cx),
            "down" => self.move_by(1, cx),
            "enter" | "right" => self.activate(self.selected(), cx),
            "left" => {
                self.back(cx);
            }
            "escape" if !self.back(cx) => self.close(cx),
            _ => {}
        }
        cx.stop_propagation();
    }
}

impl Cascading for PopMenu {
    fn cascade(&mut self) -> &mut Cascade {
        &mut self.cascade
    }

    fn levels_open(&self) -> usize {
        self.levels.len()
    }

    fn opened_from(&self, depth: usize) -> Option<usize> {
        (self.levels.len() > depth + 1)
            .then(|| self.selected_at(depth))
            .flatten()
    }

    fn is_submenu(&self, depth: usize, ix: usize) -> bool {
        self.rows_at(depth)
            .get(ix)
            .is_some_and(|r| !r.sub.is_empty())
    }

    fn open_submenu(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        self.open_at(depth, ix, cx);
    }

    fn close_below(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.truncate_to(depth);
        cx.notify();
    }
}

impl Focusable for PopMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PopMenu {
    /// The rows of level `depth`, drawn.
    fn level_rows(&self, depth: usize, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        let selected = self.selected_at(depth);
        self.rows_at(depth)
            .iter()
            .enumerate()
            .map(|(ix, r)| {
                if r.separator {
                    return div()
                        .h(zpx(1.0))
                        .my(zpx(3.0))
                        .bg(skin.border)
                        .into_any_element();
                }
                let color = if r.disabled.is_some() {
                    skin.muted
                } else {
                    skin.text
                };
                let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
                let live = r.disabled.is_none();
                h_flex()
                    .id(("pop-menu-row", depth * 10_000 + ix))
                    .debug_selector(move || match depth {
                        0 => format!("pop-menu-row-{ix}"),
                        d => format!("pop-menu-row-{d}-{ix}"),
                    })
                    .relative()
                    .child(self.cascade.row_probe(depth, ix))
                    .h(zpx(26.0))
                    .px_3()
                    .gap_3()
                    .items_center()
                    .text_color(color)
                    // A grayed row is never lit (the terminal UI's rule).
                    .when(live, |d| d.hover(move |d| d.bg(hover)))
                    .when(selected == Some(ix) && live, |d| d.bg(sel))
                    .child(div().flex_1().truncate().child(SharedString::from(
                        crate::menu::look::disabled_label(&r.label, r.disabled.as_deref()),
                    )))
                    .when_some(r.key.clone(), |d, k| {
                        d.child(div().flex_none().text_xs().text_color(muted).child(k))
                    })
                    .when(!r.sub.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(muted)
                                .child(crate::menu::look::SUBMENU_MARK),
                        )
                    })
                    .on_mouse_move(cx.listener(
                        move |this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                            cascade::row_moved(this, depth, ix, ev.position, cx)
                        },
                    ))
                    .on_hover(cx.listener(move |this, on: &bool, _, _| {
                        if !*on {
                            cascade::row_left(this, depth, ix)
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.activate_at(depth, ix, cx)))
                    .into_any_element()
            })
            .collect()
    }

    /// The frame of a level: border, fill, shadow.
    fn frame(skin: &Skin) -> gpui_kit::Div {
        v_flex()
            .min_w(zpx(240.0))
            .max_w(zpx(420.0))
            .py(zpx(4.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(4.0))
            .shadow_md()
            .text_sm()
    }

    /// The submenus open, each beside the row it came from.
    fn submenus(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        (1..self.levels.len())
            .filter_map(|depth| {
                let from = self.selected_at(depth - 1)?;
                let anchor = self.cascade.anchor_of(depth - 1, from)?;
                let panel = Self::frame(&skin)
                    .id(("pop-menu-sub", depth))
                    .debug_selector(move || format!("pop-menu-sub-{depth}"))
                    .occlude()
                    .relative()
                    .child(self.cascade.panel_probe(depth))
                    .on_mouse_move(
                        cx.listener(move |this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                            cascade::panel_moved(this, depth, ev.position)
                        }),
                    )
                    .children(self.level_rows(depth, cx));
                Some(cascade::beside(anchor, 8 + depth, panel))
            })
            .collect()
    }
}

impl Render for PopMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let rows = self.level_rows(0, cx);
        let submenus = self.submenus(cx);
        Self::frame(&skin)
            .id("pop-menu")
            .debug_selector(|| "pop-menu".to_string())
            .key_context("GpMenu")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            // A press on a submenu is not a click outside.
            .on_mouse_down_out(cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                if !this.cascade.contains(ev.position) {
                    this.close(cx)
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                cascade::panel_moved(this, 0, ev.position)
            }))
            .relative()
            .child(self.cascade.panel_probe(0))
            .when_some(self.caption(), |d, title| {
                d.child(
                    crate::menu::look::caption(title, &skin)
                        .id("pop-menu-title")
                        .debug_selector(|| "pop-menu-title".to_string()),
                )
            })
            .children(rows)
            .children(submenus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(rows: &[MenuRow]) -> Vec<&str> {
        rows.iter()
            .filter(|r| !r.separator)
            .map(|r| r.label.as_str())
            .collect()
    }

    /// The SSH key and Sparse checkout rows of the terminal UI's menu run: none of the rows is dimmed.
    #[test]
    fn the_ssh_key_and_sparse_rows_are_live() {
        let rows = repo_menu_rows(
            MenuCtx {
                from_tab_bar: true,
                tab: Some(0),
                tab_count: 1,
                ..MenuCtx::default()
            },
            &[],
        );
        for wanted in [
            gitpoulpi_i18n::msg::repo_auth::MENU_ROW.get(),
            gitpoulpi_i18n::msg::sparse::MENU.get(),
        ] {
            let row = rows.iter().find(|r| r.label == wanted).expect(wanted);
            assert!(row.disabled.is_none(), "{wanted}");
        }
        assert!(
            rows.iter().all(|r| r.disabled.is_none()),
            "nothing is dimmed here"
        );
    }

    #[test]
    fn a_tab_menu_has_the_terminal_uis_rows_in_its_order() {
        let rows = repo_menu_rows(
            MenuCtx {
                from_tab_bar: true,
                tab: Some(0),
                tab_count: 3,
                ..MenuCtx::default()
            },
            &["Terminal".into()],
        );
        let l = labels(&rows);
        // New tab, a rule, the close group, a rule, the favorite, a rule, Copy path and Open in, a rule, the
        // SSH and sparse rows: the terminal UI's tab menu, without the `+` menu's Radar and Workspaces rows.
        assert_eq!(l[0], m::NEW_TAB.get());
        assert_eq!(l[1], m::CLOSE_TAB.get());
        assert_eq!(l[2], m::CLOSE_OTHERS.get());
        assert_eq!(l[3], m::CLOSE_RIGHT.get());
        assert_eq!(l[4], m::ADD_FAVORITE.get());
        assert_eq!(l[5], m::COPY_PATH.get());
        let rules: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.separator)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            rules,
            [1, 5, 7, 10],
            "the rules after New tab, the closes, the favorite, Open in"
        );
        assert!(l.contains(&gitpoulpi_i18n::msg::open_in_bar::BUTTON.get()));
        // The last tab has nothing to its right; a lone tab has no others.
        let last = repo_menu_rows(
            MenuCtx {
                from_tab_bar: true,
                tab: Some(2),
                tab_count: 3,
                favorite: true,
                ..MenuCtx::default()
            },
            &[],
        );
        let l = labels(&last);
        assert!(!l.contains(&m::CLOSE_RIGHT.get()));
        assert!(l.contains(&m::REMOVE_FAVORITE.get()));
        let lone = repo_menu_rows(
            MenuCtx {
                from_tab_bar: true,
                tab: Some(0),
                tab_count: 1,
                ..MenuCtx::default()
            },
            &[],
        );
        assert!(!labels(&lone).contains(&m::CLOSE_OTHERS.get()));
    }

    #[test]
    fn membership_rows_show_only_in_a_workspace_and_the_plus_menu_offers_closed_tabs() {
        let labels_of = |ctx: MenuCtx| {
            repo_menu_rows(
                MenuCtx {
                    from_tab_bar: true,
                    tab: Some(0),
                    tab_count: 1,
                    ..ctx
                },
                &[],
            )
            .into_iter()
            .map(|r| r.label)
            .collect::<Vec<_>>()
        };
        let add = gitpoulpi_i18n::msg::workspaces::MENU_ADD_TO
            .get()
            .to_string();
        let remove = gitpoulpi_i18n::msg::workspaces::MENU_REMOVE_FROM
            .get()
            .to_string();
        let none = labels_of(MenuCtx::default());
        assert!(!none.contains(&add) && !none.contains(&remove));
        let out = labels_of(MenuCtx {
            workspace: Some(false),
            ..MenuCtx::default()
        });
        assert!(out.contains(&add) && !out.contains(&remove));
        let inside = labels_of(MenuCtx {
            workspace: Some(true),
            ..MenuCtx::default()
        });
        assert!(inside.contains(&remove) && !inside.contains(&add));
        // The `+` menu: New tab always, the Radar and Workspaces rows while those tabs are closed.
        assert_eq!(labels(&new_menu_rows(false, false)).len(), 1);
        assert_eq!(labels(&new_menu_rows(true, true)).len(), 3);
    }

    #[test]
    fn a_home_row_menu_opens_or_switches_and_can_forget_the_repository() {
        let open = repo_menu_rows(
            MenuCtx {
                tab: Some(1),
                tab_count: 2,
                recent: true,
                ..MenuCtx::default()
            },
            &[],
        );
        assert_eq!(labels(&open)[0], m::SWITCH_TO_TAB.get());
        assert!(labels(&open).contains(&m::REMOVE_RECENT.get()));
        assert!(labels(&open).contains(&m::REMOVE_LIST.get()));
        let closed = repo_menu_rows(MenuCtx::default(), &[]);
        assert_eq!(labels(&closed)[0], m::OPEN.get());
        assert!(!labels(&closed).contains(&m::CLOSE_TAB.get()));
    }
}
