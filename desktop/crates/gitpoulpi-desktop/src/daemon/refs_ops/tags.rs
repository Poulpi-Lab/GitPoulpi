//! Tags: where a tag lives, the delete question, pushing, and the qualified spelling.

use super::*;

// -- tags -------------------------------------------------------------------------------------------

/// The remote tags go to: `origin`, else the only remote.
pub fn default_remote(snap: &Snapshot) -> Option<String> {
    let remotes = snap.remote_names();
    if remotes.iter().any(|r| r == "origin") {
        return Some("origin".into());
    }
    (remotes.len() == 1).then(|| remotes[0].clone())
}

/// Push one tag to the default remote.
pub fn push_tag_plan(snap: &Snapshot, name: &str) -> Plan {
    match default_remote(snap) {
        Some(remote) => {
            let said = msg::menu_ref::pushing(name, &remote);
            Plan::submit(
                Action::TagPush {
                    remote,
                    selection: TagSelection::Named(vec![name.to_string()]),
                },
                said,
            )
        }
        None => Plan::Say(msg::input::NO_DEFAULT_REMOTE.get().to_string()),
    }
}

/// Push every tag no remote has.
pub fn push_all_tags_plan(snap: &Snapshot) -> Plan {
    match default_remote(snap) {
        Some(remote) => Plan::submit(
            Action::TagPush {
                remote: remote.clone(),
                selection: TagSelection::AllUnpushed,
            },
            msg::menu_ref::pushing(msg::menu_ref::PUSH_ALL_TAGS.get(), &remote),
        ),
        None => Plan::Say(msg::input::NO_DEFAULT_REMOTE.get().to_string()),
    }
}

/// The remote a "tag that differs" action runs against: the default remote when the tag differs on it,
/// else the first remote it differs on.
/// The remote a "take" or "force push" row names: the `at`th of the remotes that differ (the row of a menu
/// that lists one pair per remote), else the default remote when it differs, else the first.
fn differing_remote_at(snap: &Snapshot, name: &str, at: Option<usize>) -> Option<String> {
    let on = snap.tag_place(name).differs_on;
    if let Some(at) = at {
        return on.get(at).cloned();
    }
    match default_remote(snap) {
        Some(d) if on.contains(&d) => Some(d),
        _ => on.into_iter().next(),
    }
}

/// "Fetch this tag": downloads a remote-only tag from the default remote when it has it, else the first
/// remote that has it.
pub fn tag_fetch_plan(snap: &Snapshot, name: &str) -> Plan {
    let remotes = snap.tag_place(name).remotes;
    let remote = match default_remote(snap) {
        Some(d) if remotes.contains(&d) => Some(d),
        _ => remotes.into_iter().next(),
    };
    match remote {
        Some(remote) => {
            let said = msg::tag_where::msg_fetching(name, &remote);
            Plan::submit(
                Action::TagFetch {
                    remote,
                    name: name.to_string(),
                },
                said,
            )
        }
        None => Plan::Say(msg::input::no_remote_has(name)),
    }
}

/// "Use the remote's version": moves the local tag to what the remote has (from the mirror, no network).
pub fn tag_take_remote_plan(snap: &Snapshot, name: &str) -> Plan {
    tag_take_remote_plan_at(snap, name, None)
}

/// [`tag_take_remote_plan`] for the `at`th differing remote (the menu's row for it).
pub fn tag_take_remote_plan_at(snap: &Snapshot, name: &str, at: Option<usize>) -> Plan {
    match differing_remote_at(snap, name, at) {
        Some(remote) => Plan::submit(
            Action::TagTakeRemote {
                remote,
                name: name.to_string(),
            },
            msg::tag_where::msg_taking_remote(name),
        ),
        None => Plan::Say(msg::tag_where::msg_not_differing(name)),
    }
}

/// "Force push the tag": replaces the remote's tag for everyone, so it asks first.
pub fn tag_force_push_plan(snap: &Snapshot, name: &str) -> Plan {
    tag_force_push_plan_at(snap, name, None)
}

/// [`tag_force_push_plan`] for the `at`th differing remote (the menu's row for it).
pub fn tag_force_push_plan_at(snap: &Snapshot, name: &str, at: Option<usize>) -> Plan {
    match differing_remote_at(snap, name, at) {
        Some(remote) => Plan::Confirm {
            title: msg::tag_where::confirm_force_push(name, &remote),
            lines: Vec::new(),
            confirm: msg::confirm_button::FORCE_PUSH.get().to_string(),
            danger: true,
            said: msg::menu_ref::pushing(name, &remote),
            action: Action::TagForcePush {
                remote,
                name: name.to_string(),
            },
        },
        None => Plan::Say(msg::tag_where::msg_not_differing(name)),
    }
}

/// Move tag `name` to `commit`: at once when it is a fast-forward (or the loaded graph cannot tell),
/// after a question when the tag would no longer be an ancestor, nothing when it is already there.
pub fn tag_move_plan(
    snap: &Snapshot,
    name: &str,
    commit: Oid,
    graph: Option<&gitpoulpi_core::domain::CommitGraph>,
) -> Plan {
    use gitpoulpi_app::ref_rules::{ff_verdict, FfVerdict};
    let Some(tag) = snap.refs.iter().find(|r| r.tag_name() == Some(name)) else {
        return Plan::Say(msg::git_actions::gone(name, ""));
    };
    let verdict = graph.map_or(FfVerdict::Unknown, |g| ff_verdict(g, tag.target, commit));
    let label = gitpoulpi_core::domain::short(commit);
    let remotes = snap.tag_place(name).remotes;
    let moving = |force: bool| Action::TagMove {
        name: name.to_string(),
        target: commit,
        force,
        target_label: label.clone(),
        remotes: remotes.clone(),
    };
    match verdict {
        FfVerdict::AlreadyThere => Plan::Say(msg::input::nothing_to_do(name, &label)),
        FfVerdict::Ahead | FfVerdict::Diverged => Plan::Confirm {
            title: msg::menu_drop::confirm_move_not_ff(name, &label),
            lines: Vec::new(),
            confirm: msg::confirm_button::MOVE_TAG.get().to_string(),
            danger: false,
            said: msg::menu_drop::moving_tag(name, &label),
            action: moving(true),
        },
        FfVerdict::Possible | FfVerdict::Unknown => {
            Plan::submit(moving(false), msg::menu_drop::moving_tag(name, &label))
        }
    }
}

/// `refs/heads/main` from a target.
pub fn qualified_ref_name(target: &RefTarget) -> Option<String> {
    let name = target.name();
    match target {
        RefTarget::Local(_) => Some(format!("refs/heads/{name}")),
        RefTarget::Remote(_) => Some(format!("refs/remotes/{name}")),
        RefTarget::Tag(_) => Some(format!("refs/tags/{name}")),
        _ => None,
    }
}
