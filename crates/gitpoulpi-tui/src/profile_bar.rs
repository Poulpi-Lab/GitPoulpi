//! The toolbar's per-repository profile combobox: which `[[profiles]]` entry
//! signs this repository's commits.
//!
//! Shown only with two or more profiles (or when a workspace's default profile
//! applies). The first row, "Default", inherits: the active workspace's
//! profile when the repository is one of its members, else
//! `general.active_profile`; the others pick one by id. The choice is stored
//! in the repository's own state (`RepoPreferences::profile`), so it follows
//! the repository and never the machine's global default.
//!
//! **Who wins**: the by-hand choice of this repository, then the active
//! workspace's profile (the repository must be in it), then the global
//! default. The field says which one it is: "Work - from workspace Acme".
//!
//! Like `open_in_bar` this is process-wide state (the window restarts on every
//! tab switch) and the popup is modal while open: it owns the keyboard and the
//! mouse, and its rows lead the frame's hit list. The keyboard twin is the
//! palette's `Repository: Change Profile...` ([`open`]).

use std::path::Path;
use std::sync::Mutex;

use crossterm::event::{KeyEvent, MouseEvent};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Frame;

use crate::chrome::HitTarget;
use crate::combo::{Combo, ComboOption, ComboOutcome};
use crate::display_width;
use gitpoulpi_config::{Config, Profile};
use gitpoulpi_link::profile_choice::{self, ProfileChoice};

/// The widest the field gets, in cells.
const MAX_FIELD: u16 = 40;

#[derive(Default)]
struct State {
    /// The resolution's inputs (`gitpoulpi_link::profile_choice`).
    choice: ProfileChoice,
    /// What `load_repo` was given, so a workspace change can re-resolve.
    session: String,
    repo_root: Option<std::path::PathBuf>,
    popup: Option<Combo>,
    anchor: Option<Rect>,
}

static STATE: Mutex<State> = Mutex::new(State {
    choice: ProfileChoice {
        profiles: Vec::new(),
        global: String::new(),
        repo: None,
        workspace: None,
    },
    session: String::new(),
    repo_root: None,
    popup: None,
    anchor: None,
});

/// Where the profile in effect comes from.
#[cfg(test)]
pub(crate) use gitpoulpi_link::profile_choice::Source;

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

impl State {
    fn options(&self) -> Vec<ComboOption> {
        self.choice
            .options()
            .into_iter()
            .map(|(label, value)| ComboOption::new(label, value))
            .collect()
    }
}

/// Publishes the profiles and the global default (startup and every live
/// settings change). Republishes the commit author.
pub(crate) fn install(config: &Config) {
    with(|s| {
        s.choice.profiles = config.profiles.clone();
        s.choice.global = config.general.active_profile.clone();
    });
    crate::live_settings::publish_author(effective());
}

/// Reads this repository's stored choice and the active workspace's default
/// (the window's startup).
pub(crate) fn load_repo(repo_root: &Path, session: &str) {
    let choice = profile_choice::stored(repo_root);
    with(|s| {
        s.choice.repo = choice;
        s.session = session.to_string();
        s.repo_root = Some(repo_root.to_path_buf());
    });
    refresh_workspace();
}

/// Re-reads which workspace is active and whether this repository is in it
/// (startup, and whenever a workspace changed), then republishes the commit
/// author.
pub(crate) fn refresh_workspace() {
    let (session, root) = with(|s| (s.session.clone(), s.repo_root.clone()));
    let workspace = match root {
        Some(root) if !session.is_empty() => crate::workspace_ui::store::active(&session)
            .filter(|w| w.contains(&root))
            .map(|w| (w.name, w.profile)),
        _ => None,
    };
    with(|s| s.choice.workspace = workspace);
    crate::live_settings::publish_author(effective());
}

/// Where the profile in effect comes from.
#[cfg(test)]
pub(crate) fn source() -> Source {
    with(|s| s.choice.resolved().1)
}

/// The profile this repository's commits use, if any.
pub(crate) fn effective() -> Option<Profile> {
    with(|s| s.choice.effective().cloned())
}

/// Two profiles or more, or a workspace's default is in effect: the combobox
/// is worth showing.
pub(crate) fn visible() -> bool {
    with(|s| s.choice.visible())
}

/// Cells the field takes: the longest label, the field's padding and arrow.
pub(crate) fn field_width() -> u16 {
    with(|s| {
        let widest = s
            .options()
            .iter()
            .map(|o| display_width(&o.label))
            .max()
            .unwrap_or(0) as u16;
        (widest + 4).min(MAX_FIELD)
    })
}

/// Paints the field into `rect` and remembers it as the popup's anchor.
pub(crate) fn render_field(buf: &mut Buffer, rect: Rect, hovered: bool) {
    let (label, open) = with(|s| {
        (
            s.choice.shown_label(),
            s.popup.as_ref().is_some_and(Combo::is_open),
        )
    });
    let mut field = Combo::new(&label);
    field.set_options(vec![ComboOption::plain(label.clone())]);
    field.select(Some(label));
    field.render_field(buf, rect, open, hovered);
    with(|s| s.anchor = Some(rect));
}

pub(crate) fn is_open() -> bool {
    with(|s| s.popup.as_ref().is_some_and(Combo::is_open))
}

/// Opens the popup on the repository's current choice.
pub(crate) fn open() {
    with(|s| {
        let mut combo = Combo::new("");
        combo.set_options(s.options());
        combo.select(Some(s.choice.selected_value()));
        combo.open();
        s.popup = Some(combo);
    });
}

fn settle(slot: &mut Option<Combo>, outcome: ComboOutcome) -> Option<String> {
    let pick = match outcome {
        ComboOutcome::Picked(value) | ComboOutcome::Custom(value) => Some(value),
        _ => None,
    };
    if slot.as_ref().is_some_and(|c| !c.is_open()) {
        *slot = None;
    }
    pick
}

/// A key while the popup is open (it swallows them all). `Some(id)` is a
/// pick: `""` is the default row.
pub(crate) fn on_key(key: KeyEvent) -> Option<String> {
    with(|s| {
        let outcome = s.popup.as_mut()?.on_key(key);
        settle(&mut s.popup, outcome)
    })
}

/// A mouse event while the popup is open (it swallows them all).
pub(crate) fn on_mouse(mouse: MouseEvent) -> Option<String> {
    with(|s| {
        let outcome = s.popup.as_mut()?.on_mouse(mouse);
        settle(&mut s.popup, outcome)
    })
}

pub(crate) fn paste(text: &str) {
    with(|s| {
        if let Some(combo) = s.popup.as_mut() {
            combo.paste(text);
        }
    });
}

/// Paints the open popup and puts its rows, then the whole popup, at the
/// front of `hits`.
pub(crate) fn render_popup(
    frame: &mut Frame,
    hovered_row: Option<usize>,
    hits: &mut Vec<(Rect, HitTarget)>,
) {
    let bounds = frame.area();
    with(|s| {
        let (Some(anchor), Some(combo)) = (s.anchor, s.popup.as_mut()) else {
            return;
        };
        combo.set_anchor(anchor);
        combo.set_hover(hovered_row);
        combo.render_popup(frame.buffer_mut(), bounds);
        let mut front: Vec<(Rect, HitTarget)> = combo
            .item_rects()
            .into_iter()
            .map(|(rect, row)| (rect, HitTarget::ProfileItem(row)))
            .collect();
        let popup = combo.popup_rect();
        if popup.width > 0 {
            front.push((popup, HitTarget::ProfilePopup));
        }
        hits.splice(0..0, front);
    });
}

/// What choosing a row did.
pub(crate) struct Chosen {
    /// The status line's answer.
    pub(crate) message: String,
    /// The identity to offer writing into the repository's git config, when
    /// the chosen profile has a complete one.
    pub(crate) identity: Option<(String, String)>,
}

/// Stores a pick (`""` = default) in the repository's state and republishes
/// the commit author. `Err` is the status line's complaint.
pub(crate) fn choose(repo_root: &Path, id: &str) -> Result<Chosen, String> {
    let choice = (!id.is_empty()).then(|| id.to_string());
    profile_choice::store(repo_root, choice.as_deref())?;
    with(|s| s.choice.repo = choice.clone());
    crate::live_settings::publish_author(effective());
    let profile = effective();
    let identity = profile_choice::identity_of(profile.as_ref());
    let message = profile_choice::chosen_message(choice.as_deref(), profile.as_ref());
    Ok(Chosen { message, identity })
}

/// The tooltip of the field.
pub(crate) fn tooltip() -> &'static str {
    profile_choice::tooltip()
}

/// The name a status line gives the profile now in effect.
pub(crate) fn effective_name() -> Option<String> {
    effective().map(|p| p.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state is process-wide: tests that set it take turns.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn config(active: &str) -> Config {
        let mut c = Config {
            profiles: vec![Profile::new("home", "Home"), Profile::new("work", "Work")],
            ..Config::default()
        };
        c.general.active_profile = active.into();
        c
    }

    /// The resolution itself is tested in `gitpoulpi_link::profile_choice`;
    /// this checks the window's process-wide state feeds it.
    #[test]
    fn the_process_wide_state_resolves_and_shows_the_field() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install(&config("home"));
        with(|s| s.choice.repo = Some("work".into()));
        assert_eq!(
            (effective().unwrap().id, source()),
            ("work".into(), Source::Repository)
        );
        with(|s| s.choice.repo = None);
        assert!(visible());
        install(&Config::default());
        assert!(!visible());
        assert!(effective().is_none());
    }
}
