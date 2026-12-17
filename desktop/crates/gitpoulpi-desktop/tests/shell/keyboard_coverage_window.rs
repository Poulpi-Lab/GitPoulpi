//! Keyboard coverage: every action of the shared registry that is not terminal-only is reachable by its
//! default chord on the desktop. Layer one (no window): the chord can be typed, and in its own context
//! it resolves to exactly that action. Layer two (a real window): the chord pressed with the keyboard in
//! the pane of its context runs the action through the dispatcher.

use crate::commit_ops_common::{open_log, repo_with_side, run, wait_until};
use gitpoulpi_app::features::offered;
use gitpoulpi_app::keymap::chord::{Key, KeyChord};
use gitpoulpi_app::keymap::{Action, Ctx, Keymap, STATIC_ACTIONS};
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::commands::exec::DispatchLog;
use gitpoulpi_desktop::commands::keys::{begin_prefix, chord_of, resolve, Resolved};
use gitpoulpi_desktop::commands::Command;
use gpui_kit::{AppContext as _, Focusable as _, Keystroke, TestAppContext};

/// The GPUI keystroke a keyboard sends for `chord`.
pub fn keystroke_of(chord: KeyChord) -> Keystroke {
    let mut s = String::new();
    if chord.mods.ctrl {
        s.push_str("ctrl-");
    }
    if chord.mods.alt {
        s.push_str("alt-");
    }
    if chord.mods.shift {
        s.push_str("shift-");
    }
    let key = match chord.key {
        Key::Char(c) => c.to_string(),
        Key::Enter => "enter".into(),
        Key::Esc => "escape".into(),
        Key::Tab => "tab".into(),
        Key::BackTab => {
            if !chord.mods.shift {
                s.push_str("shift-");
            }
            "tab".into()
        }
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Insert => "insert".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::F(n) => format!("f{n}"),
        Key::Space => "space".into(),
        Key::Menu => "menu".into(),
    };
    s.push_str(&key);
    let text: &'static str = Box::leak(s.into_boxed_str());
    let mut ks = Keystroke::parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    // A keyboard also reports what the key types.
    if let Key::Char(c) = chord.key {
        if !chord.mods.ctrl && !chord.mods.alt {
            let typed = if chord.mods.shift && c.is_alphabetic() {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            };
            ks.key_char = Some(typed);
        }
    }
    ks
}

/// Every (action, context, id, chord) of the registry the desktop offers.
pub fn offered_chords() -> Vec<(Action, Ctx, &'static str, KeyChord)> {
    let mut out = Vec::new();
    for def in STATIC_ACTIONS {
        if def.surface.terminal_only_reason().is_some() || !offered(def.requires) {
            continue;
        }
        for text in def.defaults {
            let chord =
                KeyChord::parse(text).unwrap_or_else(|e| panic!("{}: {text}: {e}", def.static_id));
            out.push((def.action, def.ctx, def.static_id, chord));
        }
    }
    out
}

/// What `action`'s default chord runs: its own action, except the undo offer's `Alt+Shift+Z`, which opens
/// the Undo history as in the terminal UI (`event_loop/input/keys_normal.rs:130` tests the history's
/// lenient chord first, and `Alt+Z` is a subset of `Alt+Shift+Z`).
fn runs(action: Action) -> Action {
    if action == Action::GlobalUndoOffer {
        Action::GlobalUndoHistory
    } else {
        action
    }
}

#[test]
fn every_default_chord_can_be_typed_and_resolves_to_its_action() {
    let km = Keymap::defaults();
    let mut problems = Vec::new();
    for (action, ctx, id, chord) in offered_chords() {
        let ks = keystroke_of(chord);
        let Some(typed) = chord_of(&ks) else {
            problems.push(format!("{id} {chord}: the keystroke has no chord form"));
            continue;
        };
        // The Log's column mode spells its previous-column key Shift+BackTab; a keyboard sends Shift+Tab, which
        // `resolve` turns into it in that mode.
        let want = if chord.key == Key::BackTab {
            KeyChord::new(
                gitpoulpi_app::keymap::chord::Mods {
                    shift: true,
                    ..chord.mods
                },
                Key::Tab,
            )
        } else {
            chord
        };
        if typed != want.class() {
            problems.push(format!("{id} {chord}: typed as {typed}"));
            continue;
        }
        let found = match ctx {
            Ctx::GitPrefix | Ctx::NavPrefix => km.action_for(ctx, typed),
            _ => match resolve(&km, ctx, typed) {
                Resolved::Command(a) => Some(a),
                Resolved::Nothing => None,
            },
        };
        if found != Some(runs(action)) {
            problems.push(format!("{id} {chord}: resolves to {found:?}"));
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// Presses `chord` with the keyboard where it is and returns the commands that reached the dispatcher.
fn press_chord(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    chord: KeyChord,
) -> Vec<Command> {
    let seen = cx.update(|cx| cx.global::<DispatchLog>().seen.clone());
    seen.borrow_mut().clear();
    let ks = keystroke_of(chord);
    cx.update_window(window, |_, w, cx| w.dispatch_keystroke(ks, cx))
        .unwrap();
    cx.run_until_parked();
    let out = seen.borrow().clone();
    out
}

/// Which pane has the keyboard, then every chord of the registry that belongs to that pane (or to no pane:
/// `global`, `palette`) pressed there reaches the dispatcher as its own action; the two prefix chords lead
/// to the second keys of `git_prefix` and `nav_prefix`.
#[gpui_kit::test]
fn every_default_chord_pressed_in_its_pane_runs_its_action(cx: &mut TestAppContext) {
    let repo = repo_with_side();
    // A change in the working tree: the right pane shows it and its file opens in the diff.
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    let (window, ws) = open_log(cx, &repo, 3);
    cx.update(|cx| {
        cx.set_global(DispatchLog {
            seen: Default::default(),
            dry: true,
        })
    });
    let mut problems = Vec::new();
    let mut checked = 0usize;
    for pane in [Ctx::Log, Ctx::Refs, Ctx::Status, Ctx::Diff] {
        if pane == Ctx::Diff {
            // Open the file's diff for real (the recorder lets commands through for a moment).
            cx.update(|cx| cx.global_mut::<DispatchLog>().dry = false);
            wait_until(cx, "the working changes", |cx| {
                ws.read_with(cx, |ws, cx| {
                    ws.right.read(cx).section_len(StatusSection::Unstaged) == 1
                        && ws.right.read(cx).shows_working_changes()
                })
            });
            ws.update(cx, |ws, cx| {
                ws.right.update(cx, |r, cx| {
                    r.click_row(
                        StatusSection::Unstaged,
                        0,
                        gpui_kit::Modifiers::default(),
                        cx,
                    )
                })
            });
            run(cx, window, "status.open_diff");
            wait_until(cx, "the diff", |cx| {
                ws.read_with(cx, |ws, _| ws.diff_is_open())
            });
            cx.update(|cx| cx.global_mut::<DispatchLog>().dry = true);
        }
        cx.update_window(window, |_, w, cx| {
            ws.update(cx, |ws, cx| match pane {
                Ctx::Refs => ws.refs.read(cx).focus_handle(cx).focus(w, cx),
                Ctx::Status => ws.right.read(cx).focus_handle(cx).focus(w, cx),
                Ctx::Diff => ws.diff.read(cx).focus_handle(cx).focus(w, cx),
                _ => ws.log.read(cx).focus_handle(cx).focus(w, cx),
            })
        })
        .unwrap();
        cx.run_until_parked();
        let state = cx
            .update_window(window, |_, w, cx| {
                gitpoulpi_desktop::commands::context::window_state(w, cx).pane
            })
            .unwrap();
        // The right pane is the Status (working changes) or, while a commit is selected, its files.
        let pane = if pane == Ctx::Status {
            assert!(matches!(state, Ctx::Status | Ctx::LogFiles), "{state:?}");
            state
        } else {
            assert_eq!(state, pane, "the keyboard is in the {pane:?} pane");
            pane
        };
        for (action, ctx, id, chord) in offered_chords() {
            let own = ctx == pane;
            let shared = matches!(ctx, Ctx::Global | Ctx::Palette);
            if !(own || (shared && pane == Ctx::Log)) {
                continue;
            }
            // Alt+K is the palette's own key: the open palette takes it (a picker, not a pane).
            if matches!(
                action,
                Action::GlobalQuit | Action::PaletteConfigureShortcut
            ) {
                continue;
            }
            checked += 1;
            let seen = press_chord(cx, window, chord);
            if seen != vec![Command::Action(runs(action))] {
                problems.push(format!("[{pane:?}] {id} {chord}: dispatched {seen:?}"));
            }
        }
    }
    // The second keys of the two prefixes.
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.log.read(cx).focus_handle(cx).focus(w, cx))
    })
    .unwrap();
    for (action, ctx, id, chord) in offered_chords() {
        if !matches!(ctx, Ctx::GitPrefix | Ctx::NavPrefix) {
            continue;
        }
        checked += 1;
        cx.update(|cx| begin_prefix(ctx, cx));
        let seen = press_chord(cx, window, chord);
        if seen != vec![Command::Action(action)] {
            problems.push(format!("[{ctx:?}] {id} {chord}: dispatched {seen:?}"));
        }
    }
    assert!(
        problems.is_empty(),
        "{} of {checked} chords did something else:\n{}",
        problems.len(),
        problems.join("\n")
    );
    assert!(checked > 100, "only {checked} chords were pressed");
}
