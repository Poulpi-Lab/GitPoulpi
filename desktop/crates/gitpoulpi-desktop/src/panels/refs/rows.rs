//! Drawing the Refs sidebar's rows and section boxes.

use super::*;
use crate::util::drag_copy::{self, CopyDrag as _, Hand, LiveSelector as _};
use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gpui_kit::px;
use std::rc::Rc;

impl RefsPanel {
    /// Records the width of the section body in cells each time it is painted; a change redraws the rows (the
    /// remotes badge picks its form from it).
    fn width_probe(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (cells, me) = (self.body_cells.clone(), cx.entity().downgrade());
        canvas(
            move |b, window, cx| {
                let now = crate::settings::layout::cells_in(b.size.width.as_f32());
                if cells.replace(now) != now {
                    let me = me.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// One row of a section. `live` off: the row as it looks, with nothing it answers and no test selector
    /// (the copy that follows the pointer while the row is carried).
    pub(super) fn row_element(
        me: &WeakEntity<RefsPanel>,
        section: &Arc<Section>,
        ix: usize,
        salt: usize,
        view: &Rc<RowView>,
        pal: &Rc<Palette>,
        live: bool,
    ) -> AnyElement {
        let row = &section.rows[ix];
        let kind = section.kind;
        let (hidden, soloed) = (
            model::row_hidden(section, row, &view.hidden),
            model::row_soloed(section, row, &view.solo),
        );
        let selected = view.cursor.as_deref() == Some(row.key.as_str());
        let color = pal.section[Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0)];
        let (folder, is_head, tag_where, expanded, remote_root) = match &row.kind {
            RowKind::Folder {
                expanded,
                is_remote_root,
                ..
            } => (true, false, None, *expanded, *is_remote_root),
            RowKind::Ref {
                is_head, tag_where, ..
            } => (false, *is_head, *tag_where, false, false),
            // The main worktree is bold, as the checked-out branch is.
            RowKind::Worktree { main, .. } => (false, *main, None, false, false),
            _ => (false, false, None, false, false),
        };
        // A submodule's state glyph sits in the check-mark column, in its colour (`submodules_ui::state_glyph`).
        let sub_glyph = match &row.kind {
            RowKind::Submodule(state) => Some((
                model::submodule_glyph(*state),
                match state {
                    SubmoduleState::UpToDate => pal.section[0],
                    SubmoduleState::Modified => pal.warning,
                    SubmoduleState::Uninitialized => pal.muted,
                    SubmoduleState::Conflicted => pal.danger,
                },
            )),
            _ => None,
        };
        let locked = matches!(row.kind, RowKind::Worktree { locked: true, .. });
        let refish = kind.ref_kind().is_some();
        // Shown in advance (`general.optimistic_display`): drawn as pending until the real refs confirm it.
        let pending = match (&row.kind, kind.ref_kind()) {
            (RowKind::Ref { full_name, .. }, Some(k)) => {
                crate::pending_refs::is_pending_full(k, full_name)
            }
            _ => false,
        };
        // Where a tag lives, in words: the shared tooltip.
        let tip: Option<String> = match &row.kind {
            RowKind::Ref {
                full_name,
                tag_where: Some(_),
                ..
            } => view
                .tags
                .get(full_name)
                .map(|info| tooltip_lines(full_name, info).join("\n")),
            // A branch under a workflow: its type, its parent and how far behind it (the terminal UI's
            // `flow::view::hover_tooltip`).
            RowKind::Ref { full_name, .. } if refish => crate::flow::store::configured()
                .and_then(|view| gitpoulpi_app::flow::view::branch_tooltip(&view, full_name))
                .map(|lines| lines.join("\n")),
            _ => None,
        };
        // A local branch with extra push targets carries the remotes badge: health in colour, the forms of the
        // terminal UI's `multi_remote_badge`, the tooltip in words.
        let badge = match (&row.kind, kind) {
            (RowKind::Ref { full_name, .. }, Kind::Local) => {
                view.multi.get(full_name).and_then(|targets| {
                    use gitpoulpi_app::multi_remote as mr;
                    let color = match mr::health(targets) {
                        mr::Health::InSync => pal.success,
                        mr::Health::Pending => pal.warning,
                        mr::Health::Diverged => pal.danger,
                    };
                    let text = badge_text(
                        targets,
                        &model::shown_label(row),
                        row.depth,
                        view.cells.get(),
                    )?;
                    Some((
                        SharedString::from(text),
                        color,
                        mr::tooltip_lines(full_name, targets).join("\n"),
                        "refs.remotes",
                    ))
                })
            }
            _ => None,
        };
        let (text, muted, accent) = (pal.text, pal.muted, pal.accent);
        let hover_bg = pal.hover;
        let sel_bg = pal.selection;
        let label_color = if hidden {
            muted
        } else if folder {
            // A folder row is muted and bold, as the terminal UI draws it.
            muted
        } else if sub_glyph.is_some() {
            pal.text
        } else {
            color
        };
        let ref_icon = match (&row.kind, kind) {
            (RowKind::Ref { .. }, Kind::Local | Kind::Remote) => {
                Some((AssetIcon::GitBranch, "ref-icon-branch"))
            }
            (RowKind::Ref { .. }, Kind::Tags) => Some((AssetIcon::Tag, "ref-icon-tag")),
            _ => None,
        };
        let me_row = me.clone();
        let (sec_idx, row_idx) = (section.clone(), ix);
        let target = ops::target_of(section, row);
        // The rename box over this branch's row: from the label to the row's end (`sidebar.rs`).
        let renaming = view
            .rename
            .as_ref()
            .filter(|_| live)
            .and_then(|(name, input, error)| {
                matches!(&target, Some(crate::ref_target::RefTarget::Local(n)) if n == name)
                    .then(|| (input.clone(), error.clone()))
            });
        let rename_box = renaming.clone().map(|(input, error)| {
            use gpui_kit::component::input::Input;
            use gpui_kit::component::Sizable as _;
            let (me_ok, me_esc) = (me.clone(), me.clone());
            let refused = error.is_some();
            // The refusal on the row below, painted over it (the terminal UI writes it there).
            let refusal = error.map(|why| {
                gpui_kit::deferred(
                    div()
                        .debug_selector(|| "refs-rename-error".into())
                        .absolute()
                        .top(px(super::row_h()))
                        .left_0()
                        .right_0()
                        .h(px(super::row_h()))
                        .px(zpx(4.0))
                        .flex()
                        .items_center()
                        .bg(pal.bg)
                        .text_sm()
                        .text_color(pal.danger)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(why),
                )
                .with_priority(1)
            });
            h_flex()
                .id(("refs-rename", salt + ix))
                .debug_selector(|| "refs-rename".into())
                .key_context(super::rename::CONTEXT)
                .flex_1()
                .min_w_0()
                .h_full()
                .items_center()
                .on_action(move |_: &super::rename::RenameConfirm, _, cx| {
                    let _ = me_ok.update(cx, |this, cx| this.confirm_rename(cx));
                })
                .on_action(move |_: &super::rename::RenameCancel, window, cx| {
                    let _ = me_esc.update(cx, |this, cx| this.end_rename(window, cx));
                })
                // A click in the box is the field's, not the row's.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(zpx(20.0))
                        .flex()
                        .items_center()
                        .bg(pal.input_bg)
                        .border_1()
                        .border_color(if refused {
                            pal.danger
                        } else {
                            pal.border_focused
                        })
                        .child(
                            Input::new(&input)
                                .xsmall()
                                .appearance(false)
                                .bordered(false),
                        ),
                )
                .children(refusal)
        });
        let draggable = matches!(
            target,
            Some(
                crate::ref_target::RefTarget::Local(_)
                    | crate::ref_target::RefTarget::Remote(_)
                    | crate::ref_target::RefTarget::Tag(_)
            )
        );
        let bounds = view.bounds.clone();
        // The gutter between the check mark and the name (the terminal UI's eye column): blank until the row is
        // hovered, the hide-in-graph eye then; a hidden ref keeps the crossed eye; while Solo owns the column a
        // filled ring for a soloed ref and an empty one for the rest. A click does what the mark says.
        let soloing = refish && !view.solo.is_empty();
        let gutter = {
            let (me, section, row) = (me.clone(), section.clone(), row.clone());
            let shown = soloing || hidden;
            let cell = div()
                .id(("ref-gutter", salt + ix))
                .live_selector(live, move || format!("ref-gutter-{}", salt + ix))
                .w(zpx(14.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .when(refish, |d| d.cursor_pointer());
            if !refish {
                cell
            } else if soloing {
                // The terminal UI's `○` / `◎`, drawn as rings the size of the row's letters: the
                // interface font has no `◎` of its own and the fallback one is a speck.
                let ring = if soloed { accent } else { muted };
                cell.child(
                    div()
                        .live_selector(live, move || format!("ref-solo-mark-{}", salt + ix))
                        .flex_none()
                        .size(zpx(11.0))
                        .rounded_full()
                        .border(px(1.5))
                        .border_color(ring)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(soloed, |d| {
                            d.child(div().size(zpx(5.0)).rounded_full().bg(ring))
                        }),
                )
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = me.update(cx, |this, cx| this.solo_row(&section, &row, cx));
                })
            } else {
                cell.when(!shown, |d| {
                    d.opacity(0.0).group_hover("ref-row", |s| s.opacity(1.0))
                })
                .child(
                    Icon::new(if hidden {
                        AssetIcon::EyeOff
                    } else {
                        AssetIcon::Eye
                    })
                    .size(zpx(12.0))
                    .text_color(muted),
                )
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = me.update(cx, |this, cx| this.hide_row(&section, &row, cx));
                })
            }
        };
        h_flex()
            .id(("ref-row", salt + ix))
            .live_selector(live, move || format!("ref-row-{}", salt + ix))
            .when(live, |d| d.group("ref-row"))
            .w_full()
            .h(px(super::row_h()))
            .flex_none()
            .items_center()
            .gap(zpx(5.0))
            // The check mark keeps one column at the row's left whatever the depth: the indent comes after it.
            .pl(zpx(8.0))
            .pr(zpx(4.0))
            // Only the focused pane paints its selection (`sidebar.rs`: three highlights at once read
            // as three selected rows).
            .when(selected && view.focused, |d| {
                d.bg(sel_bg).child(
                    div()
                        .absolute()
                        .size_0()
                        .live_selector(live, || "refs-selection-bg".into()),
                )
            })
            .when(live, |d| d.hover(move |d| d.bg(hover_bg)))
            .when(selected && live, |d| {
                d.child(
                    canvas(
                        move |b, _, _| {
                            *bounds.borrow_mut() = Some(b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .child(
                div()
                    .live_selector(live, move || format!("ref-check-{}", salt + ix))
                    .w(zpx(12.0))
                    .flex_none()
                    .text_xs()
                    .text_color(sub_glyph.map_or(text, |(_, c)| c))
                    .child(if let Some((glyph, _)) = sub_glyph {
                        glyph
                    } else if folder || matches!(row.kind, RowKind::Worktree { .. }) {
                        ""
                    } else if is_head {
                        "\u{2713}"
                    } else {
                        ""
                    }),
            )
            // The indent of a row inside folders, between the check mark's column and the rest (one gap of the
            // row is already there).
            .when(row.depth > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(crate::zoom::scale(row.depth as f32 * 14.0 - 5.0))),
                )
            })
            .child(gutter)
            .when(folder, |d| {
                d.child(
                    Icon::new(if expanded {
                        AssetIcon::ChevronDown
                    } else {
                        AssetIcon::ChevronRight
                    })
                    .size(zpx(11.0))
                    .text_color(muted),
                )
                .child(
                    Icon::new(if remote_root {
                        AssetIcon::Globe
                    } else if expanded {
                        AssetIcon::FolderOpen
                    } else {
                        AssetIcon::Folder
                    })
                    .size(zpx(14.0))
                    .text_color(if remote_root { color } else { pal.folder }),
                )
            })
            // A branch or tag row: its small icon before the name, in the row's colour (a folder keeps its
            // folder, a remote its globe).
            .when_some(ref_icon, |d, (icon, name)| {
                d.child(
                    div()
                        .live_selector(live, move || format!("{name}-{}", salt + ix))
                        .flex_none()
                        .flex()
                        .items_center()
                        .child(Icon::new(icon).size(zpx(14.0)).text_color(label_color)),
                )
            })
            .when_some(rename_box, |d, b| d.child(b))
            .when(renaming.is_none(), |d| d.child(
                div()
                    .live_selector(live, move || format!("ref-label-{}", salt + ix))
                    // Never cut with "...": the section scrolls sideways to it, as the terminal UI's.
                    .flex_none()
                    .whitespace_nowrap()
                    .text_sm()
                    .text_color(label_color)
                    // Bold as the terminal UI: a folder, the checked-out branch, and the selected row of the
                    // pane with the keyboard (`is_checked_out || (is_active && selected)`).
                    .when(folder || is_head || (selected && view.focused), |d| {
                        d.font_weight(FontWeight::BOLD)
                    })
                    .when(hidden, |d| d.opacity(0.6))
                    .when(pending, |d| d.italic().opacity(0.6))
                    // The terminal UI draws a `/`-folder with its slash (`feature/`); a remote's own node
                    // (`origin`) has none.
                    .child(SharedString::from(if locked {
                        format!("\u{1F512} {}", model::shown_label(row))
                    } else {
                        model::shown_label(row)
                    })),
            ))
            .when(
                remote_root
                    && matches!(&row.kind, RowKind::Folder { path, .. } if view.leftovers.contains(path)),
                |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_sm()
                            .text_color(muted)
                            .child(SharedString::from(gitpoulpi_i18n::msg::remotes::LEFTOVER_NOTE.get())),
                    )
                },
            )
            .when_some(badge.filter(|_| renaming.is_none()), |d, (text, color, tip, command)| {
                let me = me.clone();
                let kind = section.kind;
                d.child(
                    div()
                        .id(("ref-badge", salt + ix))
                        .live_selector(live, move || format!("ref-badge-{}", salt + ix))
                        .flex_none()
                        .text_xs()
                        .text_color(color)
                        .cursor_pointer()
                        .child(text)
                        .tooltip(move |window, cx| {
                            crate::util::tip::guard(gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx), window, cx)
                        })
                        // A click on the badge edits the remotes of the branch (the row's `u` key).
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            let _ = me.update(cx, |this, cx| this.select(kind, ix, cx));
                            crate::commands::run_id(command, window, cx);
                        }),
                )
            })
            .when_some(tag_where, |d, w| {
                d.child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(match w {
                            TagWhere::Local | TagWhere::Differs => pal.warning,
                            TagWhere::Remote => pal.section[1],
                            TagWhere::Both => muted,
                        })
                        .child(model::tag_glyph(w)),
                )
            })
            // The marker sits right after the tag's name, as in the terminal UI.
            .when(renaming.is_none(), |d| d.child(div().flex_1()))
            .when_some(tip.filter(|_| live), |d, tip| {
                d.tooltip(move |window, cx| {
                    crate::panels::log::tips::note(&tip);
                    crate::util::tip::guard(gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx), window, cx)
                })
            })
            .when(live, |d| {
                d.on_mouse_down(MouseButton::Right, {
                    let (me, section) = (me.clone(), section.clone());
                    move |ev, window, cx| {
                        cx.stop_propagation();
                        let at = ev.position;
                        // The terminal UI takes the keyboard to the pane only for a folder's menu (a remote's
                        // own row included); a ref, stash, submodule or worktree row leaves it where it was.
                        let folder = matches!(
                            section.rows.get(ix).map(|r| &r.kind),
                            Some(RowKind::Folder { .. })
                        );
                        let _ = me.update(cx, |this, cx| {
                            if folder {
                                window.focus(&this.focus, cx);
                            }
                            this.row_menu(section.kind, ix, at, cx)
                        });
                    }
                })
                .when_some(target.clone().filter(|_| draggable), |d, t| {
                    let copy = {
                        let (me, section, view, pal) = (me.clone(), section.clone(), view.clone(), pal.clone());
                        drag_copy::look(move |_, _| {
                            if ix < section.rows.len() {
                                Self::row_element(&me, &section, ix, salt, &view, &pal, false)
                            } else {
                                div().into_any_element()
                            }
                        })
                    };
                    d.copy_drag(Hand::Row, DraggedRef(t, false), copy, |v, _, _| {
                        super::drop_lit::note(&v.0)
                    })
                })
                // While a ref is carried: lit when this row can take it.
                .children(target.as_ref().and_then(|t| {
                    super::drop_lit::overlay(
                        ("ref-row-lit", salt + ix),
                        format!("ref-row-{}", salt + ix),
                        std::slice::from_ref(t),
                        pal.accent,
                    )
                }))
                .on_drop({
                    let (me, section) = (me.clone(), section.clone());
                    move |dragged: &DraggedRef, window, cx| {
                        let (source, at) = (dragged.0.clone(), window.mouse_position());
                        let from_pill = dragged.1;
                        let _ = me.update(cx, |this, cx| {
                            this.row_dropped(source, from_pill, section.kind, ix, at, cx)
                        });
                    }
                })
                .on_click(move |ev, window, cx| {
                    let section = sec_idx.clone();
                    let double = ev.click_count() >= 2;
                    let _ = me_row.update(cx, |this, cx| {
                        window.focus(&this.focus, cx);
                        this.select(section.kind, row_idx, cx);
                        if double && !matches!(section.rows[row_idx].kind, RowKind::Folder { .. }) {
                            this.row_double_click(section.kind, row_idx, cx);
                            return;
                        }
                        let row = &section.rows[row_idx];
                        match row.kind {
                            RowKind::Folder { .. } => {
                                let row = row.clone();
                                this.toggle_folder(&section, &row, None, cx);
                            }
                            _ => {
                                if let Some(oid) = row.target() {
                                    cx.emit(RefsEvent::Clicked(oid));
                                }
                            }
                        }
                    });
                })
            })
            .into_any_element()
    }

    pub(super) fn section_box(
        &mut self,
        si: usize,
        pal: &Palette,
        border: Hsla,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let section = self.sections[si].clone();
        let kind = section.kind;
        let ki = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        let color = pal.section[ki];
        let open = !self.closed.contains(&kind);
        let rows = section.rows.len();
        // Its part of the pane's height (`fit.rs`): open with rows, it shares the pane with the others.
        let slot = super::fit::Slot::Refs(ki);
        let share = self.fitted.borrow().get(&slot).copied();
        // The rows shown whole in what the body was last given, over its bottom strip.
        let list_h = self.bodies.borrow().get(&slot).map(|h| {
            super::fit::whole_rows(*h, super::row_h(), crate::zoom::scale(8.0)) as f32
                * super::row_h()
                + crate::zoom::scale(8.0)
        });
        let soloing = !self.solo.is_empty() && kind.ref_kind().is_some();
        let count_text = if soloing {
            let soloed = section
                .names
                .iter()
                .filter(|n| self.solo.contains(*n))
                .count();
            format!("{} ({soloed}/{})", kind.title(), section.count)
        } else {
            format!("{} ({})", kind.title(), section.count)
        };
        let scroll = self.scrolls.entry(kind).or_default().clone();
        let view = Rc::new(RowView {
            tags: self.tags.clone(),
            bounds: self.row_bounds.clone(),
            cells: self.body_cells.clone(),
            hidden: self.hidden.clone(),
            solo: self.solo.clone(),
            leftovers: self.leftover_remotes(),
            multi: Arc::new(self.multi_remote_targets()),
            cursor: self
                .cursor
                .as_ref()
                .filter(|(k, _)| *k == kind)
                .map(|(_, key)| key.clone()),
            focused: self.pane_focused,
            rename: self.rename_cell().filter(|_| kind == Kind::Local),
        });
        let me = cx.entity().downgrade();
        let salt = (ki + 1) * 1_000_000;
        let pal_rows = Rc::new(pal.clone());
        let rows_section = section.clone();
        // The terminal UI scrolls a section sideways rather than cut a long name (`hscroll.rs`): the
        // list is as wide as its widest row (measured on the longest label) and scrolls on the x axis.
        let widest = section
            .rows
            .iter()
            .enumerate()
            .max_by_key(|(_, r)| model::shown_label(r).chars().count() + usize::from(r.depth) * 3)
            .map(|(ix, _)| ix);
        let list = uniform_list(
            SharedString::from(format!("refs-{ki}")),
            rows,
            move |range: Range<usize>, _window, _cx| {
                range
                    .map(|ix| {
                        Self::row_element(&me, &rows_section, ix, salt, &view, &pal_rows, true)
                    })
                    .collect::<Vec<_>>()
            },
        )
        .size_full()
        // The body is its rows plus a strip at the bottom (`body_px`): a section given fewer rows than it
        // holds shows whole rows over that strip, never the top of the next one (the terminal UI keeps
        // whole rows in every section).
        .pb(px(crate::zoom::scale(8.0)))
        .with_width_from_item(widest)
        .with_horizontal_sizing_behavior(gpui_kit::ListHorizontalSizingBehavior::Unconstrained)
        .track_scroll(&scroll);
        // The section the keys act on, while the pane has the keyboard: the lines around it lit
        // (`util::focus_mark`), drawn after its rows; its header looks the same either way.
        let marked = self.mark_sections && self.active_kind() == Some(kind);
        // The terminal UI lifts the header's title span (chevron, icon, name) while the pointer is on the
        // header (`hover_style`): the same here, the header's group lighting its title.
        let group: SharedString = format!("sec-head-{si}").into();
        let title_hover = pal.hover;
        // What follows the pointer while the header is carried to another place (`order.rs`): the header's
        // title as it looks, faded, as a carried ref row is.
        let head_copy = {
            let (pal, count_text) = (pal.clone(), count_text.clone());
            drag_copy::look(move |_, _| {
                h_flex()
                    .h(zpx(28.0))
                    .px(zpx(4.0))
                    .items_center()
                    .child(section_title(kind, open, color, &count_text, &pal))
                    .into_any_element()
            })
        };
        let header = h_flex()
            .id(("sec-head", si))
            .debug_selector(move || format!("sec-head-{si}"))
            .group(group.clone())
            .relative()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(4.0))
            .gap(zpx(6.0))
            .items_center()
            .point_hover()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(kind, cx)))
            // The terminal UI: every section's header opens the section's own menu (fold, maximize, hide all),
            // which leads on to the checklist.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(RefsEvent::PaneMenu {
                        menu: this.section_menu(kind),
                        at: ev.position,
                    });
                }),
            )
            .child(
                section_title(kind, open, color, &count_text, pal)
                    .debug_selector(move || format!("sec-title-{si}"))
                    .group_hover(group, move |s| s.bg(title_hover)),
            )
            .child(div().flex_1())
            // A drag of the header carries the section to another place: the line between two sections
            // shows where it lands (`section_drop`), the drop moves it there.
            .copy_drag(
                Hand::Row,
                super::order::DraggedSection(kind),
                head_copy,
                |_, _, _| {},
            )
            .when_some(ops::plus_command(kind), |d, command| {
                let hover = pal.hover;
                d.child(
                    div()
                        .id(("sec-plus", si))
                        .flex_none()
                        .p(zpx(3.0))
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(
                            Icon::new(AssetIcon::Plus)
                                .size(zpx(13.0))
                                .text_color(pal.muted),
                        )
                        // The hover label of the terminal UI's header `+`.
                        .tooltip(move |window, cx| {
                            crate::util::tip::guard(
                                gpui_kit::component::tooltip::Tooltip::new(plus_tip(kind))
                                    .build(window, cx),
                                window,
                                cx,
                            )
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            crate::commands::run_id(command, window, cx);
                        }),
                )
            });
        // No box: the section spans the pane, a hairline (its splitter) under it.
        let _ = border;
        let mut boxed = v_flex()
            .debug_selector(move || format!("sec-box-{si}"))
            .relative()
            .w_full()
            .overflow_hidden()
            // A carried header over this section: the upper half means the gap above it, the lower half the
            // gap under it.
            .on_drag_move::<super::order::DraggedSection>(cx.listener(
                move |this, ev: &gpui_kit::DragMoveEvent<super::order::DraggedSection>, _, cx| {
                    let (b, p) = (ev.bounds, ev.event.position);
                    if !b.contains(&p) {
                        return;
                    }
                    let gap = if p.y < b.center().y { si } else { si + 1 };
                    this.note_section_drop(ev.drag(cx).0, gap, cx);
                },
            ))
            .child(header);
        if open && rows > 0 {
            let body = div()
                .id(("sec-body", si))
                .relative()
                .debug_selector(move || format!("sec-body-{si}"))
                .when(kind.ref_kind().is_some(), |d| {
                    d.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            cx.emit(RefsEvent::PaneMenu {
                                menu: this.section_menu(kind),
                                at: ev.position,
                            });
                        }),
                    )
                })
                .flex_1()
                .min_h_0()
                .child(
                    // The list in whole rows of the body (a section given less than its rows never shows
                    // the top of the next one); what is left under it stays blank.
                    div()
                        .debug_selector(move || format!("sec-list-{si}"))
                        .relative()
                        .w_full()
                        .map(|d| match list_h {
                            Some(h) => d.h(px(h)),
                            None => d.h_full(),
                        })
                        .child(list)
                        .child(Scrollbar::vertical(&scroll))
                        // The terminal UI's sideways bar on the section's bottom edge, there while a name is
                        // wider than the section (`hscroll.rs`). Shown only while the list scrolls sideways,
                        // never by hover: its track lies along the bottom of the whole rows, which the pointer
                        // crosses on its way to the line between two sections, and a thumb lit there (thick,
                        // rounded, in the accent) read as that line's highlight, a row or more above it.
                        .child(
                            Scrollbar::horizontal(&scroll)
                                .mode(gpui_kit::component::scroll::ScrollbarMode::Scrolling),
                        )
                        .child(self.width_probe(cx)),
                )
                .child(super::probe(self.bodies.clone(), slot, cx));
            boxed = boxed.child(body);
        }
        // Open with rows: a flexible part of the stack; folded or empty: its own height.
        boxed = match share {
            Some(share) => boxed
                .flex_grow(share.weight)
                .flex_shrink_0()
                .flex_basis(px(0.0))
                .min_h(px(share.min)),
            None => boxed.flex_none(),
        };
        boxed = boxed.child(super::probe(self.drawn.clone(), slot, cx));
        // An open section with nothing in it says so (the terminal UI's "(none)" line; a WORKTREES section shown
        // with no linked worktree says how to create one).
        if open && rows == 0 {
            let text = if kind == Kind::Worktrees {
                gitpoulpi_i18n::msg::worktree_manage::EMPTY_HINT.get()
            } else {
                gitpoulpi_i18n::msg::sidebar::NONE.get()
            };
            boxed = boxed.child(
                div()
                    .id(("sec-none", si))
                    .debug_selector(move || format!("sec-none-{si}"))
                    .flex_none()
                    .h(px(super::row_h()))
                    .px(zpx(8.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .text_color(pal.muted)
                    .child(SharedString::from(format!("  {text}"))),
            );
        }
        if marked {
            boxed = boxed.child(crate::util::focus_mark::area(format!("sec-{si}")));
        }
        // The flag a pending Ctrl+N hands this section.
        if let Some(c) = crate::commands::nav_badges::char_for(
            crate::commands::nav_badges::NavTarget::Refs(kind),
            cx,
        ) {
            let skin = cx.global::<crate::theme::Skin>().clone();
            boxed = boxed.child(crate::commands::nav_badges::chip(c, &skin));
        }
        // The drop line: the gap a carried header would land in, drawn on the top edge of the section under
        // it (on the bottom edge of the last one for the gap under it).
        let line = match self.section_drop {
            Some((_, gap)) if gap == si => Some(true),
            Some((_, gap)) if gap == si + 1 && si + 1 == self.sections.len() => Some(false),
            _ => None,
        };
        if let Some(top) = line {
            boxed = boxed.child(
                div()
                    .debug_selector(|| "sec-drop-line".into())
                    .absolute()
                    .left_0()
                    .right_0()
                    .when(top, |d| d.top_0())
                    .when(!top, |d| d.bottom_0())
                    .h(px(2.0))
                    .bg(pal.accent),
            );
        }
        boxed
    }
}

/// A section header's title: the fold chevron, the section's icon, its name and count. The header draws it,
/// and so does the copy that follows the pointer while the header is carried.
fn section_title(kind: Kind, open: bool, color: Hsla, text: &str, pal: &Palette) -> gpui_kit::Div {
    h_flex()
        .min_w_0()
        .h(zpx(22.0))
        .px(zpx(4.0))
        .gap(zpx(6.0))
        .items_center()
        .rounded(zpx(3.0))
        .child(
            Icon::new(if open {
                AssetIcon::ChevronDown
            } else {
                AssetIcon::ChevronRight
            })
            .size(zpx(12.0))
            .text_color(pal.muted),
        )
        .child(
            Icon::new(section_icon(kind))
                .size(zpx(15.0))
                .text_color(color),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(pal.text)
                .child(SharedString::from(text.to_string())),
        )
}

/// The hover label of a section header's `+`: Add Remote on REMOTE, Create worktree on WORKTREES.
fn plus_tip(kind: Kind) -> String {
    match kind {
        Kind::Worktrees => gitpoulpi_i18n::msg::worktree_manage::PLUS_TIP
            .get()
            .to_string(),
        _ => gitpoulpi_i18n::msg::sidebar::ADD_REMOTE.get().to_string(),
    }
}

/// The form of the remotes badge of a row that fits its room, as the terminal UI's Refs row picks it
/// (`event_loop/draw/sidebar.rs`): the name gives way to the compact badge, then the most informative form
/// that fits what is left (`origin ↑2 · gitlab ↑2↓1`, `⇉3 ↑2↓1`, `⇉3`); none when not even `⇉3` fits. `cells`
/// is the pane's width (0 before the first paint: the narrow form).
pub(super) fn badge_text(
    targets: &[gitpoulpi_core::domain::RemoteTargetState],
    label: &str,
    depth: u8,
    cells: usize,
) -> Option<String> {
    use gitpoulpi_app::multi_remote as mr;
    if cells == 0 {
        return Some(mr::narrow_form(targets));
    }
    let width = crate::settings::layout::width_of;
    let prefix = 4 + usize::from(depth) * 2;
    let inner_room = cells.saturating_sub(2).saturating_sub(prefix);
    let name = width(label).min(
        inner_room
            .saturating_sub(width(&mr::compact_form(targets)) + 1)
            .max(1),
    );
    mr::fit(targets, inner_room.saturating_sub(name + 1))
}

/// What a row needs besides the section: the sets and the selection.
pub(super) struct RowView {
    pub(super) tags: Arc<HashMap<String, TagInfo>>,
    pub(super) bounds: RowBounds,
    /// The width of the section body in cells (0 before the first paint).
    pub(super) cells: std::rc::Rc<std::cell::Cell<usize>>,
    pub(super) hidden: HashSet<String>,
    pub(super) solo: HashSet<String>,
    /// Remote namespaces no remote is configured for: their root row says so.
    pub(super) leftovers: HashSet<String>,
    /// The local branches with extra push targets, by name: the remotes badge.
    pub(super) multi: Arc<HashMap<String, Vec<gitpoulpi_core::domain::RemoteTargetState>>>,
    pub(super) cursor: Option<String>,
    /// The pane has the keyboard: the selected row is drawn bold, as the terminal UI's active section.
    pub(super) focused: bool,
    /// The branch renamed in place (LOCAL only): its name, its field and the refusal (`rename.rs`).
    pub(super) rename: Option<(
        String,
        Entity<gpui_kit::component::input::InputState>,
        Option<String>,
    )>,
}

#[cfg(test)]
mod badge_tests {
    use super::badge_text;
    use gitpoulpi_core::domain::{RemoteRelation, RemoteTargetState, TargetRole};

    fn target(remote: &str, relation: RemoteRelation) -> RemoteTargetState {
        RemoteTargetState {
            remote: remote.into(),
            branch: "feat".into(),
            role: TargetRole::PushTo,
            pull: false,
            tracking: Some(format!("{remote}/feat")),
            relation,
            missing: false,
        }
    }

    fn sample() -> Vec<RemoteTargetState> {
        vec![
            target("origin", RemoteRelation::LocalAhead(2)),
            target(
                "gitlab",
                RemoteRelation::Diverged {
                    ahead: 2,
                    behind: 1,
                },
            ),
            target("backup", RemoteRelation::Absent),
        ]
    }

    /// The terminal's rule: the wide list where it fits, `⇉3 ↑2↓1` in a narrow row, `⇉3` as the last
    /// resort, nothing when not even that fits.
    #[test]
    fn the_badge_takes_the_widest_form_the_row_has_room_for() {
        let t = sample();
        let wide = badge_text(&t, "main", 0, 80).unwrap();
        assert_eq!(
            wide,
            "origin \u{2191}2 \u{b7} gitlab \u{2191}2\u{2193}1 \u{b7} backup new"
        );
        assert_eq!(
            badge_text(&t, "main", 0, 28).as_deref(),
            Some("\u{21c9}3 \u{2191}2\u{2193}1")
        );
        assert_eq!(badge_text(&t, "main", 0, 14).as_deref(), Some("\u{21c9}3"));
        assert_eq!(badge_text(&t, "main", 0, 8), None);
        // Before the first paint: the narrow form.
        assert_eq!(
            badge_text(&t, "main", 0, 0).as_deref(),
            Some("\u{21c9}3 \u{2191}2\u{2193}1")
        );
        // A deeper row has less room.
        assert!(badge_text(&t, "main", 6, 52)
            .unwrap()
            .starts_with('\u{21c9}'));
        assert!(badge_text(&t, "main", 0, 52).unwrap().starts_with("origin"));
    }
}
