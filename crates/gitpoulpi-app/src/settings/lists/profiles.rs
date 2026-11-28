//! The Profiles page: the author identities (`[[profiles]]`) and the active
//! one (`general.active_profile`).

use super::{unique_id, ListItem, ListOp, ListSpec, Mark};
use crate::settings::{Control, Row, Target};
use gitpoulpi_config::Profile;
use gitpoulpi_i18n::msg::settings_profiles as t;

/// A text row of the selected profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSlot {
    Id,
    Name,
    AuthorName,
    AuthorEmail,
}

/// Profiles > General: the "Active profile" choice (option 0 is "no
/// profile", then one per profile in order).
pub fn general_rows(profiles: &[Profile], active: &str) -> Vec<Row> {
    let mut options: Vec<String> = vec![t::NO_PROFILE_OPTION.get().to_string()];
    options.extend(
        profiles
            .iter()
            .map(|p| format!("{} <{}>", p.name, p.author_email)),
    );
    let index = profiles
        .iter()
        .position(|p| p.id == active)
        .map_or(0, |i| i + 1);
    vec![Row::global(
        t::ACTIVE_PROFILE.get(),
        "general.active_profile",
        Control::Choice { options, index },
    )
    .with_help(t::ACTIVE_PROFILE_HELP.get())]
}

/// The id the "Active profile" choice at `next` stands for (empty for "no
/// profile").
pub fn active_id_for_choice(profiles: &[Profile], next: usize) -> String {
    if next == 0 {
        String::new()
    } else {
        profiles
            .get(next - 1)
            .map(|p| p.id.clone())
            .unwrap_or_default()
    }
}

/// A profile exactly as "Add" made it: removing it asks nothing.
pub fn is_pristine(p: &Profile) -> bool {
    p.name == t::NEW_PROFILE_NAME.get() && p.author_name.is_empty() && p.author_email.is_empty()
}

/// The master list.
pub fn list_spec(profiles: &[Profile], active: &str) -> ListSpec {
    let items = profiles
        .iter()
        .map(|p| {
            let mark = if p.author_email.trim().is_empty() {
                Mark::Problem(t::NO_EMAIL.get().to_string())
            } else if p.id == active {
                Mark::Active
            } else {
                Mark::None
            };
            ListItem {
                label: if p.name.trim().is_empty() {
                    p.id.clone()
                } else {
                    p.name.clone()
                },
                sub: Some(p.author_email.clone()).filter(|e| !e.is_empty()),
                mark,
                pristine: is_pristine(p),
                ..ListItem::default()
            }
        })
        .collect();
    ListSpec {
        title: t::LIST_TITLE.get().to_string(),
        items,
        duplicate: true,
        reorder: true,
        ..ListSpec::default()
    }
}

/// The rows of the selected profile (`selected` is clamped), or the "no
/// profiles yet" heading.
pub fn detail_rows(profiles: &[Profile], selected: usize) -> Vec<Row> {
    if profiles.is_empty() {
        return vec![Row::heading(t::HEADING_NO_PROFILES_YET.get())];
    }
    let index = selected.min(profiles.len() - 1);
    let p = &profiles[index];
    let text = |label: &str, value: &str, slot| {
        Row::plain(
            label,
            Control::Text(value.to_string()),
            Target::Profile(index, slot),
        )
    };
    vec![
        Row::heading(&t::editing_profile(index + 1, profiles.len())),
        text(t::PROFILE_ID.get(), &p.id, ProfileSlot::Id).with_help(t::PROFILE_ID_HELP.get()),
        text(t::PROFILE_NAME.get(), &p.name, ProfileSlot::Name),
        text(
            t::AUTHOR_NAME.get(),
            &p.author_name,
            ProfileSlot::AuthorName,
        ),
        text(
            t::AUTHOR_EMAIL.get(),
            &p.author_email,
            ProfileSlot::AuthorEmail,
        ),
    ]
}

/// What a list gesture changed. The frontend writes `profiles` to the
/// `[[profiles]]` array of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilesEdit {
    /// The selection after the gesture.
    pub selected: usize,
    /// The removed profile was the active one: write
    /// `general.active_profile` as empty (after the array).
    pub clear_active: bool,
    /// The row focus goes back to the first selectable one (a removal).
    pub reset_field: bool,
}

/// Applies a list gesture to `profiles`. `None`: not a gesture of this page
/// (or out of range), nothing changed and nothing to write.
pub fn apply_op(profiles: &mut Vec<Profile>, active: &str, op: &ListOp) -> Option<ProfilesEdit> {
    let len = profiles.len();
    let edit = |selected| ProfilesEdit {
        selected,
        clear_active: false,
        reset_field: false,
    };
    match *op {
        ListOp::Add(_) => {
            let id = unique_id("profile", |c| profiles.iter().any(|p| p.id == c));
            profiles.push(Profile::new(id, t::NEW_PROFILE_NAME.get()));
            Some(edit(len))
        }
        ListOp::Duplicate(i) if i < len => {
            let mut copy = profiles[i].clone();
            let stem = copy.id.clone();
            copy.id = unique_id(&stem, |c| profiles.iter().any(|p| p.id == c));
            copy.name = t::duplicate_name(&copy.name);
            profiles.insert(i + 1, copy);
            Some(edit(i + 1))
        }
        ListOp::Remove(i) if i < len => {
            let removed = profiles.remove(i);
            Some(ProfilesEdit {
                selected: i.min(len.saturating_sub(2)),
                clear_active: active == removed.id,
                reset_field: true,
            })
        }
        ListOp::Move { from, to } if from < len && to < len => {
            let item = profiles.remove(from);
            profiles.insert(to, item);
            Some(edit(to))
        }
        _ => None,
    }
}

/// Sets one text row of the profile at `index`. An empty id is refused
/// (kept as it was); the other slots take the trimmed text. Returns whether
/// a profile was there (the array is to be written either way).
pub fn set_slot(profiles: &mut [Profile], index: usize, slot: ProfileSlot, draft: &str) -> bool {
    let value = draft.trim().to_string();
    let Some(profile) = profiles.get_mut(index) else {
        return false;
    };
    match slot {
        ProfileSlot::Id if value.is_empty() => {}
        ProfileSlot::Id => profile.id = value,
        ProfileSlot::Name => profile.name = value,
        ProfileSlot::AuthorName => profile.author_name = value,
        ProfileSlot::AuthorEmail => profile.author_email = value,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<Profile> {
        vec![Profile::new("a", "A"), Profile::new("b", "B")]
    }

    #[test]
    fn add_picks_a_unique_id_and_selects_it() {
        let mut p = two();
        p[0].id = "profile".into();
        let e = apply_op(&mut p, "", &ListOp::Add(None)).unwrap();
        assert_eq!(e.selected, 2);
        assert_eq!(p[2].id, "profile-2");
    }

    #[test]
    fn remove_of_the_active_one_clears_it_and_keeps_the_selection_in_range() {
        let mut p = two();
        let e = apply_op(&mut p, "b", &ListOp::Remove(1)).unwrap();
        assert!(e.clear_active && e.reset_field);
        assert_eq!((p.len(), e.selected), (1, 0));
        assert!(apply_op(&mut p, "b", &ListOp::Remove(5)).is_none());
    }

    #[test]
    fn duplicate_and_move() {
        let mut p = two();
        let e = apply_op(&mut p, "", &ListOp::Duplicate(0)).unwrap();
        assert_eq!((e.selected, p[1].id.as_str()), (1, "a-2"));
        let e = apply_op(&mut p, "", &ListOp::Move { from: 0, to: 2 }).unwrap();
        assert_eq!((e.selected, p[2].id.as_str()), (2, "a"));
    }

    #[test]
    fn an_empty_id_is_refused_and_active_choice_maps_back() {
        let mut p = two();
        set_slot(&mut p, 0, ProfileSlot::Id, "  ");
        assert_eq!(p[0].id, "a");
        set_slot(&mut p, 0, ProfileSlot::AuthorEmail, " x@y ");
        assert_eq!(p[0].author_email, "x@y");
        assert_eq!(active_id_for_choice(&p, 0), "");
        assert_eq!(active_id_for_choice(&p, 2), "b");
        let spec = list_spec(&p, "b");
        assert_eq!(spec.items[0].mark, Mark::None);
        assert_eq!(spec.items[1].mark, Mark::Problem(t::NO_EMAIL.get().into()));
    }
}
