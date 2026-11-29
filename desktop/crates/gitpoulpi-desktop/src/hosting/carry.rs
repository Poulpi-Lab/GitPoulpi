//! What the Radar hands to the repository's tab (`gitpoulpi_link::radar::pending`'s vocabulary): the
//! carried action waits in the sections until what it needs has arrived (the refs, or the host's lists),
//! then runs once. The "Show" action reveals a row of the PULL REQUESTS / ISSUES lists here.

use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
use gitpoulpi_link::radar::pending::Pending;

use super::HostingUi;

/// Where a request or issue is in the sidebar's lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reveal {
    /// The row to select (its group is unfolded).
    Row(HostingRow),
    /// The section is not linked to a provider.
    NotLinked,
    /// The linked list does not show that number (it is filtered out, or not there).
    NotListed,
}

/// What a carried action waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// The repository's refs.
    Refs,
    /// The host's answer (the lists).
    Lists,
    /// Nothing the sections know about: not theirs to carry.
    Nothing,
}

/// What `action` needs before it can run in the repository's tab.
pub fn needs(action: &Pending) -> Needs {
    match action {
        Pending::Worktree { .. } | Pending::StartWork { .. } => Needs::Refs,
        Pending::CheckoutPr { .. } | Pending::Show { .. } | Pending::Review { .. } => Needs::Lists,
        _ => Needs::Nothing,
    }
}

impl HostingUi {
    /// Whether what `action` waits for has arrived.
    pub fn ready_for(&self, action: &Pending) -> bool {
        match needs(action) {
            Needs::Refs => !self.refs().is_empty(),
            Needs::Lists => self.snapshot().is_some() && !self.busy() && !self.refs().is_empty(),
            Needs::Nothing => true,
        }
    }

    /// Finds `number` of `list` in the rows and unfolds the group that holds it. Selects and reveals only:
    /// the search box is the user's, so an item it hides is `NotListed`.
    pub fn reveal(&mut self, list: HostingList, number: u64) -> Reveal {
        if !self.rows(list).contains(&HostingRow::Search) {
            return Reveal::NotLinked;
        }
        match list {
            HostingList::Pulls => {
                let Some(index) = self
                    .linked_snapshot()
                    .and_then(|s| s.prs.iter().position(|p| p.number == number))
                else {
                    return Reveal::NotListed;
                };
                let holding: Vec<PrGroup> = PrGroup::ALL
                    .into_iter()
                    .filter(|g| self.view().group_members(*g).contains(&index))
                    .collect();
                // The first group that already shows it, else the first that holds it (unfolded).
                let Some(group) = holding
                    .iter()
                    .copied()
                    .find(|g| !self.is_folded(*g))
                    .or_else(|| holding.first().copied())
                else {
                    return Reveal::NotListed;
                };
                if self.is_folded(group) {
                    self.toggle_group(group);
                }
                let row = HostingRow::Pull(group, index);
                if self.rows(list).contains(&row) {
                    Reveal::Row(row)
                } else {
                    Reveal::NotListed
                }
            }
            HostingList::Issues => {
                let Some(index) = self
                    .snapshot()
                    .and_then(|s| s.issues.iter().position(|i| i.number == number))
                else {
                    return Reveal::NotListed;
                };
                let row = HostingRow::Issue(index);
                if self.rows(list).contains(&row) {
                    Reveal::Row(row)
                } else {
                    Reveal::NotListed
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_carried_action_names_what_it_waits_for() {
        assert_eq!(needs(&Pending::CheckoutPr { number: 1 }), Needs::Lists);
        assert_eq!(
            needs(&Pending::Show {
                pr: true,
                number: 1
            }),
            Needs::Lists
        );
        assert_eq!(
            needs(&Pending::StartWork { branch: "x".into() }),
            Needs::Refs
        );
        assert_eq!(needs(&Pending::Link), Needs::Nothing);
    }
}
