//! The pure rules of the tab list: which tab is current, which closes where, which tabs a close row
//! takes with it, how the next / previous commands step, and the texts of the questions. No window, no
//! daemon: everything here is tested without either.

use gitpoulpi_i18n::msg;

/// The tab on screen: the Home tab (the house, always first), the Radar tab (right after it, closable), the
/// Workspaces tab (after the Radar, closable), the Release notes tab (after those, closable) or the
/// repository tab at an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Home,
    Radar,
    /// The Workspaces tab (after the Radar, closable).
    Workspaces,
    /// The Release notes tab (after the Radar and the Workspaces, closable, open only on demand).
    Notes,
    Repo(usize),
}

impl Which {
    pub fn index(self) -> Option<usize> {
        match self {
            Which::Home | Which::Radar | Which::Workspaces | Which::Notes => None,
            Which::Repo(i) => Some(i),
        }
    }
}

/// What a close row of the tab menu closes, given the tab it was asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseKind {
    This,
    Others,
    ToTheRight,
    All,
}

/// The indices a close row closes (`count` repository tabs).
pub fn tabs_to_close(kind: CloseKind, index: usize, count: usize) -> Vec<usize> {
    match kind {
        CloseKind::This if index < count => vec![index],
        CloseKind::Others if index < count => (0..count).filter(|&i| i != index).collect(),
        CloseKind::ToTheRight if index < count => (index + 1..count).collect(),
        CloseKind::All => (0..count).collect(),
        _ => Vec::new(),
    }
}

/// Where the window goes after closing `closed` (the indices of the tabs that went, ascending, before
/// they went) while `current` was on screen, with `count` tabs before the close. A closed current tab
/// hands over to the tab to its left, else the one that took its place, else Home; any other tab keeps
/// the screen, renumbered.
pub fn after_close(current: Which, closed: &[usize], count: usize) -> Which {
    let Which::Repo(cur) = current else {
        return current;
    };
    let left = closed.iter().filter(|&&i| i < cur).count();
    let remaining = count - closed.len().min(count);
    if !closed.contains(&cur) {
        return Which::Repo(cur - left);
    }
    if remaining == 0 {
        return Which::Home;
    }
    // The tab to the left of the closed one that is still open, else the first one after it.
    let target = (0..count)
        .rev()
        .find(|i| *i < cur && !closed.contains(i))
        .or_else(|| (cur + 1..count).find(|i| !closed.contains(i)));
    match target {
        Some(t) => Which::Repo(t - closed.iter().filter(|&&i| i < t).count()),
        None => Which::Home,
    }
}

/// Next (`delta > 0`) or previous repository tab, wrapping. From Home the first (or last) tab is the
/// next one; with no repository tab there is nowhere to go.
pub fn cycle(current: Which, count: usize, delta: isize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match current {
        Which::Home | Which::Radar | Which::Workspaces | Which::Notes if delta >= 0 => 0,
        Which::Home | Which::Radar | Which::Workspaces | Which::Notes => count - 1,
        Which::Repo(i) => (i as isize + delta).rem_euclid(count as isize) as usize,
    })
}

/// The index a repository tab lands at when moved one place (`forward` is to the right); `None` at the
/// end of the row.
pub fn step(index: usize, count: usize, forward: bool) -> Option<usize> {
    if forward {
        (index + 1 < count).then_some(index + 1)
    } else {
        index.checked_sub(1)
    }
}

/// The question asked before closing one tab. It names the repository and promises the disk is
/// untouched; `busy` adds that work started on it keeps running in the daemon.
pub fn close_prompt(name: &str, last: bool, busy: bool) -> String {
    let tail = if last {
        msg::tabs::CLOSE_LAST.get()
    } else {
        ""
    };
    let mut text = msg::tabs::close_prompt(name, tail);
    if busy {
        text.push_str("\n\n");
        text.push_str(msg::desktop::CLOSE_BUSY.get());
    }
    text
}

/// The question asked before closing several tabs at once.
pub fn close_many_prompt(names: &[String], busy: bool) -> String {
    use msg::menu_repo as m;
    let listed = match names {
        [] => String::new(),
        [one] => m::name_one(one),
        [a, b] => m::names_two(a, b),
        [a, b, rest @ ..] => m::names_more(rest.len() as u64, a, b),
    };
    let mut text = m::close_prompt(names.len() as u64, listed);
    if busy {
        text.push_str("\n\n");
        text.push_str(msg::desktop::CLOSE_BUSY.get());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_rows_take_the_tabs_the_terminal_ui_takes() {
        assert_eq!(tabs_to_close(CloseKind::This, 1, 4), [1]);
        assert_eq!(tabs_to_close(CloseKind::Others, 1, 4), [0, 2, 3]);
        assert_eq!(tabs_to_close(CloseKind::ToTheRight, 1, 4), [2, 3]);
        assert!(tabs_to_close(CloseKind::ToTheRight, 3, 4).is_empty());
        assert_eq!(tabs_to_close(CloseKind::All, 0, 3), [0, 1, 2]);
        assert!(tabs_to_close(CloseKind::This, 9, 4).is_empty());
    }

    #[test]
    fn closing_the_current_tab_goes_left_then_right_then_home() {
        assert_eq!(after_close(Which::Repo(2), &[2], 4), Which::Repo(1));
        assert_eq!(after_close(Which::Repo(0), &[0], 3), Which::Repo(0));
        assert_eq!(after_close(Which::Repo(0), &[0], 1), Which::Home);
        // Closing the others keeps the current tab, renumbered.
        assert_eq!(after_close(Which::Repo(2), &[0, 1, 3], 4), Which::Repo(0));
        // Closing to the right of a tab keeps it.
        assert_eq!(after_close(Which::Repo(1), &[2, 3], 4), Which::Repo(1));
        // Closing every tab, or one while on Home.
        assert_eq!(after_close(Which::Repo(1), &[0, 1, 2], 3), Which::Home);
        assert_eq!(after_close(Which::Home, &[1], 3), Which::Home);
        // The Radar tab keeps the screen while repository tabs close.
        assert_eq!(after_close(Which::Radar, &[0, 1], 3), Which::Radar);
        assert_eq!(
            after_close(Which::Workspaces, &[0, 1], 3),
            Which::Workspaces
        );
        // The current tab and its left neighbour both close: the next open one on the left is taken.
        assert_eq!(after_close(Which::Repo(2), &[1, 2], 4), Which::Repo(0));
        // Everything on the left closes with it: the one that took its place.
        assert_eq!(after_close(Which::Repo(1), &[0, 1], 4), Which::Repo(0));
    }

    #[test]
    fn next_and_previous_wrap_and_start_from_home() {
        assert_eq!(cycle(Which::Repo(2), 3, 1), Some(0));
        assert_eq!(cycle(Which::Repo(0), 3, -1), Some(2));
        assert_eq!(cycle(Which::Home, 3, 1), Some(0));
        assert_eq!(cycle(Which::Home, 3, -1), Some(2));
        assert_eq!(cycle(Which::Home, 0, 1), None);
    }

    #[test]
    fn a_move_stops_at_the_ends() {
        assert_eq!(step(0, 3, false), None);
        assert_eq!(step(2, 3, true), None);
        assert_eq!(step(1, 3, true), Some(2));
        assert_eq!(step(1, 3, false), Some(0));
    }

    #[test]
    fn the_close_questions_name_the_tabs_and_the_running_work() {
        let one = close_prompt("alpha", true, false);
        assert!(one.contains("alpha") && one.contains("last tab"));
        assert!(!one.contains(msg::desktop::CLOSE_BUSY.get()));
        assert!(close_prompt("alpha", false, true).contains(msg::desktop::CLOSE_BUSY.get()));
        let many = close_many_prompt(&["a".into(), "b".into(), "c".into()], false);
        assert!(many.contains("'a'") && many.contains('3'));
    }
}
