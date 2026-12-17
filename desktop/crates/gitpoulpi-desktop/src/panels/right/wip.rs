//! The right pane for the WIP row, laid out as the terminal UI's third pane in working-changes mode: the
//! header (the red discard button, "N file changes on <branch>", the AI sparkle), the Path / Tree row, the
//! two boxes "Unstaged Files (N)" and "Staged Files (N)" with their bulk button at the right of the box's
//! header, then the commit form.
//!
//! A row stands for one file or, in Tree mode, a folder with its fold arrow: click selects (Ctrl toggles,
//! Shift takes a range) and opens the diff, the hover button stages or unstages it, and a row can be
//! dragged onto the other box. A click on a box's title folds the box. The keyboard does all of it too
//! (see `stage`).

use crate::util::drag_copy::{self, CopyDrag as _, Hand, LiveSelector as _};
use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle,
    Window,
};

use super::files::{status_glyph, FileRow};
use super::stage::DraggedFiles;
use super::RightPanel;
use crate::commands::nav_badges::NavTarget;
use crate::theme::Skin;

const LIST_ROW_H: f32 = 24.0;
/// A box's header row; a folded box is its header alone (the boxes have no frame).
const BOX_HEAD_H: f32 = 26.0;
/// The room between the two boxes: the hairline between them, centred in it.
const BOX_GAP: f32 = crate::util::splitter::GRIP;

/// How tall one box is drawn: a fixed height, or the rest of the band.
#[derive(Clone, Copy)]
enum BoxHeight {
    Fixed(f32),
    Rest,
}
/// The fold arrows (`fold_mark.rs`): a closed group points right, an open one down.
const COLLAPSED: &str = "\u{25B8}";
const EXPANDED: &str = "\u{25BE}";

/// One row as the list paints it.
#[derive(Clone)]
struct RowView {
    row: FileRow,
    selected: bool,
    cursor: bool,
    /// What a drag that starts on this row carries: the selection when the row is in it, else the row.
    drag: Arc<DraggedFiles>,
    /// The file is stored with Git LFS, and who locked it.
    lfs: bool,
    locked_by: Option<String>,
}

impl RightPanel {
    /// The text of a box's title: its fold arrow, the name and the file count.
    pub fn section_title_text(&self, section: StatusSection) -> String {
        self.section_title(section, self.section_len(section))
    }

    /// A folded folder row's hidden file count (`None`: no such folder row).
    pub fn row_hidden(&self, section: StatusSection, path: &str) -> Option<usize> {
        self.section_view(section)
            .0
            .into_iter()
            .find(|r| r.folder && r.path == path)
            .map(|r| r.hidden)
    }

    fn section_title(&self, section: StatusSection, n: usize) -> String {
        let chevron = if self.collapsed_sections.contains(&section) {
            COLLAPSED
        } else {
            EXPANDED
        };
        format!("{chevron} {} ({n})", section.title())
    }

    fn row_views(
        &self,
        section: StatusSection,
        rows: Vec<FileRow>,
        files: &[String],
    ) -> Vec<RowView> {
        let active = self.files_focused && self.active_section() == section;
        rows.into_iter()
            .map(|row| {
                let selected = self.selection.contains(section, &row);
                let paths = if selected {
                    self.selection
                        .paths(section, files)
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect()
                } else if row.folder {
                    let prefix = format!("{}/", row.path);
                    files
                        .iter()
                        .filter(|f| f.starts_with(&prefix))
                        .cloned()
                        .collect()
                } else {
                    vec![row.path.clone()]
                };
                let lfs = !row.folder && self.lfs_files.contains(&row.path);
                let locked_by = (!row.folder)
                    .then(|| {
                        self.lfs_locks
                            .iter()
                            .find(|(p, _)| *p == row.path)
                            .map(|(_, who)| who.clone())
                    })
                    .flatten();
                RowView {
                    // A gathered row keeps its fill; the row a plain click or an arrow selected is lit only
                    // while the list or its diff has the keyboard (the terminal UI's cursor row).
                    selected: self.selection.is_picked(section, &row)
                        || (selected && self.diff_has_keys),
                    cursor: active && self.selection.is_cursor(section, &row),
                    drag: Arc::new(DraggedFiles {
                        from: section,
                        paths,
                    }),
                    lfs,
                    locked_by,
                    row,
                }
            })
            .collect()
    }

    /// The list of one section.
    fn status_list(
        &self,
        section: StatusSection,
        views: Vec<RowView>,
        cell: Option<super::new_file::NewFileCell>,
        scroll: &UniformListScrollHandle,
        cx: &mut Context<Self>,
        skin: &Skin,
    ) -> gpui_kit::Div {
        let (local, remote, warning, danger, muted, text, selection, hover, accent) = (
            skin.local,
            skin.remote,
            skin.warning,
            skin.danger,
            skin.muted,
            skin.text,
            skin.selection,
            skin.hover,
            skin.accent,
        );
        let me = cx.entity().downgrade();
        let focus = self.focus.clone();
        // The new-file box covers a row (and its refusal the one below): the list reaches them even past
        // its last file, or on an empty list.
        let n = views.len().max(
            cell.as_ref()
                .map_or(0, |c| c.row + 1 + usize::from(c.error.is_some())),
        );
        let (input_bg, border_focused) = (skin.input_bg, skin.border_focused);
        let me_box = me.clone();
        let id: &'static str = match section {
            StatusSection::Unstaged => "ufiles",
            StatusSection::Staged => "sfiles",
        };
        let me_empty = me.clone();
        let list_id = match section {
            StatusSection::Unstaged => crate::pane_menu::PaneList::Unstaged,
            StatusSection::Staged => crate::pane_menu::PaneList::Staged,
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .debug_selector(move || format!("{id}-area"))
            // The rows stop their own right clicks: what reaches here is the empty area under them.
            .on_mouse_down(gpui_kit::MouseButton::Right, move |ev, _, cx| {
                let at = ev.position;
                let _ = me_empty.update(cx, |_, cx| {
                    cx.emit(super::RightEvent::StatusEmptyMenu { list: list_id, at })
                });
            })
            .child(
                uniform_list(id, n, move |range, _w, _cx| {
                    range
                        .map(|i| {
                            if let Some(c) = cell.as_ref() {
                                if i == c.row {
                                    return new_file_row(
                                        c,
                                        &me_box,
                                        muted,
                                        danger,
                                        input_bg,
                                        border_focused,
                                    );
                                }
                                if i == c.row + 1 {
                                    if let Some(why) = c.error.clone() {
                                        return div()
                                            .debug_selector(|| "status-new-file-error".into())
                                            .w_full()
                                            .h(px(crate::zoom::scale(LIST_ROW_H)))
                                            .px(zpx(8.0))
                                            .flex()
                                            .items_center()
                                            .text_sm()
                                            .text_color(danger)
                                            .truncate()
                                            .child(format!("\u{2717} {why}"))
                                            .into_any_element();
                                    }
                                }
                            }
                            let Some(v) = views.get(i).cloned() else {
                                return div().into_any_element();
                            };
                            let r = v.row.clone();
                            let (glyph, class) = status_glyph(r.status);
                            let color: Hsla = [local, warning, danger, remote][class as usize];
                            let (me_click, me_button, me_menu) =
                                (me.clone(), me.clone(), me.clone());
                            let menu_path = r.path.clone();
                            let (focus, paths) = (focus.clone(), v.drag.paths.clone());
                            let folder_path = r.path.clone();
                            let button_label = if r.folder {
                                match section {
                                    StatusSection::Unstaged => msg::status_pane::STAGE_FOLDER.get(),
                                    StatusSection::Staged => msg::status_pane::UNSTAGE_FOLDER.get(),
                                }
                            } else {
                                section.row_label()
                            };
                            let is_folder = r.folder;
                            // The row as it looks; `live` off: with nothing it answers, drawn again by the copy
                            // that follows the pointer while the row is carried (its button shown, as on the
                            // hovered row it was picked up from).
                            let look = {
                                let (v, r) = (v.clone(), r.clone());
                                move |live: bool| -> gpui_kit::Div {
                                    let paths = paths.clone();
                                    let folder_path = folder_path.clone();
                                    let me_button = me_button.clone();
                                    h_flex()
                                        .w_full()
                                        .h(px(crate::zoom::scale(LIST_ROW_H)))
                                        .px(zpx(8.0))
                                        .pl(px(crate::zoom::scale(8.0 + r.depth as f32 * 14.0)))
                                        .gap(zpx(6.0))
                                        .items_center()
                                        .when(v.selected, |d| d.bg(selection))
                                        .when(v.cursor, |d| {
                                            d.bg(selection).font_weight(FontWeight::BOLD)
                                        })
                                        .child(if r.folder {
                                            div()
                                                .flex_none()
                                                .live_selector(live, move || {
                                                    format!("wip-fold-{id}-{i}")
                                                })
                                                .text_color(muted)
                                                .child(if r.collapsed {
                                                    COLLAPSED
                                                } else {
                                                    EXPANDED
                                                })
                                                .into_any_element()
                                        } else {
                                            div()
                                                .w(zpx(14.0))
                                                .flex_none()
                                                .text_color(color)
                                                .child(glyph)
                                                .into_any_element()
                                        })
                                        .child(if r.folder {
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(muted)
                                                .child(format!("{}/", r.label()))
                                                .into_any_element()
                                        } else {
                                            let (name, suffix) = r.parts();
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .h_full()
                                                .flex()
                                                .text_sm()
                                                .child(crate::util::path_label::path_label(
                                                    crate::util::path_label::PathLook::row(
                                                        format!("wip-name-{id}-{i}").into(),
                                                        name,
                                                        suffix,
                                                        r.path.clone(),
                                                        text,
                                                        muted,
                                                    ),
                                                ))
                                                .into_any_element()
                                        })
                                        // A folded folder says how many files are behind it.
                                        .when(r.folder && r.hidden > 0, |d| {
                                            d.child(
                                                div()
                                                    .flex_none()
                                                    .text_sm()
                                                    .text_color(muted)
                                                    .child(format!("({})", r.hidden)),
                                            )
                                        })
                                        .when(v.lfs, |d| {
                                            d.child(
                                                div()
                                                    .live_selector(live, move || {
                                                        format!("wip-lfs-{id}-{i}")
                                                    })
                                                    .flex_none()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(accent)
                                                    .child("LFS"),
                                            )
                                        })
                                        .when_some(v.locked_by.clone(), |d, who| {
                                            d.child(
                                                div()
                                                    .flex_none()
                                                    .text_xs()
                                                    .text_color(warning)
                                                    .child(msg::status_list::locked_by(&who)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .live_selector(live, move || {
                                                    format!("wip-row-button-{id}-{i}")
                                                })
                                                .id((id, i + 1_000_000))
                                                .flex_none()
                                                .when(live, |d| {
                                                    d.invisible()
                                                        .group_hover("wip-row", |s| s.visible())
                                                        .cursor_pointer()
                                                })
                                                .px_1()
                                                .rounded(zpx(2.0))
                                                .text_xs()
                                                .text_color(accent)
                                                .bg(hover)
                                                .child(button_label)
                                                .when(live, |d| {
                                                    d.on_click(move |_, _, cx| {
                                                        cx.stop_propagation();
                                                        let paths: Vec<std::path::PathBuf> =
                                                            paths.iter().map(Into::into).collect();
                                                        let folder = folder_path.clone();
                                                        let _ = me_button.update(cx, |this, cx| {
                                                            if is_folder {
                                                                this.stage_folder(
                                                                    &folder,
                                                                    section
                                                                        == StatusSection::Unstaged,
                                                                    cx,
                                                                )
                                                            } else {
                                                                this.stage_paths(
                                                                    paths,
                                                                    section
                                                                        == StatusSection::Unstaged,
                                                                    cx,
                                                                )
                                                            }
                                                        });
                                                    })
                                                }),
                                        )
                                }
                            };
                            let copy = look.clone();
                            look(true)
                                .debug_selector(move || format!("wip-row-{id}-{i}"))
                                .id((id, i))
                                .group("wip-row")
                                // The terminal UI's pointer: a file row is a row (the arrow), a folder row
                                // is clickable chrome (`StatusFolderRow`, the pointing hand).
                                .when(r.folder, |d| d.point_hover())
                                .hover(|d| d.bg(hover))
                                .copy_drag(
                                    Hand::Row,
                                    v.drag.clone(),
                                    drag_copy::look(move |_, _| copy(false).into_any_element()),
                                    |_, _, _| {},
                                )
                                .on_mouse_down(gpui_kit::MouseButton::Right, {
                                    let folder = r.folder;
                                    move |ev, _, cx| {
                                        cx.stop_propagation();
                                        let (path, at) = (menu_path.clone(), ev.position);
                                        if folder {
                                            let _ = me_menu.update(cx, |this, cx| {
                                                this.folder_row_menu(path, section, at, cx)
                                            });
                                            return;
                                        }
                                        let side = match section {
                                            StatusSection::Unstaged => {
                                                crate::ref_target::FileSide::Unstaged
                                            }
                                            StatusSection::Staged => {
                                                crate::ref_target::FileSide::Staged
                                            }
                                        };
                                        let _ = me_menu.update(cx, |this, cx| {
                                            this.file_row_menu(path, side, at, cx)
                                        });
                                    }
                                })
                                .on_click(move |ev, window, cx| {
                                    focus.focus(window, cx);
                                    let mods = ev.modifiers();
                                    let double = ev.click_count() >= 2;
                                    let ix = i;
                                    let _ = me_click.update(cx, |this, cx| {
                                        this.click_row_as(section, ix, mods, double, cx);
                                    });
                                })
                                .into_any_element()
                        })
                        .collect()
                })
                .size_full()
                .track_scroll(scroll),
            )
            .child(Scrollbar::vertical(scroll))
    }

    /// One section box: title with its fold arrow and count, the bulk button at the right of the header, the
    /// list, and the drop target of the other list.
    fn section_box(
        &self,
        section: StatusSection,
        height: BoxHeight,
        scroll: &UniformListScrollHandle,
        cx: &mut Context<Self>,
        skin: &Skin,
    ) -> gpui_kit::Div {
        let (rows, files) = self.section_view(section);
        let count = files.len();
        let folded = self.collapsed_sections.contains(&section);
        // The list it opened a diff from stays the focused pane while that diff has the keys (`status_held`).
        let active = (self.files_focused || (self.status_held && self.diff_has_keys))
            && self.active_section() == section;
        let cell = match section {
            StatusSection::Unstaged => self.new_file_cell(&rows),
            StatusSection::Staged => None,
        };
        let views = self.row_views(section, rows, &files);
        let title_color = if active { skin.accent } else { skin.muted };
        let more = self.bulk_more.get()[section_slot(section)];
        let bulk = if more {
            let list = match section {
                StatusSection::Unstaged => crate::pane_menu::PaneList::Unstaged,
                StatusSection::Staged => crate::pane_menu::PaneList::Staged,
            };
            let id: &'static str = match section {
                StatusSection::Unstaged => "stage-all-more",
                StatusSection::Staged => "unstage-all-more",
            };
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .on_click(cx.listener(move |_, ev: &gpui_kit::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let at = ev.position();
                    cx.emit(super::RightEvent::StatusBulkMenu { list, at })
                }))
                .px_1()
                .rounded(zpx(2.0))
                .text_xs()
                .text_color(skin.accent)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child("\u{22EF}")
        } else {
            match section {
                StatusSection::Unstaged => div()
                    .id("stage-all")
                    .debug_selector(|| "stage-all".to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.stage_all(cx)
                    })),
                StatusSection::Staged => div()
                    .id("unstage-all")
                    .debug_selector(|| "unstage-all".to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.unstage_all(cx)
                    })),
            }
            .px_1()
            .rounded(zpx(2.0))
            .text_xs()
            .text_color(skin.accent)
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(section.bulk_label())
        };
        let box_id: &'static str = match section {
            StatusSection::Unstaged => "wip-box-unstaged",
            StatusSection::Staged => "wip-box-staged",
        };
        let head = h_flex()
            .id((box_id, 1usize))
            .relative()
            .flex_none()
            .h(zpx(BOX_HEAD_H))
            .px(zpx(8.0))
            .items_center()
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(
                div()
                    .debug_selector(move || format!("{box_id}-title"))
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(title_color)
                    .child(self.section_title(section, count)),
            )
            .child(div().flex_1())
            .child(bulk)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(section, cx)))
            .on_mouse_down(gpui_kit::MouseButton::Right, {
                let me = cx.entity().downgrade();
                let list = match section {
                    StatusSection::Unstaged => crate::pane_menu::PaneList::Unstaged,
                    StatusSection::Staged => crate::pane_menu::PaneList::Staged,
                };
                move |ev, _, cx| {
                    cx.stop_propagation();
                    let at = ev.position;
                    let _ = me.update(cx, |_, cx| {
                        cx.emit(super::RightEvent::StatusEmptyMenu { list, at })
                    });
                }
            });
        let drop_tint = crate::util::focus_mark::tint(skin);
        v_flex()
            .w_full()
            .child(head)
            // Its share of the band (`boxes_band`): never below its title, and an open box keeps a row.
            .map(|d| match height {
                BoxHeight::Fixed(h) => d.flex_none().h(px(h)),
                BoxHeight::Rest => d.flex_1().min_h(px(if folded {
                    folded_box_h()
                } else {
                    open_box_min_h()
                })),
            })
            .relative()
            .children(self.badge_of(NavTarget::StatusSection(section), skin, cx))
            .debug_selector(move || box_id.to_string())
            .can_drop(move |d, _, _| {
                d.downcast_ref::<Arc<DraggedFiles>>()
                    .is_some_and(|d| d.from != section)
            })
            .drag_over::<Arc<DraggedFiles>>(move |s, _, _, _| s.bg(drop_tint))
            .on_drop(cx.listener(move |this, d: &Arc<DraggedFiles>, _, cx| {
                this.drop_files(section, d, cx)
            }))
            .when(!folded, |d| {
                d.child(self.status_list(section, views, cell, scroll, cx, skin))
            })
            // The list with the keyboard: the lines around the box lit (`util::focus_mark`), its
            // header as it always is.
            .when(active, |d| d.child(crate::util::focus_mark::area(box_id)))
    }

    /// "N file changes on <branch>" with the conflicts, the header's words.
    pub fn wip_title(&self) -> String {
        let conflicts = self.conflict_count();
        let n = self.status.files.len() as u64;
        if conflicts > 0 {
            msg::status_list::title_changes_conflicted(n, &self.branch, conflicts as u64)
        } else {
            msg::status_list::title_changes(n, &self.branch)
        }
        .trim()
        .to_string()
    }

    /// The header: the discard button at the left, "N file changes on <branch>", the AI sparkle at the right.
    fn wip_header(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::Div {
        let title = self.wip_title();
        let tip = |what: &'static str| {
            move |window: &mut Window, cx: &mut gpui_kit::App| {
                crate::util::tip::guard(
                    gpui_kit::component::tooltip::Tooltip::new(what.to_string()).build(window, cx),
                    window,
                    cx,
                )
            }
        };
        h_flex()
            .debug_selector(|| super::FIRST_TITLE.to_string())
            .flex_none()
            .h(zpx(super::TITLE_ROW_H))
            // The pane's first title row: it leaves the collapse chevron its room.
            .pl(zpx(super::DIVIDER_W + super::CHEVRON_ROOM))
            .gap(zpx(8.0))
            .items_center()
            .child(
                div()
                    .id("discard-all")
                    .debug_selector(|| "discard-all".to_string())
                    .flex()
                    .items_center()
                    .px(zpx(5.0))
                    .py(zpx(2.0))
                    .rounded(zpx(2.0))
                    .bg(skin.tb_bg)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .tooltip(tip(msg::status_list::DISCARD_ALL.get()))
                    // The trash can of the shared icon set, in the danger colour.
                    .child(
                        div()
                            .debug_selector(|| "discard-all-trash".to_string())
                            .child(
                                gpui_kit::component::Icon::new(gpui_kit::assets::IconName::Trash)
                                    .size(zpx(12.0))
                                    .text_color(skin.danger),
                            ),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.discard_all(window, cx))),
            )
            .child(
                div()
                    .debug_selector(|| "wip-title".to_string())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(title),
            )
            .children(self.explain_button(skin, cx))
    }

    /// The AI "Explain working changes" sparkle at the header's right end; absent while AI is off.
    #[cfg(feature = "ai")]
    fn explain_button(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::Stateful<gpui_kit::Div>> {
        use gitpoulpi_app::palette::PaletteCommand as C;
        if !crate::ai::enabled() {
            return None;
        }
        Some(
            div()
                .id("explain-wip")
                .debug_selector(|| "explain-wip".to_string())
                .px(zpx(6.0))
                .rounded(zpx(2.0))
                .bg(skin.tb_bg)
                .text_color(skin.info)
                .text_xs()
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(crate::ai::SPARK)
                .on_click(cx.listener(|_, _, window, cx| {
                    crate::commands::run_later(
                        crate::commands::Command::Palette(C::AiExplainWip),
                        window,
                        cx,
                    );
                })),
        )
    }

    #[cfg(not(feature = "ai"))]
    fn explain_button(
        &self,
        _: &Skin,
        _: &mut Context<Self>,
    ) -> Option<gpui_kit::Stateful<gpui_kit::Div>> {
        None
    }

    /// The two boxes between the Path / Tree row and the commit form. Two open boxes share the band in
    /// halves whatever they hold (the odd pixel to the lower one), so the Staged Files header stays where
    /// it is while files come and go, and each scrolls inside; a folded box keeps its header and the other
    /// takes the rest (the terminal UI's rule, `gitpoulpi_app::status_rows::section_heights`). The band
    /// never shrinks below both headers and a row each, folded or not, so folding never moves the form.
    fn boxes_band(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::Div {
        let expanded = StatusSection::ORDER.map(|s| !self.collapsed_sections.contains(&s));
        let gap = crate::zoom::scale(BOX_GAP);
        let measured = self.wip_band.get();
        let avail = (measured - gap).max(0.0).floor() as u32;
        let heights = gitpoulpi_app::status_rows::section_heights(
            avail,
            expanded,
            folded_box_h().round() as u32,
        );
        // The box that takes the rest is laid out by the band itself (no pixel of lag on a resize); the
        // other gets its share. Before the band was first measured, two open boxes split it evenly.
        let (upper, lower) = match expanded {
            [true, true] if measured > 0.0 => (
                BoxHeight::Fixed((heights[0] as f32).max(open_box_min_h())),
                BoxHeight::Rest,
            ),
            [true, true] => (BoxHeight::Rest, BoxHeight::Rest),
            [true, false] => (BoxHeight::Rest, BoxHeight::Fixed(folded_box_h())),
            [false, true] => (BoxHeight::Fixed(folded_box_h()), BoxHeight::Rest),
            [false, false] => (
                BoxHeight::Fixed(folded_box_h()),
                BoxHeight::Fixed(folded_box_h()),
            ),
        };
        let cell = self.wip_band.clone();
        let me = cx.entity().downgrade();
        let more_cell = self.bulk_more.clone();
        let titles = StatusSection::ORDER.map(|s| (self.section_title_text(s), s.bulk_label()));
        let probe = gpui_kit::canvas(
            move |b, window, cx| {
                let h = b.size.height.as_f32();
                let more = titles.clone().map(|(title, bulk)| {
                    !bulk_fits(b.size.width.as_f32(), &title, bulk, window, cx)
                });
                let moved = more != more_cell.get();
                more_cell.set(more);
                if (cell.get() - h).abs() > 0.5 || moved {
                    cell.set(h);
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
        v_flex()
            .debug_selector(|| "wip-boxes".to_string())
            .relative()
            .flex_1()
            .min_h(px(2.0 * open_box_min_h() + gap))
            .child(probe)
            .child(self.section_box(StatusSection::Unstaged, upper, &self.scroll, cx, skin))
            .child(crate::util::splitter::rule("wip-boxes-rule", skin).h(px(gap)))
            .child(self.section_box(StatusSection::Staged, lower, &self.scroll_staged, cx, skin))
    }

    pub(super) fn wip_view(
        &self,
        window: &mut Window,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let boxes = if self.view_all {
            v_flex()
                .flex_1()
                .min_h_0()
                .child(self.wip_all_box(skin, cx))
                .into_any_element()
        } else {
            self.boxes_band(skin, cx).into_any_element()
        };
        v_flex()
            .size_full()
            .gap(zpx(4.0))
            .child(self.wip_header(skin, cx))
            .child(self.wip_controls(window, skin, cx))
            // One hairline between the controls and the lists, one between the lists and the form.
            .child(crate::util::splitter::rule("wip-lists-rule", skin).h(px(1.0)))
            .children(self.lfs_banner.clone().map(|text| {
                div()
                    .id("lfs-banner")
                    .debug_selector(|| "lfs-banner".to_string())
                    .flex_none()
                    .px(zpx(8.0))
                    .text_xs()
                    .text_color(skin.warning)
                    .cursor_pointer()
                    .child(text)
                    .on_click(|_, _, cx| cx.open_url(gitpoulpi_core::domain::LFS_INSTALL_URL))
            }))
            .child(boxes)
            .child(crate::util::splitter::rule("wip-form-rule", skin).h(px(1.0)))
            .child(self.composer_view(window, skin, cx))
    }
}

/// A folded box: its header.
fn folded_box_h() -> f32 {
    crate::zoom::scale(BOX_HEAD_H)
}

/// The least an open box keeps: its header and one row.
fn open_box_min_h() -> f32 {
    folded_box_h() + crate::zoom::scale(LIST_ROW_H)
}

/// The new-file box over its row: the muted folder prefix when the folder has no row, the field, Enter and
/// Esc its own.
fn new_file_row(
    c: &super::new_file::NewFileCell,
    me: &gpui_kit::WeakEntity<RightPanel>,
    muted: Hsla,
    danger: Hsla,
    input_bg: Hsla,
    border_focused: Hsla,
) -> gpui_kit::AnyElement {
    use super::new_file::{NewFileCancel, NewFileConfirm, CONTEXT};
    use gpui_kit::component::Sizable as _;
    let (me_ok, me_esc) = (me.clone(), me.clone());
    h_flex()
        .id("status-new-file")
        .debug_selector(|| "status-new-file".into())
        .key_context(CONTEXT)
        .w_full()
        .h(px(crate::zoom::scale(LIST_ROW_H)))
        .pr(zpx(8.0))
        .pl(px(crate::zoom::scale(8.0 + c.depth as f32 * 14.0)))
        .gap(zpx(4.0))
        .items_center()
        .on_action(move |_: &NewFileConfirm, _, cx| {
            let _ = me_ok.update(cx, |this, cx| this.confirm_new_file(cx));
        })
        .on_action(move |_: &NewFileCancel, window, cx| {
            let _ = me_esc.update(cx, |this, cx| this.end_new_file(window, cx));
        })
        // A click in the box is the field's, not the list's.
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .children(
            c.prefix
                .clone()
                .map(|p| div().flex_none().text_sm().text_color(muted).child(p)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(zpx(20.0))
                .flex()
                .items_center()
                .bg(input_bg)
                .border_1()
                .border_color(if c.error.is_some() {
                    danger
                } else {
                    border_focused
                })
                .child(
                    gpui_kit::component::input::Input::new(&c.input)
                        .xsmall()
                        .appearance(false)
                        .bordered(false),
                ),
        )
        .into_any_element()
}

/// The slot of `section` in `RightPanel::bulk_more`.
fn section_slot(section: StatusSection) -> usize {
    match section {
        StatusSection::Unstaged => 0,
        StatusSection::Staged => 1,
    }
}

/// Whether a box `width` wide holds its bulk button's label beside its `title` (the terminal UI's
/// `status_bulk_button_layout`, in pixels): the header's paddings, the bold title, the label
/// and its button padding, and a little air between them.
fn bulk_fits(width: f32, title: &str, bulk: &str, window: &Window, cx: &gpui_kit::App) -> bool {
    use crate::panels::log::cell_text::shaped;
    let rem = window.rem_size();
    let title_w = shaped(window, cx, title, rem * 0.875, true);
    let bulk_w = shaped(window, cx, bulk, rem * 0.75, false) + 2.0 * rem.as_f32() * 0.25;
    let frame = 2.0 * crate::zoom::scale(8.0);
    width - frame - title_w - crate::zoom::scale(8.0) >= bulk_w
}
