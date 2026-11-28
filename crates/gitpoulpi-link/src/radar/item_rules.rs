//! What a Radar row offers, as plain data: the rows of its action menu and
//! the buttons of its Actions column. A frontend paints exactly these;
//! glyphs, widths and hit rectangles stay with it.
//!
//! How a frontend uses it:
//!
//! - [`item_menu`] answers the rows of the item's menu in order: a
//!   [`MenuRow::Separator`] or a [`MenuRow::Action`] with its label, whether
//!   it can run now and, when it cannot, the reason (show the row grayed and
//!   the reason as its tooltip). `destructive` marks Merge and Close.
//! - [`action_buttons`] answers the buttons of the Actions column, in column
//!   order, as [`ActionButton`]s: a [`Slot`] (a fixed column position, so the
//!   same button sits in the same column on every row), the action it runs and,
//!   for the primary slot, its word. [`Slot::is_host`] buttons are the first
//!   to leave a narrow column; [`button_key`] is the key that does the same
//!   on the selected row.
//!
//! Both read [`super::host_acts::why_not`] for refusals, so the menu, the
//! buttons, the keys and the palette agree.

use gitpoulpi_app::palette::vocab::radar::Act;
use gitpoulpi_i18n::msg;

use super::host_acts::why_not;
use super::labels::act_label;
use super::model::{Item, ItemKind};

/// Which button of the Actions column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Primary,
    Browser,
    Conversation,
    /// The host buttons: they are the first to leave a narrow column.
    Ready,
    Merge,
    Close,
    Clone,
}

impl Slot {
    /// A host button (leaves a narrow column first).
    pub fn is_host(self) -> bool {
        matches!(self, Slot::Ready | Slot::Merge | Slot::Close | Slot::Clone)
    }
}

/// One button of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionButton {
    pub slot: Slot,
    pub act: Act,
    /// The word of the primary button (Review, Start work); empty for the
    /// others, which are glyphs.
    pub label: &'static str,
}

/// The key that does the same as the button of `act` on the selected row.
pub fn button_key(act: Act) -> char {
    match act {
        Act::OpenBrowser => 'o',
        Act::Review => 'e',
        Act::StartWork => 'n',
        Act::Merge => 'm',
        Act::CloseItem => 'x',
        Act::Ready => 'y',
        Act::CloneRepo => 'g',
        _ => 'i',
    }
}

/// The tooltip of a button: the action and its key, then why it cannot run
/// when it cannot.
pub fn button_tip(button: &ActionButton, item: &Item) -> String {
    let base = format!("{} ({})", act_label(button.act), button_key(button.act));
    match why_not(item, button.act) {
        Some(why) => format!("{base}: {why}"),
        None => base,
    }
}

/// The buttons a row offers, in column order.
pub fn action_buttons(item: &Item) -> Vec<ActionButton> {
    let mut out = Vec::new();
    let button = |slot, act, label| ActionButton { slot, act, label };
    let cloned = item.repo.is_some();
    match item.kind {
        ItemKind::Pr if item.review && gitpoulpi_app::features::REVIEW => out.push(button(
            Slot::Primary,
            Act::Review,
            msg::radar::ACTION_REVIEW.get(),
        )),
        ItemKind::Issue if cloned => out.push(button(
            Slot::Primary,
            Act::StartWork,
            msg::radar::ACTION_START_WORK.get(),
        )),
        _ => {}
    }
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) && !item.url.is_empty() {
        out.push(button(Slot::Browser, Act::OpenBrowser, ""));
    }
    // The same rule as the row menu: an issue, or a request not cloned.
    let talks = match item.kind {
        ItemKind::Issue => cloned || !item.integration.is_empty(),
        ItemKind::Pr => !cloned && !item.integration.is_empty(),
        ItemKind::Wip => false,
    };
    if talks && gitpoulpi_app::features::CONVERSATION {
        out.push(button(Slot::Conversation, Act::Conversation, ""));
    }
    // The host's writes, after the others.
    let request = item.kind == ItemKind::Pr;
    if request && item.draft && item.acts.ready {
        out.push(button(Slot::Ready, Act::Ready, ""));
    }
    if request && item.acts.merge {
        out.push(button(Slot::Merge, Act::Merge, ""));
    }
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) && item.acts.close {
        out.push(button(Slot::Close, Act::CloseItem, ""));
    }
    if !cloned
        && matches!(item.kind, ItemKind::Pr | ItemKind::Issue)
        && !item.clone_url.is_empty()
        && !item.integration.is_empty()
    {
        out.push(button(Slot::Clone, Act::CloneRepo, ""));
    }
    out
}

/// One runnable (or refused) action of the item menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuAction {
    pub act: Act,
    /// The action's name (`Unpin` for a pinned row's Pin).
    pub label: String,
    /// Whether it can run now.
    pub enabled: bool,
    /// Why it cannot, when `enabled` is false.
    pub reason: Option<String>,
    /// Merge and Close: they change the host and cannot be undone from here.
    pub destructive: bool,
}

/// A row of the item menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuRow {
    Separator,
    Action(MenuAction),
}

/// Whether the item's repository blocks assigning people (the host would
/// refuse): the Assignees row is then left out of the menu.
pub fn assignment_blocked(item: &Item) -> bool {
    item.repo
        .as_deref()
        .is_some_and(gitpoulpi_daemon::hosting_scope::assignment_blocked)
}

/// The rows of the menu of `item`. `pinned` and `snoozed` say whether the row
/// is pinned or snoozed now (the menu offers the opposite).
pub fn item_menu(item: &Item, pinned: bool, snoozed: bool) -> Vec<MenuRow> {
    let plain = |act: Act| {
        MenuRow::Action(MenuAction {
            act,
            label: act_label(act).to_string(),
            enabled: true,
            reason: None,
            destructive: false,
        })
    };
    let mut out = Vec::new();
    if !item.url.is_empty() {
        out.push(plain(Act::OpenBrowser));
    }
    // Not cloned: only what needs no repository (the keys still answer
    // "clone it first").
    let cloned = item.repo.is_some();
    if cloned {
        out.push(plain(Act::OpenRepo));
    }
    match item.kind {
        ItemKind::Pr => {
            if item.review && gitpoulpi_app::features::REVIEW {
                out.push(plain(Act::Review));
            }
            if cloned {
                out.push(plain(Act::Checkout));
                out.push(plain(Act::Worktree));
                out.push(plain(Act::Show));
            }
        }
        ItemKind::Issue if cloned => {
            if gitpoulpi_app::features::CONVERSATION {
                out.push(plain(Act::Conversation));
            }
            out.push(plain(Act::Show));
            out.push(plain(Act::StartWork));
        }
        ItemKind::Issue | ItemKind::Wip => {}
    }
    // Not cloned: the conversation needs no checkout.
    if !cloned
        && gitpoulpi_app::features::CONVERSATION
        && !item.integration.is_empty()
        && matches!(item.kind, ItemKind::Issue | ItemKind::Pr)
    {
        out.push(plain(Act::Conversation));
    }
    // The host's own writes: always listed, grayed with the reason.
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) {
        out.push(MenuRow::Separator);
        let mut acts: Vec<Act> = Vec::new();
        if item.kind == ItemKind::Pr {
            if item.draft {
                acts.push(Act::Ready);
            }
            acts.push(Act::Merge);
        }
        acts.push(Act::CloseItem);
        acts.push(Act::CloneRepo);
        for act in acts {
            let reason = why_not(item, act);
            out.push(MenuRow::Action(MenuAction {
                act,
                label: act_label(act).to_string(),
                enabled: reason.is_none(),
                destructive: reason.is_none() && matches!(act, Act::Merge | Act::CloseItem),
                reason,
            }));
        }
    }
    if item.meta && cloned {
        out.push(MenuRow::Separator);
        let acts: &[Act] = if item.kind == ItemKind::Pr {
            &[
                Act::EditAssignees,
                Act::EditReviewers,
                Act::EditLabels,
                Act::SetMilestone,
            ]
        } else {
            &[Act::EditAssignees, Act::EditLabels, Act::SetMilestone]
        };
        let blocked = assignment_blocked(item);
        out.extend(
            acts.iter()
                .filter(|a| !(blocked && **a == Act::EditAssignees))
                .map(|a| plain(*a)),
        );
    }
    out.push(MenuRow::Separator);
    out.push(MenuRow::Action(MenuAction {
        act: Act::Pin,
        label: if pinned {
            msg::radar::ACT_UNPIN.get().to_string()
        } else {
            act_label(Act::Pin).to_string()
        },
        enabled: true,
        reason: None,
        destructive: false,
    }));
    out.push(plain(if snoozed { Act::Unsnooze } else { Act::Snooze }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::test_items::{issue, request};

    fn acts(rows: &[MenuRow]) -> Vec<Act> {
        rows.iter()
            .filter_map(|r| match r {
                MenuRow::Action(a) => Some(a.act),
                MenuRow::Separator => None,
            })
            .collect()
    }

    #[test]
    fn a_request_not_cloned_offers_the_host_rows_grayed_with_their_reason() {
        let mut item = request();
        item.repo = None;
        let rows = item_menu(&item, false, false);
        let merge = rows
            .iter()
            .find_map(|r| match r {
                MenuRow::Action(a) if a.act == Act::Merge => Some(a.clone()),
                _ => None,
            })
            .expect("a Merge row");
        assert!(!merge.enabled);
        assert_eq!(merge.reason, why_not(&item, Act::Merge));
        assert!(
            !acts(&rows).contains(&Act::Checkout),
            "no clone, no checkout"
        );
        assert!(acts(&rows).contains(&Act::OpenBrowser));
    }

    #[test]
    fn merge_and_close_are_destructive_only_when_they_can_run() {
        let mut item = request();
        item.host_id = "gh".into();
        item.acts.merge = true;
        item.acts.close = true;
        let rows = item_menu(&item, false, false);
        for want in [Act::Merge, Act::CloseItem] {
            let row = rows
                .iter()
                .find_map(|r| match r {
                    MenuRow::Action(a) if a.act == want => Some(a),
                    _ => None,
                })
                .unwrap();
            assert!(row.enabled && row.destructive, "{want:?}");
        }
    }

    #[test]
    fn a_cloned_row_offers_the_repository_and_pin_and_snooze_flip() {
        let mut item = issue();
        item.repo = Some(std::path::PathBuf::from("/repos/app"));
        let plain = item_menu(&item, false, false);
        assert!(acts(&plain).contains(&Act::OpenRepo));
        assert!(acts(&plain).contains(&Act::StartWork));
        assert!(acts(&plain).contains(&Act::Snooze));
        let flipped = item_menu(&item, true, true);
        assert!(acts(&flipped).contains(&Act::Unsnooze));
        let pin = flipped.iter().find_map(|r| match r {
            MenuRow::Action(a) if a.act == Act::Pin => Some(a.label.clone()),
            _ => None,
        });
        assert_eq!(pin.as_deref(), Some(msg::radar::ACT_UNPIN.get()));
    }

    #[test]
    fn the_column_buttons_follow_the_row() {
        let mut item = request();
        item.repo = None;
        item.host_id = "gh".into();
        item.integration = "gh".into();
        item.acts.merge = true;
        item.acts.close = true;
        item.draft = true;
        item.acts.ready = true;
        item.clone_url = "https://github.com/acme/app.git".into();
        let slots: Vec<Slot> = action_buttons(&item).iter().map(|b| b.slot).collect();
        assert!(slots.contains(&Slot::Browser));
        assert_eq!(
            slots
                .iter()
                .filter(|s| s.is_host())
                .copied()
                .collect::<Vec<_>>(),
            vec![Slot::Ready, Slot::Merge, Slot::Close, Slot::Clone]
        );
        item.repo = Some(std::path::PathBuf::from("/repos/app"));
        let cloned: Vec<Slot> = action_buttons(&item).iter().map(|b| b.slot).collect();
        assert!(
            !cloned.contains(&Slot::Clone),
            "a clone is not offered again"
        );
        assert_eq!(button_key(Act::Merge), 'm');
        assert_eq!(button_key(Act::Conversation), 'i');
    }

    #[test]
    fn a_tip_names_the_key_and_the_refusal() {
        let item = request();
        let merge = ActionButton {
            slot: Slot::Merge,
            act: Act::Merge,
            label: "",
        };
        let tip = button_tip(&merge, &item);
        assert!(tip.contains("(m)"), "{tip}");
        assert!(tip.contains(&why_not(&item, Act::Merge).unwrap()), "{tip}");
    }
}
