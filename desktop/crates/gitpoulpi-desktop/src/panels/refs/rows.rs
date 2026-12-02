//! Drawing the Refs sidebar's rows and section boxes.

use super::*;
use crate::zoom::zpx;
use gpui_kit::px;

impl RefsPanel {
    pub(super) fn row_element(
        me: &WeakEntity<RefsPanel>,
        section: &Arc<Section>,
        ix: usize,
        salt: usize,
        view: &RowView,
        pal: &Palette,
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
            _ => (false, false, None, false, false),
        };
        let refish = kind.ref_kind().is_some();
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
            _ => None,
        };
        // A local branch with extra push targets carries the remotes badge: health in colour, the forms of the
        // terminal UI's `multi_remote_badge`, the tooltip in words.
        let badge = match (&row.kind, kind) {
            (RowKind::Ref { full_name, .. }, Kind::Local) => {
                view.multi.get(full_name).map(|targets| {
                    use gitpoulpi_app::multi_remote as mr;
                    let color = match mr::health(targets) {
                        mr::Health::InSync => pal.success,
                        mr::Health::Pending => pal.warning,
                        mr::Health::Diverged => pal.danger,
                    };
                    (
                        SharedString::from(mr::narrow_form(targets)),
                        color,
                        mr::tooltip_lines(full_name, targets).join("\n"),
                        "refs.remotes",
                    )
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
            pal.text
        } else {
            color
        };
        let me_row = me.clone();
        let (sec_idx, row_idx) = (section.clone(), ix);
        let target = ops::target_of(section, row);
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
                .debug_selector(move || format!("ref-gutter-{}", salt + ix))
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
                cell.text_color(if soloed { accent } else { muted })
                    .child(if soloed { "\u{25CE}" } else { "\u{25CB}" })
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
            .debug_selector(move || format!("ref-row-{}", salt + ix))
            .group("ref-row")
            .w_full()
            .h(px(super::row_h()))
            .flex_none()
            .items_center()
            .gap(zpx(5.0))
            .pl(px(crate::zoom::scale(8.0 + row.depth as f32 * 14.0)))
            .pr(zpx(4.0))
            .cursor_pointer()
            .when(selected, |d| d.bg(sel_bg))
            .hover(move |d| d.bg(hover_bg))
            .when(selected, |d| {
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
                    .w(zpx(12.0))
                    .flex_none()
                    .text_xs()
                    .text_color(text)
                    .child(if folder {
                        ""
                    } else if is_head {
                        "\u{2713}"
                    } else {
                        ""
                    }),
            )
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
            .child(
                div()
                    .debug_selector(move || format!("ref-label-{}", salt + ix))
                    .flex_shrink(1.0)
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(label_color)
                    .when(is_head, |d| d.font_weight(FontWeight::BOLD))
                    .when(hidden, |d| d.opacity(0.6))
                    // The terminal UI draws a `/`-folder with its slash (`feature/`); a remote's own node
                    // (`origin`) has none.
                    .child(SharedString::from(model::shown_label(row))),
            )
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
            .when_some(badge, |d, (text, color, tip, command)| {
                let me = me.clone();
                let kind = section.kind;
                d.child(
                    div()
                        .id(("ref-badge", salt + ix))
                        .debug_selector(move || format!("ref-badge-{}", salt + ix))
                        .flex_none()
                        .text_xs()
                        .text_color(color)
                        .cursor_pointer()
                        .child(text)
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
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
            .child(div().flex_1())
            .when_some(tip, |d, tip| {
                d.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                })
            })
            .on_mouse_down(MouseButton::Right, {
                let (me, section) = (me.clone(), section.clone());
                move |ev, window, cx| {
                    cx.stop_propagation();
                    let at = ev.position;
                    let _ = me.update(cx, |this, cx| {
                        window.focus(&this.focus, cx);
                        this.row_menu(section.kind, ix, at, cx)
                    });
                }
            })
            .when_some(target.clone().filter(|_| draggable), |d, t| {
                let name = t.name();
                d.on_drag(DraggedRef(t), move |_, _, _, cx| {
                    cx.new(|_| DragPreview(name.clone()))
                })
            })
            .on_drop({
                let (me, section) = (me.clone(), section.clone());
                move |dragged: &DraggedRef, window, cx| {
                    let (source, at) = (dragged.0.clone(), window.mouse_position());
                    let _ = me.update(cx, |this, cx| {
                        this.row_dropped(source, section.kind, ix, at, cx)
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
                                cx.emit(RefsEvent::Selected(oid));
                            }
                        }
                    }
                });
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
        // The rows the user asked for (`Ctrl+N +` / `-`), else the content up to a limit.
        let user = self.user_rows(kind);
        let body_h = match user {
            Some(n) => Self::body_px(usize::from(n)),
            None => Self::body_px(rows).min(crate::zoom::scale(240.0)),
        };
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
        let view = RowView {
            tags: self.tags.clone(),
            bounds: self.row_bounds.clone(),
            hidden: self.hidden.clone(),
            solo: self.solo.clone(),
            leftovers: self.leftover_remotes(),
            multi: Arc::new(self.multi_remote_targets()),
            cursor: self
                .cursor
                .as_ref()
                .filter(|(k, _)| *k == kind)
                .map(|(_, key)| key.clone()),
        };
        let me = cx.entity().downgrade();
        let salt = (ki + 1) * 1_000_000;
        let pal_rows = pal.clone();
        let rows_section = section.clone();
        let list = uniform_list(
            SharedString::from(format!("refs-{ki}")),
            rows,
            move |range: Range<usize>, _window, _cx| {
                range
                    .map(|ix| Self::row_element(&me, &rows_section, ix, salt, &view, &pal_rows))
                    .collect::<Vec<_>>()
            },
        )
        .size_full()
        .track_scroll(&scroll);
        let header = h_flex()
            .id(("sec-head", si))
            .debug_selector(move || format!("sec-head-{si}"))
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .cursor_pointer()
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
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(count_text),
            )
            .child(div().flex_1())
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
                            gpui_kit::component::tooltip::Tooltip::new(plus_tip(kind))
                                .build(window, cx)
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            crate::commands::run_id(command, window, cx);
                        }),
                )
            });
        let mut boxed = v_flex()
            .relative()
            .flex_none()
            .w_full()
            .border_1()
            .border_color(border)
            .rounded(zpx(3.0))
            .overflow_hidden()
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
                .child(list)
                .child(Scrollbar::vertical(&scroll));
            // A maximized section takes the pane: its body fills what the folded ones leave.
            boxed = if self.maximized_kind() == Some(kind) {
                boxed.flex_1().min_h_0().child(body.flex_1().min_h_0())
            } else {
                boxed.flex_none().child(body.h(px(body_h)))
            };
        }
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
        // The flag a pending Ctrl+N hands this section.
        if let Some(c) = crate::commands::nav_badges::char_for(
            crate::commands::nav_badges::NavTarget::Refs(kind),
            cx,
        ) {
            let skin = cx.global::<crate::theme::Skin>().clone();
            boxed = boxed.child(crate::commands::nav_badges::chip(c, &skin));
        }
        boxed
    }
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

/// What a row needs besides the section: the sets and the selection.
pub(super) struct RowView {
    pub(super) tags: Arc<HashMap<String, TagInfo>>,
    pub(super) bounds: RowBounds,
    pub(super) hidden: HashSet<String>,
    pub(super) solo: HashSet<String>,
    /// Remote namespaces no remote is configured for: their root row says so.
    pub(super) leftovers: HashSet<String>,
    /// The local branches with extra push targets, by name: the remotes badge.
    pub(super) multi: Arc<HashMap<String, Vec<gitpoulpi_core::domain::RemoteTargetState>>>,
    pub(super) cursor: Option<String>,
}
