//! What the Refs sidebar tells the ref commands: the selected row as a [`RefTarget`], a snapshot of the
//! refs, where the row is on screen (a menu opened from the keyboard appears there), and the mouse
//! gestures that end in a command (right click, double click, drag and drop).

use crate::zoom::zpx;
use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_app::refs_tree::RefRowKind;
use gitpoulpi_core::domain::TagWhere;
use gpui_kit::{
    div, Bounds, Context, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString,
    Styled as _, Window,
};

use super::model::{Kind, Row, RowKind, Section};
use super::{RefsEvent, RefsPanel};
use crate::daemon::refs_ops::Snapshot;
use crate::ref_target::{RefTarget, SelectionFacts};
use crate::theme::Skin;

/// A ref picked up with the mouse (the drag payload) and whether it was picked up from a combined Log pill
/// (a branch and its remote-tracking branch at one commit).
#[derive(Clone)]
pub(crate) struct DraggedRef(pub(crate) crate::ref_target::RefTarget, pub(crate) bool);

/// What follows the pointer while a ref is dragged: its name, and where the pointer was in the thing picked
/// up (the toolkit draws the preview from there).
pub(crate) struct DragPreview(pub(crate) String, pub(crate) Point<Pixels>);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        // Just below-right of the pointer, as the terminal UI's ghost label: never over the ref aimed at,
        // whose lit drop highlight must stay in view.
        let lead = crate::zoom::scale(12.0);
        div()
            .pl(self.1.x + gpui_kit::px(lead))
            .pt(self.1.y + gpui_kit::px(lead))
            .child(self.label(&skin))
    }
}

impl DragPreview {
    fn label(&self, skin: &Skin) -> gpui_kit::Div {
        div()
            .px(zpx(8.0))
            .py(zpx(3.0))
            .rounded(zpx(3.0))
            .bg(skin.selection)
            .border_1()
            .border_color(skin.accent)
            .text_sm()
            .text_color(skin.text)
            .child(SharedString::from(self.0.clone()))
    }
}

/// Where the selected row was last drawn, in window coordinates.
pub type RowBounds = Rc<RefCell<Option<Bounds<Pixels>>>>;

/// The command a section header's `+` runs: the REMOTE section adds a remote, WORKTREES opens its menu.
pub fn plus_command(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Remote => Some("refs.add_remote"),
        Kind::Worktrees => Some("palette.create_worktree_menu"),
        _ => None,
    }
}

/// The target a row stands for, `None` for a plain folder.
pub fn target_of(section: &Section, row: &Row) -> Option<RefTarget> {
    match (&row.kind, section.kind) {
        (RowKind::Worktree { .. }, _) => row
            .key
            .strip_prefix("W:")
            .map(|p| RefTarget::Worktree(p.to_string())),
        (RowKind::Submodule(_), _) => row
            .key
            .strip_prefix("M:")
            .map(|p| RefTarget::Submodule(p.to_string())),
        (
            RowKind::Folder {
                path,
                is_remote_root: true,
                ..
            },
            _,
        ) => Some(RefTarget::RemoteNode(path.clone())),
        (RowKind::Ref { full_name, .. }, kind) => {
            kind.ref_kind().map(|k| RefTarget::of_kind(k, full_name))
        }
        (RowKind::Stash { .. }, _) => row
            .key
            .strip_prefix("S:")
            .and_then(|n| n.parse().ok())
            .map(RefTarget::Stash),
        _ => None,
    }
}

impl RefsPanel {
    /// The refs and stashes as the panel shows them.
    pub fn snapshot(&self) -> Snapshot {
        let snap = Snapshot::new(self.refs.clone(), self.stashes.clone());
        if !self.refs.is_empty() {
            snap.with_remotes(self.remotes.clone())
        } else {
            snap
        }
    }

    /// The local branches with extra push targets, by name (the remotes badge of their rows).
    pub fn multi_remote_targets(
        &self,
    ) -> std::collections::HashMap<String, Vec<gitpoulpi_core::domain::RemoteTargetState>> {
        self.refs
            .iter()
            .filter_map(|r| match (&r.kind, &r.multi_remote) {
                (gitpoulpi_core::domain::RefKind::LocalBranch { name }, Some(t)) => {
                    Some((name.clone(), t.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// The remotes as last read.
    pub fn remotes(&self) -> &[gitpoulpi_core::domain::Remote] {
        &self.remotes
    }

    /// The linked and main worktrees as the panel lists them.
    pub fn worktrees(&self) -> &[gitpoulpi_core::domain::Worktree] {
        &self.worktrees
    }

    /// The submodules as the panel lists them.
    pub fn submodules(&self) -> &[gitpoulpi_core::domain::Submodule] {
        &self.submodules
    }

    /// The selected row as a target.
    pub fn selected_target(&self) -> Option<RefTarget> {
        let (section, row) = self.cursor_row()?;
        target_of(&section, &row)
    }

    /// The selection a key acts on: the cursor's row, else the first row of LOCAL, which the terminal
    /// UI's Refs pane has selected before anything was clicked (its `Ctrl+G r` and `Ctrl+G d` act on it).
    pub fn key_target(&self) -> Option<RefTarget> {
        if self.cursor.is_some() {
            return self.selected_target();
        }
        let section = self.section(Kind::Local)?;
        target_of(section, section.rows.first()?)
    }

    /// What is selected, for the palette's availability rules.
    pub fn selection_facts(&self) -> SelectionFacts {
        let mut facts = SelectionFacts {
            has_stash: !self.stashes.is_empty(),
            has_remotes: self.has_remotes,
            has_submodules: !self.submodules.is_empty(),
            soloing: !self.solo.is_empty(),
            hidden_refs: !self.hidden.is_empty(),
            filtered: !self.query().is_empty(),
            ..SelectionFacts::default()
        };
        let Some((_, row)) = self.cursor_row() else {
            return facts;
        };
        if matches!(row.kind, RowKind::Folder { .. }) {
            facts.folder = true;
            return facts;
        }
        match self.selected_target() {
            Some(RefTarget::Local(_)) => facts.local_branch = true,
            Some(RefTarget::Remote(_)) => facts.remote_branch = true,
            Some(RefTarget::Stash(_)) => facts.stash = true,
            // The terminal UI's rule: the main worktree alone offers nothing to open, merge or remove.
            Some(RefTarget::Worktree(_)) => {
                facts.worktree =
                    gitpoulpi_app::refs_sections::linked_worktree_count(&self.worktrees) > 0
            }
            Some(RefTarget::Submodule(_)) => facts.submodule = true,
            Some(RefTarget::Tag(name)) => {
                facts.tag = true;
                let place = self.snapshot().tag_place(&name).place;
                facts.tag_unpushed = place == Some(TagWhere::Local);
                facts.tag_remote_only = place == Some(TagWhere::Remote);
                facts.tag_differs = place == Some(TagWhere::Differs);
            }
            _ => {}
        }
        facts
    }

    /// Whether the ref is hidden from the graph, or soloed.
    pub fn hidden_or_solo(&self, target: &RefTarget) -> (bool, bool) {
        let name = target.name();
        let hidden = match target.kind() {
            Some(RefRowKind::Remote) => {
                gitpoulpi_app::refs_tree::hidden_in_graph(&self.hidden, &name, true)
            }
            Some(_) => gitpoulpi_app::refs_tree::hidden_in_graph(&self.hidden, &name, false),
            None => false,
        };
        (hidden, self.solo.contains(&name))
    }

    /// Where the selected row is on screen, once it has been drawn.
    pub fn selected_row_origin(&self) -> Option<Point<Pixels>> {
        self.row_bounds
            .borrow()
            .map(|b| Point::new(b.origin.x + Pixels::from(24.0), b.origin.y + b.size.height))
    }

    /// Just inside the pane's top left corner, under its title (the terminal UI's `refs_area.x + 2`,
    /// `refs_area.y + 1`): where the palette's show/hide checklist hangs, as a right click there would.
    pub fn pane_top_origin(&self) -> Option<Point<Pixels>> {
        self.pane_bounds.borrow().map(|b| {
            Point::new(
                b.origin.x + crate::zoom::zpx(8.0),
                b.origin.y + crate::zoom::zpx(34.0),
            )
        })
    }

    /// Selects the row of `target`, wherever its section is, and scrolls it into view.
    pub fn select_target(&mut self, target: &RefTarget, cx: &mut Context<Self>) -> bool {
        let found = self.sections.iter().find_map(|s| {
            s.rows
                .iter()
                .position(|r| target_of(s, r).is_some_and(|t| t.same_as(target)))
                .map(|ix| (s.kind, ix))
        });
        match found {
            Some((kind, ix)) => {
                self.select(kind, ix, cx);
                true
            }
            None => false,
        }
    }

    /// Shows the target's commit in the Log.
    pub fn reveal(&mut self, target: &RefTarget, cx: &mut Context<Self>) -> bool {
        match self.snapshot().oid_of(target) {
            Some(oid) => {
                cx.emit(RefsEvent::Selected(oid));
                true
            }
            None => false,
        }
    }

    /// A right click on a row: selects it and asks the window for its menu.
    pub(super) fn row_menu(
        &mut self,
        kind: Kind,
        ix: usize,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.select(kind, ix, cx);
        if let Some(target) = self.selected_target() {
            cx.emit(RefsEvent::Menu { target, at });
            return;
        }
        // A plain folder has no ref menu: its own one hides, solos and folds what is under it.
        if let Some((section, row)) = self.cursor_row() {
            if let RowKind::Folder { path, .. } = &row.kind {
                let under = gitpoulpi_app::refs_tree::refs_under_folder(
                    crate::flow::store::grouping().as_deref(),
                    &section.names,
                    path,
                );
                let all = |set: &std::collections::HashSet<String>| {
                    !under.is_empty() && under.iter().all(|n| set.contains(n))
                };
                cx.emit(RefsEvent::PaneMenu {
                    menu: super::PaneMenu::Folder {
                        path: path.clone(),
                        all_hidden: all(&self.hidden),
                        all_soloed: all(&self.solo),
                    },
                    at,
                });
            }
        }
    }

    /// A double click on a row: checks a branch out, detaches onto a tag, shows a stash's changes.
    pub(super) fn row_double_click(&mut self, kind: Kind, ix: usize, cx: &mut Context<Self>) {
        self.select(kind, ix, cx);
        if let Some(target) = self.selected_target() {
            cx.emit(RefsEvent::Open(target));
        }
    }

    /// A ref picked up and dropped on another row.
    pub(super) fn row_dropped(
        &mut self,
        source: RefTarget,
        source_combined: bool,
        kind: Kind,
        ix: usize,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self
            .section(kind)
            .and_then(|s| s.rows.get(ix).and_then(|r| target_of(s, r)))
        else {
            return;
        };
        let combined = crate::daemon::refs_ops::Combined {
            source: source_combined,
            target: false,
        };
        cx.emit(RefsEvent::Dropped {
            source,
            target,
            combined,
            at,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(kind: Kind, rows: Vec<Row>) -> Section {
        Section {
            kind,
            count: rows.len(),
            names: Vec::new(),
            rows,
        }
    }

    #[test]
    fn rows_name_their_targets() {
        let local = Row {
            key: "L:main".into(),
            label: "main".into(),
            depth: 0,
            kind: RowKind::Ref {
                full_name: "main".into(),
                target: None,
                is_head: true,
                tag_where: None,
            },
        };
        let stash = Row {
            key: "S:3".into(),
            label: "stash@{3}".into(),
            depth: 0,
            kind: RowKind::Stash { target: None },
        };
        let folder = Row {
            key: "F".into(),
            label: "f".into(),
            depth: 0,
            kind: RowKind::Folder {
                path: "f".into(),
                is_remote_root: false,
                expanded: true,
            },
        };
        let local_section = section(Kind::Local, vec![local.clone(), folder.clone()]);
        assert_eq!(
            target_of(&local_section, &local),
            Some(RefTarget::Local("main".into()))
        );
        assert_eq!(target_of(&local_section, &folder), None);
        let stashes = section(Kind::Stashes, vec![stash.clone()]);
        assert_eq!(target_of(&stashes, &stash), Some(RefTarget::Stash(3)));
    }
}
