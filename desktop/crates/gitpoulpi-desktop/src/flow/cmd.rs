//! What the Flow commands need and show: why one does nothing right now (the palette dims it and says
//! so), the rows of the `Flow` menu, and the generated `Flow: Start <Type>...` and `Flow: New <Type>
//! Issue...` palette rows (one pair per topic type of the repository's workflow). The terminal UI's
//! `flow::cmd` and `palette::flow` are the reference; the commands themselves are run by
//! `commands::flow_ops`.

use std::sync::Mutex;

use gitpoulpi_app::palette::vocab::flow::FlowCmd;
use gitpoulpi_app::palette::{PaletteCommand, PaletteEntry, Surface};
use gitpoulpi_core::workflow::BranchKind;
use gitpoulpi_i18n::msg::flow as msg;

use super::store;

/// Why `cmd` does nothing right now (`None`: it can run).
pub fn unavailable(cmd: FlowCmd) -> Option<&'static str> {
    if cmd == FlowCmd::Settings {
        return None;
    }
    if cmd == FlowCmd::Resume {
        return (!gitpoulpi_link::flow::daemon::has_stopped())
            .then_some(msg::WHY_NOTHING_STOPPED.get());
    }
    let Some(view) = store::configured() else {
        return Some(msg::WHY_NOT_CONFIGURED.get());
    };
    let head = view
        .report
        .branches
        .iter()
        .find(|b| b.is_head && b.remote.is_none());
    match cmd {
        FlowCmd::Menu | FlowCmd::StartAny | FlowCmd::ToggleGrouping | FlowCmd::Settings => None,
        FlowCmd::Resume | FlowCmd::NewIssueAny | FlowCmd::PickUp => None,
        FlowCmd::NewIssue(i) | FlowCmd::Start(i) => {
            (usize::from(i) >= view.topics().len()).then_some(msg::WHY_NO_SUCH_TYPE.get())
        }
        FlowCmd::Finish => match head {
            Some(b) if b.kind == BranchKind::Topic => None,
            Some(_) => Some(msg::WHY_NOT_A_TOPIC.get()),
            None => Some(msg::WHY_NO_BRANCH.get()),
        },
        FlowCmd::Sync => match head {
            Some(b) if b.parent.is_some() => None,
            Some(_) => Some(msg::WHY_NO_PARENT.get()),
            None => Some(msg::WHY_NO_BRANCH.get()),
        },
        FlowCmd::Promote => {
            let any = view
                .report
                .workflow
                .bases
                .iter()
                .any(|b| b.environment && b.parent.is_some());
            (!any).then_some(msg::WHY_NO_ENVIRONMENT.get())
        }
        FlowCmd::SetParent => head.is_none().then_some(msg::WHY_NO_BRANCH.get()),
    }
}

/// The rows of the `Flow` menu: `(label, command)`.
pub fn menu_rows() -> Vec<(String, FlowCmd)> {
    let Some(view) = store::configured() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (i, topic) in view.topics().iter().enumerate() {
        if let Ok(i) = u8::try_from(i) {
            rows.push((msg::start_type(topic.display_label()), FlowCmd::Start(i)));
        }
    }
    for (i, topic) in view.topics().iter().enumerate() {
        if let Ok(i) = u8::try_from(i) {
            rows.push((
                msg::issue_menu_new(topic.display_label()),
                FlowCmd::NewIssue(i),
            ));
        }
    }
    rows.push((msg::ISSUE_MENU_PICK_UP.get().into(), FlowCmd::PickUp));
    rows.push((msg::MENU_FINISH.get().into(), FlowCmd::Finish));
    rows.push((msg::MENU_SYNC.get().into(), FlowCmd::Sync));
    if view
        .report
        .workflow
        .bases
        .iter()
        .any(|b| b.environment && b.parent.is_some())
    {
        rows.push((msg::MENU_PROMOTE.get().into(), FlowCmd::Promote));
    }
    rows.push((msg::MENU_SET_PARENT.get().into(), FlowCmd::SetParent));
    if gitpoulpi_link::flow::daemon::has_stopped() {
        rows.push((msg::MENU_RESUME.get().into(), FlowCmd::Resume));
    }
    rows.push((
        if store::plain() {
            msg::MENU_GROUP_ON.get().into()
        } else {
            msg::MENU_GROUP_OFF.get().into()
        },
        FlowCmd::ToggleGrouping,
    ));
    rows.push((msg::MENU_SETTINGS.get().into(), FlowCmd::Settings));
    rows
}

type Key = (u64, u8, bool, Vec<String>);

static MODEL: Mutex<Option<(Key, &'static [PaletteEntry])>> = Mutex::new(None);

fn labels() -> Vec<String> {
    store::configured()
        .map(|v| {
            v.topics()
                .iter()
                .map(|t| t.display_label().to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// A hash of what the generated rows depend on besides the language: the palette's cache keys on it, so
/// editing the types refreshes the rows.
pub fn signature() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    labels().hash(&mut h);
    h.finish()
}

/// The `Flow: Start <Type>...` and `Flow: New <Type> Issue...` rows of the current workflow, in the
/// current language (none without a workflow). The rows are `&'static` like the catalogue's, so their text
/// is leaked: once per (language, set of type labels).
pub fn entries() -> &'static [PaletteEntry] {
    let labels = labels();
    if labels.is_empty() {
        return &[];
    }
    let key: Key = (
        gitpoulpi_i18n::epoch(),
        gitpoulpi_i18n::current() as u8,
        gitpoulpi_i18n::git_terms_translated(),
        labels.clone(),
    );
    let mut slot = MODEL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, built)) = slot.as_ref() {
        if *k == key {
            return built;
        }
    }
    let built: Vec<PaletteEntry> = labels
        .iter()
        .enumerate()
        .flat_map(|(i, label)| {
            let Ok(i) = u8::try_from(i) else {
                return Vec::new();
            };
            let english = |f: fn(&str) -> String| {
                gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, || f(label))
            };
            vec![
                PaletteEntry {
                    label: msg::PALETTE_START,
                    shortcut: "",
                    hint: None,
                    command: PaletteCommand::Flow(FlowCmd::Start(i)),
                    requires: None,
                    text: Some(leak(msg::palette_start_type(label))),
                    text_en: Some(leak(english(|l| msg::palette_start_type(l)))),
                    surface: Surface::Any,
                },
                PaletteEntry {
                    label: msg::ISSUE_PALETTE_NEW,
                    shortcut: "",
                    hint: None,
                    command: PaletteCommand::Flow(FlowCmd::NewIssue(i)),
                    requires: None,
                    text: Some(leak(msg::issue_palette_new_type(label))),
                    text_en: Some(leak(english(|l| msg::issue_palette_new_type(l)))),
                    surface: Surface::Any,
                },
            ]
        })
        .collect();
    let built: &'static [PaletteEntry] = Box::leak(built.into_boxed_slice());
    *slot = Some((key, built));
    built
}
