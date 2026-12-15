//! The ref context menu: the rows a ref gets (the terminal UI's own list and order, one menu for the Refs
//! sidebar and the Log's ref pills) and the view that shows them.
//!
//! Every row runs; a row that cannot run now is dimmed with its reason (a fast-forward that is not one).
//! Keyboard: Up / Down move,
//! Enter or Right runs (or opens the Copy submenu beside the menu, as the pointer resting on its row does:
//! `menu::cascade`), Left or Escape closes the submenu, Escape on the menu closes it; a click outside closes.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::ref_menu::RefField;
use gitpoulpi_app::ref_rules::{ff_verdict, FfVerdict, MergeLabel};
use gitpoulpi_core::domain::TagWhere;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::menu_ref as m;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::commands::refs_ops::RefOp;
use crate::commands::repo_ops::RepoOp;
use crate::daemon::refs_ops::{self as rules, Snapshot};
use crate::ref_target::RefTarget;
use crate::theme::Skin;

mod view;
pub use view::{keep_rows, RefMenu, RefMenuEvent};

/// One row of a ref menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Action {
        label: String,
        /// `None`: the row is only there to keep the terminal UI's list (dimmed with `disabled`).
        op: Option<RefOp>,
        /// Why the row cannot run now.
        disabled: Option<String>,
        danger: bool,
        key: Option<String>,
    },
    Submenu {
        label: String,
        items: Vec<Item>,
    },
    Separator,
}

impl Item {
    pub(crate) fn act(label: String, op: RefOp) -> Item {
        Item::Action {
            label,
            op: Some(op),
            disabled: None,
            danger: false,
            key: None,
        }
    }

    pub(crate) fn danger(label: String, op: RefOp) -> Item {
        Item::Action {
            label,
            op: Some(op),
            disabled: None,
            danger: true,
            key: None,
        }
    }

    pub(crate) fn off(label: String, why: String) -> Item {
        Item::Action {
            label,
            op: None,
            disabled: Some(why),
            danger: false,
            key: None,
        }
    }

    /// A row whose key is the desktop's own (not a shared keymap action), shown as written.
    pub(crate) fn with_key(self, key: &str) -> Item {
        match self {
            Item::Action {
                label,
                op,
                disabled,
                danger,
                ..
            } => Item::Action {
                label,
                op,
                disabled,
                danger,
                key: Some(key.to_string()),
            },
            other => other,
        }
    }

    pub(crate) fn keyed(self, action: Action) -> Item {
        let shown = gitpoulpi_app::keymap::current().shown(action);
        match self {
            Item::Action {
                label,
                op,
                disabled,
                danger,
                ..
            } => Item::Action {
                label,
                op,
                disabled,
                danger,
                key: (!shown.is_empty()).then_some(shown),
            },
            other => other,
        }
    }

    /// What the arrows and the first cursor can land on: neither a rule nor a grayed row (the terminal
    /// UI's `Entry::is_selectable`).
    fn selectable(&self) -> bool {
        !matches!(
            self,
            Item::Separator
                | Item::Action {
                    disabled: Some(_),
                    ..
                }
        )
    }

    pub fn label(&self) -> &str {
        match self {
            Item::Action { label, .. } | Item::Submenu { label, .. } => label,
            Item::Separator => "",
        }
    }
}

/// What the rows depend on besides the ref.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuFacts {
    pub hidden: bool,
    pub solo: bool,
}

pub(crate) fn glyph(g: &str, text: String) -> String {
    format!("{g}  {text}")
}

/// The menu of a plain folder row (the terminal UI's `folder_menu_entries`): the bulk twin of a leaf's
/// hide and solo rows, a rule, then folding below the folder.
pub fn folder_items(all_hidden: bool, all_soloed: bool) -> Vec<Item> {
    let hide = if all_hidden {
        m::SHOW_ALL_IN_GRAPH.get()
    } else {
        m::HIDE_ALL_IN_GRAPH.get()
    };
    let solo = if all_soloed {
        m::CLEAR_SOLO_ALL.get()
    } else {
        m::SOLO_ALL.get()
    };
    use msg::tree_fold as t;
    vec![
        Item::act(glyph("\u{2299}", hide.to_string()), RefOp::FolderHide),
        Item::act(glyph("\u{25C9}", solo.to_string()), RefOp::FolderSolo),
        Item::Separator,
        Item::act(
            t::EXPAND_BELOW.get().to_string(),
            RefOp::FoldBelow { expand: true },
        )
        .keyed(Action::RefsExpandBelow),
        Item::act(
            t::COLLAPSE_BELOW.get().to_string(),
            RefOp::FoldBelow { expand: false },
        )
        .keyed(Action::RefsCollapseBelow),
    ]
}

/// The menu of a section's header or empty area (the terminal UI's `section_menu_entries`), in groups: fold
/// every folder (when the section has folders), maximize / restore, hide or show all its refs in the graph
/// (Local, Remote, Tags), then the way on to the show/hide checklist of sections.
pub fn section_items(
    section: gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection,
    state: crate::panels::refs::SectionMenuState,
) -> Vec<Item> {
    use crate::commands::refs_pane_ops::RefsPaneOp;
    use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
    use msg::sidebar as sb;
    use msg::tree_fold as t;
    let mut out = Vec::new();
    if state.has_folders {
        out.push(
            Item::act(
                t::EXPAND_ALL.get().to_string(),
                RefOp::FoldAll {
                    expand: true,
                    section: Some(section),
                },
            )
            .keyed(Action::RefsExpandAll),
        );
        out.push(
            Item::act(
                t::COLLAPSE_ALL.get().to_string(),
                RefOp::FoldAll {
                    expand: false,
                    section: Some(section),
                },
            )
            .keyed(Action::RefsCollapseAll),
        );
        out.push(Item::Separator);
    }
    out.push(Item::act(
        if state.maximized {
            sb::SECTION_RESTORE.get().to_string()
        } else {
            sb::SECTION_MAXIMIZE.get().to_string()
        },
        RefOp::SectionRow(RefsPaneOp::MaximizeSection(Some(section))),
    ));
    if let Some((all_hidden, any_hidden)) = state.hidden {
        let (hide, show) = match section {
            SidebarSection::Remote => (sb::HIDE_ALL_REMOTE.get(), sb::SHOW_ALL_REMOTE.get()),
            SidebarSection::Tags => (sb::HIDE_ALL_TAGS.get(), sb::SHOW_ALL_TAGS.get()),
            _ => (sb::HIDE_ALL_LOCAL.get(), sb::SHOW_ALL_LOCAL.get()),
        };
        let row = |hide| {
            RefOp::SectionRow(RefsPaneOp::HideAllInSection {
                section: Some(section),
                hide,
            })
        };
        out.push(Item::Separator);
        out.push(if all_hidden {
            Item::off(hide.to_string(), sb::WHY_ALL_HIDDEN.get().to_string())
        } else {
            Item::act(hide.to_string(), row(true))
        });
        out.push(if any_hidden {
            Item::act(show.to_string(), row(false))
        } else {
            Item::off(show.to_string(), sb::WHY_NONE_HIDDEN.get().to_string())
        });
    }
    // The order of the sections (`panels::refs::order`): the keyboard twins are Alt+Up / Alt+Down in the pane.
    out.push(Item::Separator);
    let (up, down) = state.can_move;
    let step = |delta| {
        RefOp::SectionRow(RefsPaneOp::MoveSection {
            section: Some(section),
            delta,
        })
    };
    out.push(if up {
        Item::act(sb::SECTION_MOVE_UP.get().to_string(), step(-1)).with_key("Alt+Up")
    } else {
        Item::off(
            sb::SECTION_MOVE_UP.get().to_string(),
            sb::WHY_FIRST_SECTION.get().to_string(),
        )
    });
    out.push(if down {
        Item::act(sb::SECTION_MOVE_DOWN.get().to_string(), step(1)).with_key("Alt+Down")
    } else {
        Item::off(
            sb::SECTION_MOVE_DOWN.get().to_string(),
            sb::WHY_LAST_SECTION.get().to_string(),
        )
    });
    if state.custom_order {
        out.push(Item::act(
            sb::SECTION_ORDER_RESET.get().to_string(),
            RefOp::SectionRow(RefsPaneOp::ResetSectionOrder),
        ));
    }
    out.push(Item::Separator);
    out.push(Item::act(
        t::SECTIONS_MENU.get().to_string(),
        RefOp::SectionsMenu,
    ));
    out
}

/// The rows of the show/hide checklist of sections (the terminal UI's `sections_menu::entries`): every
/// section with its box, a rule, "Use for all repositories" (not under the global scope) and "Reset to
/// default". The only section still shown cannot be unchecked, so it is a row without an action.
pub fn sections_items(
    hidden: &std::collections::HashSet<gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection>,
    available: &[gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection],
    global: bool,
) -> Vec<Item> {
    use crate::commands::refs_pane_ops::RefsPaneOp;
    use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
    use gitpoulpi_app::refs_sections::can_hide;
    let mut rows: Vec<Item> = SidebarSection::ORDER
        .iter()
        .filter(|s| s.compiled_in())
        .map(|&section| {
            let checked = !hidden.contains(&section);
            let label = format!(
                "{} {}",
                if checked { "\u{2611}" } else { "\u{2610}" },
                section.display_title()
            );
            if checked && !can_hide(section, hidden, available) {
                Item::off(
                    format!("{label} {}", msg::log_draw::ALWAYS_SHOWN.get()),
                    String::new(),
                )
            } else {
                Item::act(label, RefOp::Sections(RefsPaneOp::ToggleSection(section)))
            }
        })
        .collect();
    rows.push(Item::Separator);
    if !global {
        rows.push(Item::act(
            msg::sidebar::SECTIONS_USE_FOR_ALL.get().to_string(),
            RefOp::Sections(RefsPaneOp::UseSectionsForAll),
        ));
    }
    rows.push(Item::act(
        msg::sidebar::SECTIONS_RESET.get().to_string(),
        RefOp::Sections(RefsPaneOp::ResetSections),
    ));
    rows
}

fn copy_menu() -> Item {
    Item::Submenu {
        label: glyph("\u{2398}", m::COPY.get().to_string()),
        items: RefField::all()
            .into_iter()
            .map(|f| Item::act(f.row_label().to_string(), RefOp::Copy(f)))
            .collect(),
    }
}

/// The remotes of a local branch that has extra push targets or pull sources (`gitpoulpi-push-to` /
/// `gitpoulpi-pull-from` entries): the terminal UI's `BranchGroup`.
struct PushGroup {
    /// The remotes a push goes to: the upstream first, then the extra targets.
    push: Vec<String>,
    extra_push: bool,
    /// Every remote of the group, for the one-off "Pull from <remote> only" rows.
    pull_one: Vec<String>,
}

fn push_group(snap: &Snapshot, branch: &str) -> Option<PushGroup> {
    use gitpoulpi_core::domain::{RefKind, TargetRole};
    snap.refs
        .iter()
        .find_map(|r| match (&r.kind, &r.multi_remote) {
            (RefKind::LocalBranch { name }, Some(states)) if name == branch => {
                let mut g = PushGroup {
                    push: Vec::new(),
                    extra_push: false,
                    pull_one: Vec::new(),
                };
                for s in states.iter().filter(|s| !s.missing) {
                    match s.role {
                        TargetRole::Primary => g.push.push(s.remote.clone()),
                        TargetRole::PushTo => {
                            g.extra_push = true;
                            g.push.push(s.remote.clone());
                        }
                        TargetRole::PullFrom => {}
                    }
                    g.pull_one.push(s.remote.clone());
                }
                Some(g)
            }
            _ => None,
        })
}

/// Why "Start a pull request" cannot run for `branch`: never pushed, or a remote host nothing can address.
fn pull_request_reason(snap: &Snapshot, branch: &str) -> Option<String> {
    let remotes = snap.remotes.as_ref()?;
    gitpoulpi_link::pr_seed::pull_request_reason(
        branch,
        &snap.refs,
        remotes,
        &gitpoulpi_link::pr_seed::load_integrations(),
    )
}

/// Whether moving `moving` to `to` is a fast-forward, as far as the loaded Log can tell.
fn ff_verdict_of(snap: &Snapshot, moving: &RefTarget, to: &RefTarget) -> FfVerdict {
    match (snap.oid_of(moving), snap.oid_of(to)) {
        (Some(a), Some(b)) => match &snap.graph {
            Some(g) => ff_verdict(g, a, b),
            None if a == b => FfVerdict::AlreadyThere,
            None => FfVerdict::Unknown,
        },
        _ => FfVerdict::Unknown,
    }
}

fn fast_forward_row(
    label: String,
    snap: &Snapshot,
    moving: &RefTarget,
    to: &RefTarget,
    op: RefOp,
) -> Item {
    match ff_verdict_of(snap, moving, to).refusal(&moving.name()) {
        Some(why) => Item::off(label, why),
        None => Item::act(label, op),
    }
}

/// The rows of the menu of `target`, in the terminal UI's order.
pub fn items_for(target: &RefTarget, snap: &Snapshot, facts: MenuFacts) -> Vec<Item> {
    let reveal = || {
        Item::act(
            glyph("\u{2192}", m::REVEAL_IN_GRAPH.get().to_string()),
            RefOp::Reveal,
        )
        .keyed(Action::RefsReveal)
    };
    // A stash's menu is the terminal UI's `stash_context_menu`, in the Refs pane as in the Log: its
    // `drop_reveal_row` takes the Reveal row off, so Pop / Apply / Drop only.
    if let RefTarget::Stash(_) = target {
        return vec![
            Item::act(
                glyph("\u{21A9}", m::STASH_POP.get().to_string()),
                RefOp::StashPop,
            )
            .keyed(Action::GitStashPop),
            Item::act(
                glyph("\u{2398}", m::STASH_APPLY.get().to_string()),
                RefOp::StashApply,
            ),
            Item::Separator,
            Item::danger(
                glyph("\u{2717}", m::STASH_DROP.get().to_string()),
                RefOp::StashDrop,
            )
            .keyed(Action::GitDeleteRef),
        ];
    }
    let name = target.name();
    let head = snap.head().map(|h| h.0.to_string());
    let head_label = head
        .clone()
        .unwrap_or_else(|| gitpoulpi_i18n::msg::sidebar::DETACHED.get().to_string());
    let is_current = matches!(target, RefTarget::Local(n) if head.as_deref() == Some(n));
    let hide = if facts.hidden {
        m::SHOW_IN_GRAPH.get()
    } else {
        m::HIDE_IN_GRAPH.get()
    };
    let solo = if facts.solo {
        m::CLEAR_SOLO.get()
    } else {
        m::SOLO.get()
    };
    let view = || {
        vec![
            Item::act(glyph("\u{2299}", hide.to_string()), RefOp::ToggleHide),
            Item::act(glyph("\u{25C9}", solo.to_string()), RefOp::ToggleSolo)
                .keyed(Action::RefsSolo),
        ]
    };
    let worktree = || {
        Item::act(
            glyph("\u{229E}", m::create_worktree(&name)),
            RefOp::Repo(RepoOp::WorktreeFromRef),
        )
    };
    let mut rows = vec![reveal(), Item::Separator];
    let twins = rules::delete_targets(snap, target);
    match target {
        RefTarget::Local(_) => {
            if !is_current {
                rows.push(Item::act(
                    glyph("\u{2713}", m::checkout(&name)),
                    RefOp::Checkout,
                ));
                rows.push(Item::Separator);
                // The Merge row says what the fast-forward policy will make of this pair, and a fast-forward
                // only policy on a diverged pair is grayed with the reason, like the terminal UI's row.
                let current = head.clone().map(RefTarget::Local);
                let verdict = current
                    .as_ref()
                    .map_or(FfVerdict::Unknown, |c| ff_verdict_of(snap, c, target));
                let merge_text = match MergeLabel::of(snap.merge_ff, verdict) {
                    MergeLabel::Plain => m::merge_into(&name, &head_label),
                    MergeLabel::NewCommit => m::merge_into_commit(&name, &head_label),
                    MergeLabel::FastForwards => m::merge_into_ff(&name, &head_label),
                    MergeLabel::FastForwardOnly => m::merge_into_ff_only(&name, &head_label),
                };
                let merge_label = glyph("\u{21C6}", merge_text);
                rows.push(match (snap.merge_ff, verdict) {
                    (gitpoulpi_core::domain::MergeFastForward::Only, FfVerdict::Diverged) => {
                        Item::off(
                            merge_label,
                            verdict.refusal(&head_label).unwrap_or_default(),
                        )
                    }
                    _ => Item::act(merge_label, RefOp::Merge),
                });
                rows.push(
                    Item::act(
                        glyph("\u{27F3}", m::rebase_onto(&head_label, &name)),
                        RefOp::Rebase,
                    )
                    .keyed(Action::GitRebaseOnto),
                );
                if head.is_some() {
                    let current = head.clone().map(RefTarget::Local).unwrap_or(target.clone());
                    rows.push(fast_forward_row(
                        glyph("\u{21A0}", m::fast_forward(&name, &head_label)),
                        snap,
                        target,
                        &current,
                        RefOp::FastForwardToCurrent,
                    ));
                    rows.push(fast_forward_row(
                        glyph("\u{21A0}", m::fast_forward(&head_label, &name)),
                        snap,
                        &current,
                        target,
                        RefOp::FastForwardCurrentToThis,
                    ));
                }
            }
            rows.push(worktree());
            rows.push(Item::act(
                glyph(
                    "\u{21BA}",
                    gitpoulpi_i18n::msg::undo_safety::REFLOG_MENU_ROW
                        .get()
                        .to_string(),
                ),
                RefOp::Reflog,
            ));
            rows.push(Item::Separator);
            if is_current {
                rows.push(
                    Item::act(
                        glyph("\u{21E9}", m::PULL.get().to_string()),
                        RefOp::Repo(RepoOp::BranchPull),
                    )
                    .keyed(Action::GitPull),
                );
            }
            // A branch with extra targets pushes to all of them, like the toolbar's Push button; "Push to <r>
            // only" rows follow.
            let group = push_group(snap, &name).filter(|g| g.extra_push);
            rows.push(
                Item::act(
                    glyph(
                        "\u{21E7}",
                        match &group {
                            Some(g) => msg::remotes::push_to_all(g.push.join(", ")),
                            None => m::push_branch(&name),
                        },
                    ),
                    RefOp::Repo(RepoOp::BranchPush),
                )
                .keyed(Action::GitPush),
            );
            if let Some(g) = &group {
                for (i, remote) in g.push.iter().enumerate() {
                    rows.push(Item::act(
                        glyph("\u{21E7}", msg::remotes::push_to_only(remote)),
                        RefOp::PushToTarget(i as u8),
                    ));
                }
            }
            rows.push(Item::act(
                glyph(
                    "\u{21E7}",
                    gitpoulpi_i18n::msg::remotes::PUSH_TO_SELECTED
                        .get()
                        .to_string(),
                ),
                RefOp::PushToSelected,
            ));
            if is_current {
                if let Some(g) = push_group(snap, &name) {
                    for (i, remote) in g.pull_one.iter().enumerate() {
                        rows.push(Item::act(
                            glyph("\u{21E9}", msg::remotes::pull_from_only(remote)),
                            RefOp::PullFromTarget(i as u8),
                        ));
                    }
                }
            }
            if gitpoulpi_app::features::offered(Some(gitpoulpi_app::features::Feature::Hosting)) {
                let label = glyph("\u{21F1}", m::start_pr(&name));
                rows.push(match pull_request_reason(snap, &name) {
                    None => Item::act(label, RefOp::StartPullRequest),
                    Some(why) => Item::off(label, why),
                });
            }
            rows.push(Item::act(
                glyph("\u{27F2}", m::FETCH.get().to_string()),
                RefOp::Repo(RepoOp::BranchFetch),
            ));
            rows.push(Item::act(
                glyph("\u{21C5}", m::remotes_of(&name)),
                RefOp::SetUpstream,
            ));
            rows.push(Item::Separator);
            rows.extend(view());
            rows.push(Item::Separator);
            rows.push(Item::act(
                glyph("\u{270E}", m::rename(&name)),
                RefOp::Rename,
            ));
            rows.push(
                Item::danger(glyph("\u{2717}", m::delete(&name)), RefOp::DeleteSelected)
                    .keyed(Action::GitDeleteRef),
            );
            if let Some((remote, branch)) = &twins.remote {
                let twin = format!("{remote}/{branch}");
                rows.push(Item::danger(
                    glyph("\u{2717}", m::delete(&twin)),
                    RefOp::DeleteRemoteBranch,
                ));
                rows.push(Item::danger(
                    glyph("\u{2717}", m::delete_both(&name, &twin)),
                    RefOp::DeleteBranchAndRemote,
                ));
            }
            rows.push(Item::Separator);
            if twins.remote.is_some() {
                rows.push(Item::act(
                    glyph("\u{2398}", m::COPY_BRANCH_LINK.get().to_string()),
                    RefOp::CopyBranchLink,
                ));
            }
        }
        RefTarget::Remote(_) => {
            rows.push(Item::act(
                glyph("\u{2713}", m::checkout(&name)),
                RefOp::Checkout,
            ));
            if let Some(current) = head.clone().map(RefTarget::Local) {
                rows.push(fast_forward_row(
                    glyph("\u{21A0}", m::fast_forward(&head_label, &name)),
                    snap,
                    &current,
                    target,
                    RefOp::FastForwardCurrentToThis,
                ));
            }
            rows.push(worktree());
            rows.push(Item::Separator);
            rows.extend(view());
            rows.push(Item::Separator);
            rows.push(Item::danger(
                glyph("\u{2717}", m::delete(&name)),
                RefOp::DeleteRemoteBranch,
            ));
            if let Some(local) = &twins.local {
                rows.push(Item::danger(
                    glyph("\u{2717}", m::delete_both(local, &name)),
                    RefOp::DeleteBranchAndRemote,
                ));
            }
            rows.push(Item::Separator);
            rows.push(Item::act(
                glyph("\u{2398}", m::COPY_BRANCH_LINK.get().to_string()),
                RefOp::CopyBranchLink,
            ));
        }
        RefTarget::Tag(_) => {
            use gitpoulpi_i18n::msg::tag_where as t;
            let place = snap.tag_place(&name);
            let remote_only = place.place == Some(TagWhere::Remote);
            if !remote_only {
                rows.push(Item::act(
                    glyph("\u{2713}", m::checkout(&name)),
                    RefOp::Checkout,
                ));
                rows.push(worktree());
            }
            rows.push(Item::Separator);
            rows.extend(view());
            rows.push(Item::Separator);
            match place.place {
                Some(TagWhere::Local) => rows.push(Item::act(
                    glyph("\u{2B06}", m::push_tag(&name)),
                    RefOp::PushTag,
                )),
                Some(TagWhere::Remote) => {
                    let remote = place.remotes.first().cloned().unwrap_or_default();
                    rows.push(Item::act(
                        glyph("\u{2B07}", t::fetch_tag(&name, &remote)),
                        RefOp::FetchTag,
                    ));
                }
                Some(TagWhere::Differs) => {
                    for (i, remote) in place
                        .differs_on
                        .iter()
                        .enumerate()
                        .take(usize::from(u8::MAX))
                    {
                        rows.push(Item::act(
                            glyph("\u{2B07}", t::take_remote(&name, remote)),
                            RefOp::TakeRemoteTagAt(i as u8),
                        ));
                        rows.push(Item::danger(
                            glyph("\u{2B06}", t::force_push_tag(&name, remote)),
                            RefOp::ForcePushTagAt(i as u8),
                        ));
                    }
                }
                _ => {}
            }
            rows.push(
                Item::act(
                    glyph("\u{2B06}", m::PUSH_ALL_TAGS.get().to_string()),
                    RefOp::PushAllTags,
                )
                .keyed(Action::GitPushTags),
            );
            if !remote_only {
                rows.push(Item::act(
                    glyph("\u{270E}", m::annotate(&name)),
                    RefOp::AnnotateTag,
                ));
            }
            rows.push(match (place.place, place.remotes.is_empty()) {
                (Some(TagWhere::Remote), _) => Item::danger(
                    glyph(
                        "\u{2717}",
                        t::delete_tag_on_remote(&name, place.remotes.join(", ")),
                    ),
                    RefOp::DeleteTagFromRemote,
                ),
                (Some(TagWhere::Both | TagWhere::Differs), _) => Item::danger(
                    glyph("\u{2717}", t::delete_tag_scope(&name)),
                    RefOp::DeleteSelected,
                ),
                _ => Item::danger(glyph("\u{2717}", m::delete(&name)), RefOp::DeleteSelected),
            });
            rows.push(Item::Separator);
        }
        _ => {}
    }
    rows.push(copy_menu());
    rows
}

/// The choice after a double click checked out a branch that has diverged from its remote branch (the terminal
/// UI's `diverged_checkout_entries`): merge it in, rebase onto it, or cancel. The menu is a drop menu of
/// the remote branch on the local one, so the rows run the drop's own Merge and Rebase.
pub fn diverged_items(local: &str, upstream: &str) -> Vec<(Item, Option<rules::DropOp>)> {
    use msg::git_actions as g;
    vec![
        (
            Item::act(
                glyph("\u{21E9}", g::diverged_checkout_merge(upstream, local)),
                RefOp::DropOnCurrent,
            ),
            Some(rules::DropOp::Merge),
        ),
        (
            Item::act(
                glyph("\u{21E9}", g::diverged_checkout_rebase(local, upstream)),
                RefOp::DropOnCurrent,
            ),
            Some(rules::DropOp::Rebase),
        ),
        (Item::Separator, None),
        (
            Item::act(msg::dialog::CANCEL.get().to_string(), RefOp::DropOnCurrent),
            None,
        ),
    ]
}

/// The first step of a drop on a Log row carrying several refs (the terminal UI's `pick_target_entries`):
/// one row per target, the checkout mark, the name, then the pill's icons, each running
/// `RefOp::DropPick(i)` (`i` into `targets`).
pub fn pick_target_items(targets: &[gitpoulpi_link::ref_drop::DropTarget]) -> Vec<Item> {
    use gitpoulpi_app::refs_tree::RefRowKind;
    const LOCAL: &str = "\u{1F4BB}";
    const REMOTE: &str = "\u{1F310}";
    const TAG: &str = "\u{1F516}";
    targets
        .iter()
        .enumerate()
        .take(usize::from(u8::MAX))
        .map(|(i, t)| {
            let marker = if t.checked_out { "\u{2713} " } else { "" };
            let icon = match t.kind {
                RefRowKind::Local => LOCAL,
                RefRowKind::Remote => REMOTE,
                RefRowKind::Tag => TAG,
            };
            let icons = if t.combined {
                format!("{icon} {REMOTE}")
            } else {
                icon.to_string()
            };
            Item::act(
                format!("{marker}{} {icons}", t.name),
                RefOp::DropPick(i as u8),
            )
        })
        .collect()
}

/// The rows the drop of `source` on `target` opens (the terminal UI's table, `rules::drop_rows`).
pub fn drop_items(
    snap: &Snapshot,
    source: &RefTarget,
    target: &RefTarget,
    combined: rules::Combined,
) -> Vec<(Item, Option<rules::DropOp>)> {
    rules::drop_rows_combined(snap, source, target, combined)
        .into_iter()
        .map(|row| match row.op {
            None => (Item::Separator, None),
            Some(op) => {
                let label = glyph(row.glyph, row.label);
                let item = match row.why {
                    Some(why) => Item::off(label, why),
                    None => Item::act(label, RefOp::DropOnCurrent),
                };
                (item, Some(op))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
