//! The toolbar, as the terminal UI draws it (`ui.toolbar_position` / `ui.toolbar_align`): Undo, Redo, Pull,
//! Push, Branch, Tag, Stash, Pop, LFS and Flow (when they apply) and Search, each with its hover tooltip and
//! key. Undo, Pull and Push are split buttons (the button and a `▾` of its own). A button that cannot run
//! now is dimmed but still answers a click (the status line says why). When the buttons do not fit, the
//! least important go behind a `...` button, which lists them (and the arrows of the split ones) in a menu;
//! nothing disappears.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_config::{ToolbarAlign, ToolbarPosition};
use gitpoulpi_core::domain::{Direction, JournalState};
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::workspace::transfer_menu::Menu;
use super::workspace::{fit_bar, Fit, Workspace};
use crate::commands;
use crate::hosting::chip::ToolbarChip;
use crate::hosting::HostingAct;
use crate::prefs::PrefsStore;
use crate::theme::Skin;
use crate::util::grab::Grab as _;

/// The terminal UI's glyph of a button: the `...` menu lists the buttons as text (`⇧ Push`).
fn glyph_of(id: &str) -> &'static str {
    match id {
        "tb-undo" => "\u{21B6}",
        "tb-redo" => "\u{21B7}",
        "tb-pull" => "\u{21E9}",
        "tb-push" => "\u{21E7}",
        "tb-branch" => "\u{2387}",
        "tb-tag" => "\u{1F516}",
        "tb-stash" => "\u{1F4E5}",
        "tb-pop" => "\u{1F4E4}",
        "tb-lfs" => "\u{25A3}",
        "tb-flow" => "\u{21C4}",
        _ => "\u{2315}",
    }
}

/// How important a button is when the toolbar runs out of room (0 is kept longest): Pull and Push are what
/// the toolbar is for, Branch next, then Undo and Redo, Stash and Pop; Search and Tag have shortcuts nobody
/// forgets, so they go first (the terminal UI's `toolbar_priority`).
fn priority_of(id: &str) -> u8 {
    match id {
        "tb-pull" => 0,
        "tb-push" => 1,
        "tb-branch" => 2,
        "tb-undo" => 3,
        "tb-redo" => 4,
        "tb-stash" => 5,
        "tb-pop" => 6,
        "tb-search" => 7,
        "tb-tag" => 8,
        "tb-lfs" => 9,
        _ => 10,
    }
}

/// The key twin of a button (its tooltip ends with it, `Pull the current branch ... (Ctrl+G p)`).
fn key_of(id: &str) -> Option<Action> {
    Some(match id {
        "tb-pull" => Action::GitPull,
        "tb-push" => Action::GitPush,
        "tb-branch" => Action::GitNewBranch,
        "tb-tag" => Action::GitNewTag,
        "tb-stash" => Action::GitStashPush,
        "tb-pop" => Action::GitStashPop,
        "tb-lfs" => Action::GitLfsMenu,
        "tb-flow" => Action::GitFlowMenu,
        "tb-search" => Action::GlobalFindInLog,
        _ => return None,
    })
}

/// The one-line tooltip of a button without a live text (the terminal UI's `toolbar_hint`).
fn hint_of(id: &str) -> &'static str {
    match id {
        "tb-pull" => msg::toolbar::PULL_TIP.get(),
        "tb-push" => msg::toolbar::PUSH_TIP.get(),
        "tb-branch" => msg::toolbar::BRANCH_TIP.get(),
        "tb-tag" => msg::toolbar::TAG_TIP.get(),
        "tb-stash" => msg::toolbar::STASH_TIP.get(),
        "tb-pop" => msg::toolbar::POP_TIP.get(),
        "tb-lfs" => msg::toolbar::LFS_TIP.get(),
        "tb-flow" => msg::flow::TOOLBAR_TIP.get(),
        _ => msg::toolbar::SEARCH_TIP.get(),
    }
}

/// The tooltip of Undo or Redo: the operation that would be undone or redone with its key, or why nothing
/// can be (the terminal UI's `undo_ui::tooltip`).
pub fn undo_tooltip(state: &JournalState, d: Direction, busy: bool, key: &str) -> String {
    use gitpoulpi_link::undo_ui::{side, with_forget_hint, with_offer};
    if state.disabled {
        return msg::undo_ui::DISABLED.get().to_string();
    }
    if busy {
        return match d {
            Direction::Undo => msg::undo_ui::UNDOING,
            Direction::Redo => msg::undo_ui::REDOING,
        }
        .get()
        .to_string();
    }
    match side(state, d) {
        (None, _) if d == Direction::Undo && gitpoulpi_link::undo_ui::outward_comment() => {
            msg::undo_ui::TIP_NOTHING_TO_UNDO_COMMENT.get().to_string()
        }
        (None, _) if d == Direction::Undo => msg::undo_ui::TIP_NOTHING_TO_UNDO.get().to_string(),
        (None, _) => msg::undo_ui::TIP_NOTHING_TO_REDO.get().to_string(),
        (Some(entry), Some(refusal)) => {
            let words = gitpoulpi_link::undo_label::summary_text(entry);
            let why = gitpoulpi_link::error_text::undo_refusal(refusal);
            match d {
                Direction::Undo => with_offer(
                    with_forget_hint(msg::undo_ui::tip_cant_undo(words, why), refusal),
                    state,
                ),
                Direction::Redo => msg::undo_ui::tip_cant_redo(words, why),
            }
        }
        (Some(entry), None) => {
            let words = gitpoulpi_link::undo_label::summary_text(entry);
            let label = match (d, key.is_empty()) {
                (Direction::Undo, true) => msg::undo_ui::undo_label(words),
                (Direction::Redo, true) => msg::undo_ui::redo_label(words),
                (Direction::Undo, false) => msg::undo_ui::undo_label_key(words, key),
                (Direction::Redo, false) => msg::undo_ui::redo_label_key(words, key),
            };
            if d == Direction::Undo && state.undo_count > 1 {
                format!(
                    "{label} - {}",
                    msg::undo_safety::tip_depth(state.undo_count as u64)
                )
            } else {
                label
            }
        }
    }
}

/// Undo, Pull and Push are split buttons: the button and a `▾` of its own.
fn is_split(id: &str) -> bool {
    matches!(id, "tb-undo" | "tb-pull" | "tb-push")
}

/// The command (an id of the shared registry) a toolbar button stands for.
pub fn toolbar_command(id: &str) -> &'static str {
    match id {
        "tb-undo" | "tb-undo-arrow" => "global.undo",
        "tb-redo" => "global.redo",
        "tb-pull" => "git_prefix.pull",
        "tb-push" => "git_prefix.push",
        "tb-branch" => "git_prefix.new_branch",
        "tb-tag" => "git_prefix.new_tag",
        "tb-stash" => "git_prefix.stash_push",
        "tb-pop" => "git_prefix.stash_pop",
        "tb-lfs" => "git_prefix.lfs_menu",
        "tb-flow" => "git_prefix.flow_menu",
        _ => "global.find_in_log",
    }
}

fn tip(text: String) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    move |window, cx| {
        crate::util::tip::guard(
            gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx),
            window,
            cx,
        )
    }
}

/// One button of the bar.
struct Btn {
    id: &'static str,
    icon: AssetIcon,
    /// Index of the icon colour in the theme's toolbar palette.
    colour: usize,
    label: String,
    /// A `▾` inside the button (LFS and Flow: the button is the dropdown).
    chevron: bool,
    disabled: bool,
    tip: String,
}

impl Workspace {
    /// Where the toolbar sits: the setting, except that a window too narrow for a column draws it at the
    /// bottom (the terminal UI's rule).
    pub(super) fn toolbar_edge(&self, window: &Window, cx: &gpui_kit::App) -> ToolbarPosition {
        let edge = PrefsStore::get(cx).ui().toolbar_position;
        if edge.is_vertical() && f32::from(window.viewport_size().width) < crate::zoom::scale(520.0)
        {
            ToolbarPosition::Bottom
        } else {
            edge
        }
    }

    /// Which buttons the bar has right now, with their state and tooltips.
    fn toolbar_buttons(&self, cx: &gpui_kit::App) -> Vec<Btn> {
        let (state, busy) = self
            .backend
            .with_link(|l| (l.journal_state(), l.undo_busy()));
        let km = gitpoulpi_app::keymap::current();
        let can_undo = self.backend.can_undo_redo(Direction::Undo);
        let can_redo = self.backend.can_undo_redo(Direction::Redo);
        let undo_off = state.disabled;
        let auto_stash = self.pending_stash.is_some();
        let no_stash = self.refs.read(cx).stash_count() == 0;
        let lfs_shown = self
            .lfs_view()
            .and_then(|v| v.status.as_ref())
            .is_some_and(gitpoulpi_link::lfs_ui::shows_toolbar_button);
        let flow_shown = self.flow_view().is_some_and(|v| v.configured());
        let b = |id: &'static str,
                 icon: AssetIcon,
                 colour: usize,
                 label: &str,
                 chevron: bool,
                 disabled: bool| {
            let base = hint_of(id).to_string();
            let tip = match key_of(id) {
                Some(a) => format!("{base}{}", gitpoulpi_app::keymap::paren(&km, a)),
                None => base,
            };
            Btn {
                id,
                icon,
                colour,
                label: label.to_string(),
                chevron,
                disabled,
                tip,
            }
        };
        let mut defs = Vec::new();
        if !undo_off {
            let mut undo = b(
                "tb-undo",
                AssetIcon::Undo2,
                0,
                msg::toolbar::UNDO.get(),
                false,
                !can_undo,
            );
            undo.tip = undo_tooltip(&state, Direction::Undo, busy, &km.shown(Action::GlobalUndo));
            let mut redo = b(
                "tb-redo",
                AssetIcon::Redo2,
                0,
                msg::toolbar::REDO.get(),
                false,
                !can_redo || auto_stash,
            );
            redo.tip = undo_tooltip(&state, Direction::Redo, busy, &km.shown(Action::GlobalRedo));
            defs.push(undo);
            defs.push(redo);
        }
        defs.push(b(
            "tb-pull",
            AssetIcon::ArrowDownToLine,
            1,
            msg::toolbar::PULL.get(),
            false,
            auto_stash,
        ));
        defs.push(b(
            "tb-push",
            AssetIcon::ArrowUpFromLine,
            2,
            msg::toolbar::PUSH.get(),
            false,
            false,
        ));
        defs.push(b(
            "tb-branch",
            AssetIcon::GitBranch,
            3,
            msg::toolbar::BRANCH.get(),
            false,
            false,
        ));
        defs.push(b(
            "tb-tag",
            AssetIcon::Tag,
            4,
            msg::toolbar::TAG.get(),
            false,
            false,
        ));
        defs.push(b(
            "tb-stash",
            AssetIcon::Archive,
            5,
            msg::toolbar::STASH.get(),
            false,
            auto_stash,
        ));
        defs.push(b(
            "tb-pop",
            AssetIcon::ArchiveRestore,
            5,
            msg::toolbar::POP.get(),
            false,
            no_stash,
        ));
        if lfs_shown {
            defs.push(b(
                "tb-lfs",
                AssetIcon::HardDrive,
                6,
                msg::toolbar::LFS.get(),
                true,
                false,
            ));
        }
        if flow_shown {
            defs.push(b(
                "tb-flow",
                AssetIcon::ArrowLeftRight,
                3,
                msg::flow::TOOLBAR.get(),
                true,
                false,
            ));
        }
        defs.push(b(
            "tb-search",
            AssetIcon::Search,
            7,
            msg::toolbar::SEARCH.get(),
            false,
            false,
        ));
        defs
    }

    /// The toolbar: a row (above or below the panes) or a column (beside them), as `ui.toolbar_position`
    /// says, its buttons packed as `ui.toolbar_align` says.
    pub(super) fn toolbar(&self, window: &Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let edge = self.toolbar_edge(window, cx);
        let vertical = edge.is_vertical();
        let align = PrefsStore::get(cx).ui().toolbar_align;
        let skin = cx.global::<Skin>().clone();
        let (button, button_hover, on_button, muted, border) = (
            skin.tb_bg,
            skin.tb_bg_hover,
            skin.tb_fg,
            skin.tb_disabled_fg,
            skin.border,
        );
        let disabled_bg = skin.tb_disabled_bg;
        let icons = skin.toolbar;
        let defs = self.toolbar_buttons(cx);
        self.bar_buttons
            .borrow_mut()
            .retain(|id, _| *id == "tb-more" || defs.iter().any(|d| d.id == *id));
        let km = gitpoulpi_app::keymap::current();
        // The pull request chip (`GL !53`, `+ PR`): pinned at the bar's far end (`ui.toolbar_pr_pinned`) or
        // the first item of the group.
        let (hide_finished, pinned_pref) = {
            let ui = PrefsStore::get(cx).ui();
            (ui.hide_finished_pr_chip, ui.toolbar_pr_pinned)
        };
        let hosting = self.refs.read(cx).hosting().clone();
        let chip = hosting.read(cx).ui().chip(hide_finished);
        let chip_tip = hosting.read(cx).ui().chip_tooltip(hide_finished).join("\n");

        // Which fit: measured at the room the bar was last painted in.
        let size = zpx(14.0);
        let font = window.text_style().font();
        let measure = |text: &str| -> f32 {
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.to_string().into(), size, &[run], None)
                .width
                .as_f32()
        };
        let pad = 2.0 * zpx(8.0).as_f32() + zpx(14.0).as_f32() + zpx(6.0).as_f32();
        let arrow_w = zpx(24.0).as_f32();
        let mut widths: Vec<(f32, u8)> = defs
            .iter()
            .map(|d| {
                let mut w = if vertical {
                    zpx(24.0).as_f32()
                } else {
                    measure(&d.label) + pad
                };
                if !vertical {
                    if d.chevron {
                        w += zpx(17.0).as_f32();
                    }
                    if is_split(d.id) {
                        w += zpx(1.0).as_f32() + arrow_w;
                    }
                }
                (w, priority_of(d.id))
            })
            .collect();
        let gap = zpx(6.0).as_f32();
        let more_w = if vertical {
            zpx(24.0).as_f32()
        } else {
            measure("\u{22EF}") + 2.0 * zpx(8.0).as_f32()
        };
        let room = self.toolbar_room.get();
        // The chip degrades in steps (the full label, the short one, the icon alone); the first the bar has
        // room for is drawn (the terminal UI keeps room for 16 cells of buttons). A chip with no room is
        // not dropped: it joins the group as the first to give way, so it ends up in the `...` menu.
        let chip_pad = 2.0 * zpx(8.0).as_f32();
        let chip_label = chip.as_ref().and_then(|c| {
            if vertical {
                let tall = room >= 6.0 * (zpx(24.0).as_f32() + gap);
                return (room <= 0.0 || tall).then(|| c.text.clone());
            }
            [&c.text, &c.short, &c.icon]
                .into_iter()
                .filter(|t| !t.is_empty())
                .find(|t| {
                    room <= 0.0 || room >= measure(t) + chip_pad + gap + 16.0 * zpx(8.0).as_f32()
                })
                .cloned()
        });
        let pinned = chip_label.is_some() && pinned_pref;
        let squeezed = chip.is_some() && chip_label.is_none();
        let flows = (chip_label.is_some() && !pinned_pref) || squeezed;
        let chip_w = chip_label
            .as_ref()
            .or(chip.as_ref().map(|c| &c.text))
            .map_or(0.0, |t| measure(t) + chip_pad);
        if flows {
            let w = if vertical { zpx(24.0).as_f32() } else { chip_w };
            widths.insert(0, (w, if squeezed { u8::MAX } else { 1 }));
        }
        // What the pinned chip takes at the end of the bar: the buttons are what give way.
        let mut pinned_room = match (pinned, vertical) {
            (true, false) => chip_w + gap,
            (true, true) => zpx(24.0).as_f32() + gap,
            _ => 0.0,
        };
        // The profile field ends the bar (the last place of a column) when there are two profiles or more:
        // the buttons give way to it (the terminal UI's `right_reserve`).
        let profile = self.profile_choice(cx);
        let profile_w = if profile.visible() {
            self.profile_field_width(&profile, &measure)
        } else {
            0.0
        };
        let profile_shown = profile_w > 0.0
            && if vertical {
                room <= 0.0 || room >= 6.0 * zpx(24.0).as_f32()
            } else {
                room <= 0.0 || room > profile_w + gap
            };
        if profile_shown {
            pinned_room += if vertical {
                zpx(24.0).as_f32() + gap
            } else {
                profile_w + gap
            };
        }
        let fit = if room > 0.0 {
            fit_bar(
                &widths,
                room - 2.0 * zpx(8.0).as_f32() - pinned_room,
                gap,
                more_w,
            )
        } else {
            Fit::all(widths.len())
        };

        let mut shown: Vec<AnyElement> = Vec::new();
        let mut hidden: Vec<(String, HiddenRow)> = Vec::new();
        if flows {
            if let Some(c) = chip.as_ref() {
                if fit.kept.first().copied().unwrap_or(true) {
                    let label = chip_label.clone().unwrap_or_else(|| c.text.clone());
                    shown.push(self.chip_button(c, &label, chip_tip.clone(), vertical, cx));
                } else {
                    // The `...` lists it first, by the abbreviation (a request) or "new request".
                    hidden.push((
                        if c.linked() {
                            msg::hosting_ui::PR_ABBR.get().to_string()
                        } else {
                            msg::hosting_ui::NEW_PR.get().to_string()
                        },
                        HiddenRow::Chip,
                    ));
                }
            }
        }
        let pinned_chip = match (&chip, &chip_label) {
            (Some(c), Some(label)) if pinned => {
                Some(self.chip_button(c, label, chip_tip.clone(), vertical, cx))
            }
            _ => None,
        };
        for (d, keep) in defs
            .into_iter()
            .zip(fit.kept.iter().skip(usize::from(flows)))
        {
            if !*keep {
                hidden.push((
                    format!("{} {}", glyph_of(d.id), d.label),
                    HiddenRow::Button(d.id),
                ));
                match d.id {
                    "tb-undo" => hidden.push((
                        format!(
                            "{} {}",
                            glyph_of("tb-undo"),
                            msg::undo_safety::OVERFLOW_UNDO_MENU.get()
                        ),
                        HiddenRow::Arrow("tb-undo-arrow"),
                    )),
                    "tb-pull" => hidden.push((
                        format!(
                            "{} {}",
                            glyph_of("tb-pull"),
                            msg::toolbar::OVERFLOW_PULL_MENU.get()
                        ),
                        HiddenRow::Arrow("tb-pull-arrow"),
                    )),
                    "tb-push" => hidden.push((
                        format!(
                            "{} {}",
                            glyph_of("tb-push"),
                            msg::toolbar::OVERFLOW_PUSH_MENU.get()
                        ),
                        HiddenRow::Arrow("tb-push-arrow"),
                    )),
                    _ => {}
                }
                continue;
            }
            let id = d.id;
            let disabled = d.disabled;
            let split = is_split(id);
            let mut b = h_flex()
                .id(id)
                .debug_selector(move || id.to_string())
                .h(zpx(24.0))
                .px(zpx(8.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .bg(if disabled { disabled_bg } else { button })
                .text_sm()
                .text_color(if disabled { muted } else { on_button })
                .cursor_pointer()
                .child(Icon::new(d.icon).size(zpx(14.0)).text_color(if disabled {
                    muted
                } else {
                    icons[d.colour]
                }))
                .child(d.label.clone())
                .when(d.chevron, |x| {
                    x.child(
                        Icon::new(AssetIcon::ChevronDown)
                            .size(zpx(11.0))
                            .text_color(muted),
                    )
                })
                .tooltip(tip(d.tip.clone()));
            if !disabled {
                b = b.hover(move |x| x.bg(button_hover));
            }
            // The Push button's place: the link's questions open their menu at it.
            if id == "tb-push" {
                let probe = self.push_bounds.clone();
                b = b.relative().child(
                    gpui_kit::canvas(move |bounds, _, _| probe.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                );
            }
            // The dropdown buttons' places: their menus opened from the keyboard hang from them.
            if matches!(id, "tb-lfs" | "tb-flow" | "tb-pull") {
                let probe = self.bar_buttons.clone();
                b = b.relative().child(
                    gpui_kit::canvas(
                        move |bounds, _, _| {
                            probe.borrow_mut().insert(id, bounds);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                );
            }
            // A dimmed button still answers: the command says why it cannot (the terminal UI's rule).
            b = b.on_click(move |_, window, cx| {
                commands::run_id(toolbar_command(id), window, cx);
            });
            if split {
                let chip = if id == "tb-undo" {
                    let tip_text = format!(
                        "{}{}",
                        msg::undo_safety::TIP_CHIP.get(),
                        gitpoulpi_app::keymap::paren(&km, Action::GlobalUndoHistory)
                    );
                    // The arrow opens the undo history (the safety panel's History tab), as in the
                    // terminal UI.
                    split_arrow("tb-undo", &skin)
                        .tooltip(crate::util::tip::text(tip_text))
                        .on_click(|_, window, cx| {
                            commands::run_id("global.undo_history", window, cx);
                        })
                        .into_any_element()
                } else {
                    let menu = if id == "tb-pull" {
                        Menu::Pull
                    } else {
                        Menu::Push
                    };
                    transfer_arrow(id, menu, &skin, cx.entity()).into_any_element()
                };
                shown.push(
                    h_flex()
                        .gap(zpx(1.0))
                        .items_center()
                        .child(b)
                        .child(chip)
                        .into_any_element(),
                );
            } else {
                shown.push(b.into_any_element());
            }
        }

        // Which buttons were drawn this time: a hidden one's menu hangs from the `...` instead.
        {
            let mut drawn = self.bar_buttons.borrow_mut();
            for (_, row) in &hidden {
                if let HiddenRow::Button(id) = row {
                    drawn.remove(id);
                }
            }
            if hidden.is_empty() {
                drawn.remove("tb-more");
            }
        }
        let more_probe = self.bar_buttons.clone();
        let more = (!hidden.is_empty()).then(|| {
            let labels = hidden.clone();
            h_flex()
                .id("tb-more")
                .relative()
                .child(
                    gpui_kit::canvas(
                        move |bounds, _, _| {
                            more_probe.borrow_mut().insert("tb-more", bounds);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .debug_selector(|| "tb-more".to_string())
                .h(zpx(24.0))
                .px(zpx(8.0))
                .items_center()
                .rounded(zpx(3.0))
                .bg(button)
                .text_sm()
                .text_color(on_button)
                .cursor_pointer()
                .hover(move |x| x.bg(button_hover))
                .child("\u{22EF}")
                .tooltip(tip(msg::button_bar::MORE.get().to_string()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let at = window.mouse_position();
                    this.open_toolbar_overflow(labels.clone(), at, window, cx)
                }))
        });

        let measured = self.toolbar_room.clone();
        let bar_bounds = self.toolbar_bounds.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |b, _, cx| {
                bar_bounds.set(b);
                let w = if vertical {
                    b.size.height.as_f32()
                } else {
                    b.size.width.as_f32()
                };
                if (measured.get() - w).abs() > 0.5 {
                    measured.set(w);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        // With a `...` the buttons are packed at the start whatever the setting says (the terminal UI's rule).
        let packed = if more.is_some() {
            ToolbarAlign::Start
        } else {
            align
        };
        let group: Vec<AnyElement> = shown
            .into_iter()
            .chain(more.map(IntoElement::into_any_element))
            .collect();
        let profile_field =
            profile_shown.then(|| self.profile_field(&profile, profile_w, vertical, cx));
        if profile_field.is_none() {
            self.profile_bounds.set(Default::default());
        }
        let ends: Vec<AnyElement> = pinned_chip.into_iter().chain(profile_field).collect();
        // A pinned chip and the profile field end the bar: the group (packed as `ui.toolbar_align` says)
        // takes the room before them.
        let items: Vec<AnyElement> = match (!ends.is_empty()).then_some(ends) {
            Some(ends) => {
                let justify = |d: gpui_kit::Div| match packed {
                    ToolbarAlign::Start => d.justify_start(),
                    ToolbarAlign::Center => d.justify_center(),
                    ToolbarAlign::End => d.justify_end(),
                };
                let inner = if vertical {
                    justify(v_flex().flex_1().min_h_0().gap(zpx(6.0)))
                        .children(group)
                        .into_any_element()
                } else {
                    justify(h_flex().flex_1().min_w_0().gap(zpx(6.0)).items_center())
                        .children(group)
                        .into_any_element()
                };
                std::iter::once(inner).chain(ends).collect()
            }
            None => group,
        };
        if vertical {
            v_flex()
                .id("toolbar")
                .debug_selector(|| "toolbar".to_string())
                .relative()
                .flex_none()
                .h_full()
                .w(zpx(140.0))
                .p(zpx(6.0))
                .gap(zpx(6.0))
                .overflow_hidden()
                .map(|d| match packed {
                    ToolbarAlign::Start => d.justify_start(),
                    ToolbarAlign::Center => d.justify_center(),
                    ToolbarAlign::End => d.justify_end(),
                })
                .map(|d| {
                    if edge == ToolbarPosition::Left {
                        d.border_r_1()
                    } else {
                        d.border_l_1()
                    }
                })
                .border_color(border)
                .child(probe)
                .children(items)
                .child(crate::util::focus_mark::border_in(
                    if edge == ToolbarPosition::Left {
                        crate::util::focus_mark::Side::Right
                    } else {
                        crate::util::focus_mark::Side::Left
                    },
                    "chrome",
                ))
                .into_any_element()
        } else {
            h_flex()
                .id("toolbar")
                .debug_selector(|| "toolbar".to_string())
                .relative()
                .flex_none()
                .h(zpx(34.0))
                .px(zpx(8.0))
                .gap(zpx(6.0))
                .items_center()
                .overflow_hidden()
                .map(|d| match packed {
                    ToolbarAlign::Start => d.justify_start(),
                    ToolbarAlign::Center => d.justify_center(),
                    ToolbarAlign::End => d.justify_end(),
                })
                .map(|d| {
                    if edge == ToolbarPosition::Top {
                        d.border_b_1()
                    } else {
                        d.border_t_1()
                    }
                })
                .border_color(border)
                .child(probe)
                .children(items)
                // The toolbar clips its content: its line is lit by the workspace's painter.
                .child(crate::util::focus_mark::border_in(
                    if edge == ToolbarPosition::Top {
                        crate::util::focus_mark::Side::Bottom
                    } else {
                        crate::util::focus_mark::Side::Top
                    },
                    "chrome",
                ))
                .into_any_element()
        }
    }

    /// Where a toolbar dropdown opened from the keyboard or the palette hangs (the terminal UI's
    /// `lfs_anchor` / `flow_anchor`): from its button, from the `...` when the button is hidden there, else
    /// from the toolbar's start; above it on a toolbar in the window's lower half.
    pub(in crate::app) fn bar_anchor(
        &self,
        id: &'static str,
        window: &Window,
    ) -> (gpui_kit::Point<gpui_kit::Pixels>, gpui_kit::Anchor) {
        let b = {
            let drawn = self.bar_buttons.borrow();
            drawn.get(id).or_else(|| drawn.get("tb-more")).copied()
        }
        .unwrap_or_else(|| {
            let bar = self.toolbar_bounds.get();
            gpui_kit::Bounds::new(
                gpui_kit::point(bar.origin.x + zpx(8.0), bar.origin.y + zpx(5.0)),
                gpui_kit::size(zpx(24.0), zpx(24.0)),
            )
        });
        if b.origin.y > window.viewport_size().height / 2.0 {
            (b.origin, gpui_kit::Anchor::BottomLeft)
        } else {
            (b.bottom_left(), gpui_kit::Anchor::TopLeft)
        }
    }

    /// The `...` button was clicked: the buttons that did not fit, as a menu titled "More" (the terminal
    /// UI's overflow menu); a row runs what the hidden button's own click runs.
    fn open_toolbar_overflow(
        &mut self,
        hidden: Vec<(String, HiddenRow)>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let items = hidden
            .into_iter()
            .map(|(label, row)| {
                crate::ref_menu::Item::act(
                    label,
                    crate::commands::refs_ops::RefOp::BarButton(row.id()),
                )
            })
            .collect::<Vec<_>>();
        let title = msg::button_bar::MORE.get().to_string();
        self.show_menu(
            move |cx| crate::ref_menu::RefMenu::new(items, at, cx).with_title(title),
            crate::ref_target::RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// A click on a hidden toolbar button (or on its arrow) in the `...` menu: the button's own command, or
    /// the arrow's menu opened where the `...` was.
    pub(in crate::app) fn toolbar_click(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let menu = match id {
            "tb-pull-arrow" => Menu::Pull,
            "tb-push-arrow" => Menu::Push,
            _ => {
                window.defer(cx, move |window, cx| {
                    commands::run_id(
                        if id == "tb-undo-arrow" {
                            "global.undo_history"
                        } else {
                            toolbar_command(id)
                        },
                        window,
                        cx,
                    );
                });
                return;
            }
        };
        let at = window.mouse_position();
        window.defer(cx, move |window, cx| {
            if let Some(ws) = super::workspace_of(cx) {
                ws.update(cx, |ws, cx| {
                    ws.open_transfer_menu(menu, at, gpui_kit::Anchor::TopLeft, window, cx)
                });
            }
        });
    }

    /// The Pull or Push dropdown, `corner` of it at `at`: the terminal UI's menu (`remotes_ui/ui.rs`), its
    /// caption ("Pull", "Push main to"), its rows with their glyphs, the key hint of the row a key runs
    /// (Pull all branches, Push to all), the hover tips of the rows, Esc and a click outside to close it.
    pub(in crate::app) fn open_transfer_menu(
        &mut self,
        menu: Menu,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        corner: gpui_kit::Anchor,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        use super::workspace::transfer_menu::{Act, Row};
        let rows = match self.transfer_rows(menu, cx) {
            Ok(rows) => rows,
            Err(why) => {
                self.say(why, cx);
                return;
            }
        };
        let mut acts = Vec::new();
        let mut tips = Vec::new();
        let items = rows
            .into_iter()
            .map(|row| match row {
                Row::Separator => crate::ref_menu::Item::Separator,
                Row::Item(label, act) => {
                    tips.extend(act.tip().map(|t| (label.clone(), t)));
                    let key = match act {
                        Act::PullAllBranches(None) => Some(Action::GitPullAllBranches),
                        Act::PushAllTargets => Some(Action::GitPush),
                        _ => None,
                    };
                    acts.push(act);
                    let item = crate::ref_menu::Item::act(
                        label,
                        crate::commands::refs_ops::RefOp::TransferRow((acts.len() - 1) as u8),
                    );
                    match key {
                        Some(k) => item.keyed(k),
                        None => item,
                    }
                }
            })
            .collect::<Vec<_>>();
        self.pending_transfer = acts;
        let title = match menu {
            Menu::Pull => msg::remotes::PULL_TITLE.get().to_string(),
            Menu::Push => {
                let refs = self.refs_snapshot(cx).refs;
                match gitpoulpi_link::ref_drop::head_branch(&refs) {
                    Some(head) => msg::remotes::push_to_title(&head.name),
                    None => msg::toolbar::PUSH.get().to_string(),
                }
            }
        };
        let prefix = match menu {
            Menu::Pull => "tb-pull",
            Menu::Push => "tb-push",
        };
        self.show_menu(
            move |cx| {
                crate::ref_menu::RefMenu::new(items, at, cx)
                    .with_title(title)
                    .with_tips(tips)
                    .with_anchor(corner)
                    .with_selectors(prefix)
            },
            crate::ref_target::RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }
}

/// A row of the toolbar's `...` menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HiddenRow {
    Button(&'static str),
    Arrow(&'static str),
    /// The pull request chip, when the bar had no room for it.
    Chip,
}

impl HiddenRow {
    fn id(self) -> &'static str {
        match self {
            HiddenRow::Button(id) | HiddenRow::Arrow(id) => id,
            HiddenRow::Chip => "tb-pr",
        }
    }
}

impl Workspace {
    /// The pull request chip as a button: filled by its request's state (`GL !53`), or dim with a `+`
    /// (start one). A click opens the request in the browser or starts one, a right click opens its menu.
    fn chip_button(
        &self,
        chip: &ToolbarChip,
        label: &str,
        tip_text: String,
        vertical: bool,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        use gitpoulpi_hosting::PullRequestState as S;
        let skin = cx.global::<Skin>().clone();
        let fill = chip.state.map(|s| match s {
            S::Open => skin.local,
            S::Draft => skin.muted,
            S::Merged => skin.merged,
            S::Closed => skin.danger,
        });
        let linked = chip.linked();
        let hover = skin.tb_bg_hover;
        let hover_fg = skin.tb_fg;
        let ws = cx.entity();
        h_flex()
            .id("tb-pr")
            .debug_selector(|| "tb-pr".to_string())
            .h(zpx(24.0))
            .px(zpx(8.0))
            .items_center()
            .rounded(zpx(3.0))
            .text_sm()
            .whitespace_nowrap()
            .overflow_hidden()
            .when(vertical, |d| d.w_full().flex_none())
            .when(!vertical, |d| d.flex_none())
            .map(|d| match fill {
                Some(bg) => d
                    .bg(bg)
                    .text_color(skin.chip_fg)
                    .font_weight(gpui_kit::FontWeight::BOLD),
                None => d.text_color(skin.muted),
            })
            .cursor_pointer()
            .hover(move |d| d.bg(hover).text_color(hover_fg))
            .child(label.to_string())
            .tooltip(tip(tip_text))
            .on_click(cx.listener(move |this, _, window, cx| {
                let _ = linked;
                this.chip_click(window, cx)
            }))
            .on_mouse_down(gpui_kit::MouseButton::Right, move |ev, window, cx| {
                let at = ev.position;
                ws.update(cx, |this, cx| this.chip_menu(at, window, cx));
            })
            .into_any_element()
    }

    /// A click on the chip: the linked request's page in the browser, or the Create pull request form for
    /// the pushed branch that has none.
    pub(in crate::app) fn chip_click(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        let hide = PrefsStore::get(cx).ui().hide_finished_pr_chip;
        let (linked, url, branch) = {
            let ui = hosting.read(cx).ui();
            (
                ui.chip(hide).is_some_and(|c| c.linked()),
                ui.head_pr().map(|p| p.web_url.clone()),
                ui.chip_branch(),
            )
        };
        let act = match (linked, url, branch) {
            (true, Some(url), _) => HostingAct::OpenUrl(url),
            (false, _, Some(branch)) => HostingAct::StartPullRequest(branch),
            _ => return,
        };
        let _ = window;
        hosting.update(cx, |h, cx| h.run(act, cx));
    }

    /// The chip's menu (right click), at the pointer.
    fn chip_menu(
        &mut self,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let menu = self.refs.read(cx).hosting().read(cx).ui().chip_menu();
        if let Some(menu) = menu {
            self.open_hosting_menu(menu, at, window, cx);
        }
    }
}

/// The `▾` chip of the Pull and Push buttons: the terminal UI's dropdown (`open_transfer_menu`), opened
/// beside the arrow on the side away from the window's edge the toolbar sits on: above it on a bottom
/// toolbar, so neither the arrow nor its button is covered (the terminal UI's `anchored_popup`).
fn transfer_arrow(
    id: &'static str,
    menu: Menu,
    skin: &Skin,
    ws: gpui_kit::Entity<Workspace>,
) -> impl IntoElement {
    let tip_text = if menu == Menu::Pull {
        msg::toolbar::PULL_MENU_TIP.get()
    } else {
        msg::toolbar::PUSH_MENU_TIP.get()
    };
    // Where the arrow was drawn, for the menu's corner.
    let drawn = std::rc::Rc::new(std::cell::Cell::new(
        gpui_kit::Bounds::<gpui_kit::Pixels>::default(),
    ));
    let probe = drawn.clone();
    split_arrow(id, skin)
        .tooltip(crate::util::tip::text(tip_text))
        .child(
            gpui_kit::canvas(move |b, _, _| probe.set(b), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .on_click(move |_, window, cx| {
            let b = drawn.get();
            let low = b.origin.y > window.viewport_size().height / 2.0;
            let (at, corner) = if low {
                (b.origin, gpui_kit::Anchor::BottomLeft)
            } else {
                (b.bottom_left(), gpui_kit::Anchor::TopLeft)
            };
            ws.update(cx, |w, cx| {
                w.open_transfer_menu(menu, at, corner, window, cx)
            });
        })
}

/// The `▾` of a split button (`{id}-arrow`): a part of the button of its own, in the button's fill at rest and
/// the button's hover fill under the pointer, with the pointing hand of the button. Not the terminal UI's
/// `toolbar_arrow_bg` at rest: in the light themes it is almost the hover fill, so the hover did not show.
/// Drawn here rather than with the toolkit's ghost button: that one asks for the plain arrow and lights in a
/// faint tint of its own.
fn split_arrow(id: &'static str, skin: &Skin) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = skin.tb_bg_hover;
    div()
        .id(gpui_kit::SharedString::from(format!("{id}-arrow-tip")))
        .debug_selector(move || format!("{id}-arrow"))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(zpx(20.0))
        .h(zpx(24.0))
        .rounded(zpx(3.0))
        .bg(skin.tb_bg)
        .hover(move |x| x.bg(hover))
        .point_hover()
        .child(
            Icon::new(AssetIcon::ChevronDown)
                .size(zpx(12.0))
                .text_color(skin.tb_fg),
        )
}

/// The width of a dropdown tip's box for `text`: the text as the font sets it (its longest line), plus the
/// box's padding and border, never more than 360 px (zoomed).
pub fn tip_box_width(window: &Window, text: &str) -> gpui_kit::Pixels {
    gpui_kit::px(
        (tip_text_width(window, text) + 2.0 * zpx(8.0).as_f32() + 2.0).min(zpx(360.0).as_f32()),
    )
}

/// The width of `text` set in the current font at the tip's size (`text_xs`): its longest line.
/// The width of `text` in the small text size (`text_xs`), its longest line.
pub(crate) fn tip_text_width(window: &Window, text: &str) -> f32 {
    let size = window.rem_size() * 0.75;
    let font = window.text_style().font();
    text.lines()
        .map(|line| {
            let run = gpui_kit::TextRun {
                len: line.len(),
                font: font.clone(),
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(line.to_string().into(), size, &[run], None)
                .width
                .as_f32()
        })
        .fold(0.0, f32::max)
        .ceil()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{EntryState, EntrySummary, OperationKind};

    fn entry(label: &str) -> EntrySummary {
        EntrySummary {
            id: 7,
            kind: OperationKind::Commit,
            label: label.into(),
            at: 0,
            state: EntryState::Done,
            origin: None,
        }
    }

    #[test]
    fn the_undo_tooltip_names_the_operation_and_its_key_or_says_why_not() {
        let state = JournalState {
            undo: Some(entry("Commit \"fix\" (a81b9e4)")),
            ..Default::default()
        };
        let tip = undo_tooltip(&state, Direction::Undo, false, "Ctrl+Z");
        assert!(tip.starts_with("Undo Commit \"fix\" (a81b9e4)"), "{tip}");
        assert!(tip.ends_with("Ctrl+Z"), "{tip}");
        let none = JournalState::default();
        assert!(
            undo_tooltip(&none, Direction::Undo, false, "Ctrl+Z").starts_with("Nothing to undo")
        );
        assert_eq!(
            undo_tooltip(&none, Direction::Redo, false, "Ctrl+Y"),
            "Nothing to redo"
        );
        assert_eq!(
            undo_tooltip(&state, Direction::Undo, true, "Ctrl+Z"),
            "undoing..."
        );
    }

    #[test]
    fn every_button_has_a_hint_and_the_keyed_ones_their_key() {
        let km = gitpoulpi_app::keymap::Keymap::defaults();
        for id in [
            "tb-pull",
            "tb-push",
            "tb-branch",
            "tb-tag",
            "tb-stash",
            "tb-pop",
            "tb-search",
        ] {
            assert!(!hint_of(id).is_empty(), "{id}");
            let a = key_of(id).unwrap_or_else(|| panic!("{id} has a key"));
            assert!(
                gitpoulpi_app::keymap::paren(&km, a).starts_with(" ("),
                "{id}: {}",
                gitpoulpi_app::keymap::paren(&km, a)
            );
        }
        assert_eq!(
            gitpoulpi_app::keymap::paren(&km, Action::GitPull),
            " (Ctrl+G p)"
        );
    }

    #[test]
    fn the_least_important_buttons_go_first() {
        let mut ids = [
            "tb-pull",
            "tb-push",
            "tb-branch",
            "tb-undo",
            "tb-redo",
            "tb-stash",
            "tb-pop",
            "tb-search",
            "tb-tag",
        ];
        ids.sort_by_key(|i| std::cmp::Reverse(priority_of(i)));
        assert_eq!(ids[0], "tb-tag");
        assert_eq!(ids[1], "tb-search");
        assert_eq!(ids[8], "tb-pull");
    }
}
