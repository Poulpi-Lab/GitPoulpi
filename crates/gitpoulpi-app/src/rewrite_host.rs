//! The host how-to of the history rewrite workbench (S23), frontend-neutral:
//! the branches that stand in the way, whether the "How to get through"
//! button is offered, and the overlay's lines (the three ways through with
//! the exact settings page of the provider). Instructions only: nothing here
//! changes anything on the host. Painting, scrolling and the clipboard stay
//! in the frontend.

use gitpoulpi_core::domain::rewrite::{HostProtection, HowStep, Loss, Way};
use gitpoulpi_i18n::{msg::rewrite_host as h, M};

/// One line of the overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HowtoLine {
    Heading(String),
    Text(String),
    Dim(String),
    /// Link `.0` of the flat list.
    Link(usize, String),
    Gap,
}

/// A way through, as a heading.
pub fn way_label(way: Way) -> M {
    match way {
        Way::LiftProtection => h::WAY_LIFT,
        Way::NewBranchName => h::WAY_RENAME,
        Way::Recreate => h::WAY_RECREATE,
    }
}

/// One step of a way.
pub fn step_label(step: HowStep) -> M {
    match step {
        HowStep::LiftGithub => h::STEP_LIFT_GITHUB,
        HowStep::LiftGitlab => h::STEP_LIFT_GITLAB,
        HowStep::LiftAzure => h::STEP_LIFT_AZURE,
        HowStep::LiftBitbucket => h::STEP_LIFT_BITBUCKET,
        HowStep::LiftOther => h::STEP_LIFT_OTHER,
        HowStep::PushNewName => h::STEP_PUSH_NEW_NAME,
        HowStep::SwitchGithub => h::STEP_SWITCH_GITHUB,
        HowStep::SwitchGitlab => h::STEP_SWITCH_GITLAB,
        HowStep::SwitchAzure => h::STEP_SWITCH_AZURE,
        HowStep::SwitchBitbucket => h::STEP_SWITCH_BITBUCKET,
        HowStep::SwitchOther => h::STEP_SWITCH_OTHER,
        HowStep::Recreate => h::STEP_RECREATE,
    }
}

/// What recreating the repository loses.
pub fn loss_label(loss: Loss) -> M {
    match loss {
        Loss::PullRequests => h::LOSS_PULL_REQUESTS,
        Loss::Issues => h::LOSS_ISSUES,
        Loss::Forks => h::LOSS_FORKS,
        Loss::Stars => h::LOSS_STARS,
        Loss::CiSettings => h::LOSS_CI,
        Loss::Webhooks => h::LOSS_WEBHOOKS,
    }
}

/// "protected on GitHub" when the host protects `name` (short or full).
pub fn host_label(host: &HostProtection, name: &str) -> Option<String> {
    host.covers(name).then(|| h::protected_on(host.provider()))
}

/// The branches the host protects that stand in the way: the ones of the
/// preview's protected list (`protected`, full or short names), the ones a
/// push was refused for (`refused`), in that order and without repeats.
pub fn howto_branches<'a>(
    host: &HostProtection,
    protected: impl IntoIterator<Item = &'a str>,
    refused: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let short = |n: &str| n.strip_prefix("refs/heads/").unwrap_or(n).to_string();
    let mut out: Vec<String> = protected
        .into_iter()
        .filter(|name| host.covers(name))
        .map(short)
        .collect();
    for name in refused {
        let name = short(name);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Whether the "How to get through" button is offered: a branch the host
/// protects is excluded (`branches` is not empty), a push was refused by the
/// host, or the preview was refused (`refused_preview`) because every branch
/// is protected.
pub fn howto_offered(host: &HostProtection, refused_preview: bool, branches: &[String]) -> bool {
    (refused_preview && !host.patterns.is_empty()) || !branches.is_empty()
}

/// The links of the overlay, in the order they are listed.
pub fn howto_links(host: &HostProtection) -> Vec<String> {
    host.howto(&[])
        .ways
        .into_iter()
        .flat_map(|w| w.links)
        .collect()
}

/// The Refs tab's dim line when the host's protection could not be read.
pub fn unknown_line(host: &HostProtection) -> Option<String> {
    match (&host.unknown, host.asked) {
        (Some(why), true) => Some(h::refs_unknown(why)),
        _ => None,
    }
}

/// The overlay's lines. `branches` are the ones in the way (empty: the host's
/// own patterns); `wrap` breaks a text to a width in the frontend's own
/// measure.
pub fn howto_lines(
    host: &HostProtection,
    mut branches: Vec<String>,
    width: usize,
    wrap: &dyn Fn(&str, usize) -> Vec<String>,
) -> Vec<HowtoLine> {
    if branches.is_empty() {
        branches = host.patterns.clone();
    }
    let names = if branches.is_empty() {
        h::ANY_BRANCH.get().to_string()
    } else {
        branches.join(", ")
    };
    let howto = host.howto(&branches);
    let mut lines: Vec<HowtoLine> = wrap(&h::intro(&names, host.provider()), width)
        .into_iter()
        .map(HowtoLine::Text)
        .collect();
    let note = match (&host.unknown, host.asked) {
        (Some(why), true) => Some(h::unknown(why)),
        (None, false) => Some(h::NOT_ASKED.get().to_string()),
        _ => None,
    };
    if let Some(note) = note {
        lines.extend(wrap(&note, width).into_iter().map(HowtoLine::Dim));
    }
    let mut link = 0;
    for way in &howto.ways {
        lines.push(HowtoLine::Gap);
        lines.push(HowtoLine::Heading(way_label(way.way).get().to_string()));
        for step in &way.steps {
            lines.extend(
                wrap(step_label(*step).get(), width.saturating_sub(2))
                    .into_iter()
                    .map(|l| HowtoLine::Text(format!("  {l}"))),
            );
        }
        for url in &way.links {
            lines.push(HowtoLine::Link(link, url.clone()));
            link += 1;
        }
        if way.way == Way::Recreate {
            let losses: Vec<&str> = howto.losses.iter().map(|l| loss_label(*l).get()).collect();
            let text = format!("{}: {}.", h::LOSES.get(), losses.join("; "));
            lines.extend(
                wrap(&text, width.saturating_sub(2))
                    .into_iter()
                    .map(|l| HowtoLine::Dim(format!("  {l}"))),
            );
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::rewrite::HostKind;

    fn host() -> HostProtection {
        let mut host = HostProtection::new(HostKind::GitHub, "o/r", "https://github.com");
        host.asked = true;
        host.patterns = vec!["main".into()];
        host
    }

    fn naive(text: &str, _width: usize) -> Vec<String> {
        vec![text.to_string()]
    }

    #[test]
    fn the_branches_in_the_way_are_the_protected_ones_then_the_refused_pushes() {
        let host = host();
        let got = howto_branches(
            &host,
            ["refs/heads/main", "dev"],
            ["refs/heads/main", "main"],
        );
        assert_eq!(got, vec!["main".to_string()]);
        assert!(howto_offered(&host, false, &got));
        assert!(howto_offered(&host, true, &[]));
        assert!(!howto_offered(&host, false, &[]));
    }

    #[test]
    fn the_overlay_lists_each_link_once_and_in_order() {
        let host = host();
        let lines = howto_lines(&host, vec!["main".into()], 80, &naive);
        let links: Vec<usize> = lines
            .iter()
            .filter_map(|l| match l {
                HowtoLine::Link(i, _) => Some(*i),
                _ => None,
            })
            .collect();
        assert_eq!(links, (0..links.len()).collect::<Vec<_>>());
        assert_eq!(links.len(), howto_links(&host).len());
    }
}
