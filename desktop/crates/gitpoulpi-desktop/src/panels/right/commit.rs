//! The right pane for a selected commit or stash: details above the changed files.
//!
//! The details, in the terminal UI's order: the id, the author with the first parent on the right (a click
//! jumps to it in the Log), the date, the change counts and the whole message as selectable text in one
//! bordered box. Copying a field is the Log menu's and the palette's. The changed files list (Path or Tree,
//! filter, sort) opens a file's diff on a click or Enter; Up / Down walk it.

/// The author picture of the commit details, in logical px: about two text lines high.
const DETAIL_AVATAR: f32 = 40.0;

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::log_menu::CommitField;
use gitpoulpi_app::palette::vocab::reword_ui::AmendScope;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::domain::{CommitNode, FileStatus, Oid, RefKind};
use gitpoulpi_i18n::msg;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{h_flex, input::Input, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::Focusable as _;
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, KeyDownEvent, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::widgets::{boxed, ListKind};
use super::{Mode, RightEvent, RightPanel};
use crate::commands::nav_badges::NavTarget;
use crate::daemon::commit_ops::short;
use crate::theme::Skin;

/// How many files of each kind a commit changed, in the order the counts row shows them: `(modified, added,
/// deleted, renamed)` (the terminal UI's `change_counts`: a staged or conflicted file counts as modified, an
/// untracked one as added).
pub fn change_counts(files: &[gitpoulpi_core::domain::FileDiff]) -> (u64, u64, u64, u64) {
    let mut c = (0, 0, 0, 0);
    for f in files {
        match f.status {
            FileStatus::Added | FileStatus::Untracked => c.1 += 1,
            FileStatus::Deleted => c.2 += 1,
            FileStatus::Renamed => c.3 += 1,
            FileStatus::Modified | FileStatus::Staged | FileStatus::Conflicted => c.0 += 1,
        }
    }
    c
}

/// The text as a fenced block longer than any run of backticks inside it, so it shows verbatim and the
/// text view can select it.
pub(super) fn fenced(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}\n{text}\n{fence}")
}

/// How a ref on the commit is named: a branch or tag by its name, a remote branch with its remote.
fn ref_label(kind: &RefKind) -> String {
    match kind {
        RefKind::LocalBranch { name } | RefKind::Tag { name } => name.clone(),
        RefKind::RemoteBranch { remote, name } => format!("{remote}/{name}"),
    }
}

/// Opens the Amend dialog of the selected commit on `scope` (the palette's `Commit: Edit ...`).
fn amend(scope: AmendScope, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    crate::commands::run(
        crate::commands::Command::Palette(PaletteCommand::AmendSelectedCommit(scope)),
        window,
        cx,
    );
}

/// A click handler that runs the Amend dialog on `scope` at the second click of a double click.
fn amend_on_double(
    scope: AmendScope,
) -> impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    move |ev, window, cx| {
        if ev.click_count() >= 2 {
            amend(scope, window, cx);
        }
    }
}

/// The message as the terminal UI shows it: the first line is the summary, everything after it the
/// description (a blank line between them is not part of either).
pub fn split_message(message: &str) -> (String, String) {
    let message = message.trim_end();
    match message.split_once('\n') {
        Some((s, b)) => (s.trim().to_string(), b.trim_matches('\n').to_string()),
        None => (message.trim().to_string(), String::new()),
    }
}

/// The text view's look for the message: one plain area. The fence's own box (fill, border, padding) is
/// taken off, so the details pane's background shows and no frame sits inside the pane's.
///
/// The text is the pane's own reading size and family, not the code block's small monospace: the one
/// frame around the message is the box [`RightPanel::message_block`] draws.
pub fn message_style(family: SharedString) -> gpui_kit::component::text::TextViewStyle {
    gpui_kit::component::text::TextViewStyle::default().code_block(
        gpui_kit::StyleRefinement::default()
            .border_0()
            .p_0()
            .bg(gpui_kit::transparent_black())
            .font_family(family)
            .text_size(details_text_px())
            .line_height(gpui_kit::relative(1.4)),
    )
}

/// The message's text size: the Details font's size (13 px built in) at the zoom.
fn details_text_px() -> gpui_kit::Pixels {
    crate::fonts::area(gitpoulpi_config::FontArea::Details).px()
}

impl RightPanel {
    /// The message block: the summary and the description, each its own selectable area. A double click
    /// on a line opens the Amend dialog on the part that line belongs to, as the terminal UI does.
    fn message_block(
        &self,
        message: &str,
        family: SharedString,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        let (summary, description) = split_message(message);
        let part = |id: &'static str, text: String, scope: AmendScope, bold: bool| {
            div()
                .debug_selector(move || id.to_string())
                .id(id)
                .on_click(amend_on_double(scope))
                .on_mouse_down(
                    gpui_kit::MouseButton::Right,
                    cx.listener(move |_, ev: &gpui_kit::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(RightEvent::AmendMenu {
                            scope,
                            at: ev.position,
                        });
                    }),
                )
                .when(bold, |d| d.font_weight(FontWeight::BOLD))
                .child({
                    // A message with a reference that resolves is marked up (the token is a link); any
                    // other stays in its verbatim block. The marked-up text reads in the same size and
                    // family, with no paragraph gap, so the two look alike.
                    let linked = crate::hosting::refs::linked_markdown(&text, &self.ref_ctx);
                    let marked = linked.is_some();
                    // The web addresses typed in the message: untrusted, so their click asks first.
                    let typed: Vec<String> = crate::commands::message_links::find(&text)
                        .iter()
                        .map(|u| crate::hosting::refs::link_target(u))
                        .collect();
                    div()
                        .when(marked, |d| {
                            d.font_family(family.clone())
                                .text_size(details_text_px())
                                .line_height(gpui_kit::relative(1.4))
                        })
                        .child(
                            TextView::markdown(
                                SharedString::from(format!("{id}-text")),
                                linked.unwrap_or_else(|| fenced(&text)),
                            )
                            .style(message_style(family.clone()).paragraph_gap(gpui_kit::rems(0.0)))
                            .selectable(true)
                            // The terminal UI's click on a reference: it opens in the browser and the
                            // status line says so (the same key). Only references that resolve are links.
                            // A typed address first asks "Open this link?", as there.
                            .on_link_click(
                                move |url, _, window, cx| {
                                    if typed.iter().any(|t| t == url.as_ref()) {
                                        crate::panels::item::ask_open(url.to_string(), window, cx);
                                        return;
                                    }
                                    cx.open_url(url);
                                    crate::commands::status::set(
                                        cx,
                                        gitpoulpi_i18n::msg::input::opened_in_browser(url),
                                    );
                                },
                            ),
                        )
                })
        };
        // A press or a drag on the message (a selection, then `Ctrl+C`) leaves the keyboard where it was.
        let message = crate::util::select_text::keep_focus(div())
            .debug_selector(|| "detail-message".to_string())
            .id("commit-message")
            // No box: the message reads on the details' own background, the hairline under the details
            // (its splitter, `changed_files`) is its bottom edge.
            .px(zpx(8.0))
            .py(zpx(5.0))
            .when(self.message_rows == 0, |d| {
                d.max_h(px(super::message::AUTO_MAX_PX))
            })
            .when(self.message_rows > 0, |d| {
                d.h(px(super::message::rows_px(self.message_rows)))
            })
            .overflow_y_scroll()
            .track_scroll(&self.message_scroll)
            .child(part("detail-summary", summary, AmendScope::Summary, true))
            .when(!description.is_empty(), |d| {
                d.child(div().h(px(6.0))).child(part(
                    "detail-description",
                    description,
                    AmendScope::Description,
                    false,
                ))
            });
        let bounds = self.message_bounds.clone();
        div().relative().flex_none().child(message).child(
            gpui_kit::canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
    }

    /// The hairline between the details and the changed files. For a commit it is the message's splitter:
    /// dragging it gives the message more or fewer rows (the terminal UI's `CommitMessageBoundary`), kept
    /// in the session's layout. A comparison has no message: a plain line.
    fn details_separator(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        use gpui_kit::IntoElement as _;
        if !matches!(self.mode, Mode::Commit(..)) {
            return crate::util::splitter::rule("detail-rule", skin).into_any_element();
        }
        crate::util::splitter::grip_bounding(
            "detail-message-split",
            crate::util::splitter::Line::Horizontal,
            self.message_drag,
            Some(skin.border),
            skin,
        )
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.start_message_drag(cx);
            }),
        )
        .into_any_element()
    }

    /// Up / Down (and `j` / `k`, as the title says) walk the changed files, Enter opens the one under the
    /// cursor.
    pub(super) fn commit_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let m = &ev.keystroke.modifiers;
        if m.alt {
            return;
        }
        let handled = match (ev.keystroke.key.as_str(), m.control || m.platform) {
            ("a", true) => self.select_all_commit_files(cx),
            (_, true) => false,
            ("up", _) if m.shift => self.extend_cursor_row(-1, cx),
            // Up on the first file goes back to the Filter files field, its text selected so typing
            // replaces it.
            ("up", _) if self.selected.is_some() && self.selected == self.first_file() => {
                self.filter.update(cx, |f, cx| {
                    f.focus_handle(cx).focus(window, cx);
                    f.select_all(window, cx);
                });
                cx.notify();
                true
            }
            ("down", _) if m.shift => self.extend_cursor_row(1, cx),
            ("up", _) | ("k", _) => self.step_file(-1, cx),
            ("down", _) | ("j", _) => self.step_file(1, cx),
            ("space", _) | (" ", _) => self.toggle_cursor_row(cx),
            ("escape", _) => self.clear_commit_selection(cx),
            ("enter", _) => self.open_selected_commit_file(cx),
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// Enter (or `l`) in the Log: the cursor goes into the shown commit's changed files, on the row it was
    /// on, else the first (the terminal UI's `commit_file_focus`). `false` when there is no file to browse.
    pub fn browse_files(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.shows_commit() || self.commit_file_paths().is_empty() {
            return false;
        }
        if self.selected.is_none() {
            self.step_file(1, cx);
        }
        true
    }

    /// The first file row of the list (folder rows are not stops).
    fn first_file(&self) -> Option<usize> {
        self.rows.iter().find(|r| !r.folder).map(|r| r.ix)
    }

    /// Down in the Filter files field: the keyboard goes to the list, on its first file. With nothing
    /// listed the field keeps the keyboard.
    pub(super) fn filter_down(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let Some(first) = self.first_file() else {
            return;
        };
        self.selected = Some(first);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Moves the cursor to the next or previous file row (folders are skipped).
    pub(super) fn step_file(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let files: Vec<usize> = self
            .rows
            .iter()
            .filter(|r| !r.folder)
            .map(|r| r.ix)
            .collect();
        if files.is_empty() {
            return false;
        }
        let at = self
            .selected
            .and_then(|s| files.iter().position(|f| *f == s))
            .map_or(if delta > 0 { 0 } else { files.len() - 1 }, |p| {
                (p as isize + delta).clamp(0, files.len() as isize - 1) as usize
            });
        self.selected = Some(files[at]);
        cx.notify();
        true
    }

    /// Enter: the cursor file's diff in the centre.
    pub fn open_selected_commit_file(&mut self, cx: &mut Context<Self>) -> bool {
        match self.selected {
            Some(ix) => {
                self.open_commit_file(ix, cx);
                true
            }
            None => false,
        }
    }

    /// The files of the commit or comparison on show, as the list's rows in order.
    pub fn commit_file_paths(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| !r.folder)
            .map(|r| r.path.clone())
            .collect()
    }

    /// The title of the files box: "Changed files (N)  Enter to browse", "All files" while the whole tree is
    /// listed, and the longer hint while the pane has the keyboard.
    pub fn files_title(&self) -> String {
        let name = if self.tree_on_show().is_some() {
            msg::commit_detail::ALL_FILES.get()
        } else {
            msg::commit_detail::CHANGED_FILES.get()
        };
        let n = self.shown_file_count();
        if self.files_focused {
            msg::commit_detail::files_title_focused(name, n)
        } else {
            msg::commit_detail::files_title(name, n)
        }
    }

    /// `(modified, added, deleted, renamed)` among the files the commit changed.
    pub fn shown_counts(&self) -> (u64, u64, u64, u64) {
        change_counts(&self.files)
    }

    /// How many files the list stands for: the whole tree under View all files, else the files the commit
    /// changed (the filter does not change it).
    pub fn shown_file_count(&self) -> u64 {
        match self.tree_on_show() {
            Some(tree) => tree.len() as u64,
            None => self.files.len() as u64,
        }
    }

    /// The counts row: `N files` first while the whole tree is listed, then `✎ n modified`, `+ n added`,
    /// `- n deleted`, `> n renamed` (only the kinds there are), or "no file changes".
    pub(super) fn counts_row(
        &self,
        modified: u64,
        added: u64,
        deleted: u64,
        renamed: u64,
        skin: &Skin,
    ) -> gpui_kit::Div {
        let row = h_flex()
            .debug_selector(|| "detail-counts".to_string())
            .gap(zpx(12.0))
            .text_xs();
        // Nothing to count while the diff is still being read.
        let Some(Ok(())) = &self.files_loaded else {
            return row;
        };
        let mut kinds: Vec<(String, gpui_kit::Hsla)> = Vec::new();
        for (n, glyph, word, color) in [
            (
                modified,
                "\u{270E}",
                msg::commit_detail::modified(modified),
                skin.warning,
            ),
            (added, "+", msg::commit_detail::added(added), skin.success),
            (
                deleted,
                "-",
                msg::commit_detail::deleted(deleted),
                skin.danger,
            ),
            (
                renamed,
                ">",
                msg::commit_detail::renamed(renamed),
                skin.info,
            ),
        ] {
            if n > 0 {
                kinds.push((format!("{glyph} {word}"), color));
            }
        }
        row.when_some(self.tree_on_show(), |d, tree| {
            d.child(
                div()
                    .text_color(skin.muted)
                    .child(msg::commit_detail::files(tree.len() as u64)),
            )
        })
        .when(kinds.is_empty(), |d| {
            d.child(
                div()
                    .text_color(skin.muted)
                    .child(msg::commit_detail::NO_FILE_CHANGES.get()),
            )
        })
        .children(
            kinds
                .into_iter()
                .map(|(text, color)| div().text_color(color).child(text)),
        )
    }

    /// The index of the changed file `path` in the commit's diffs, `None` for a file the commit left as it was
    /// (View all files) or one that is not listed.
    pub fn commit_file_index(&self, path: &str) -> Option<usize> {
        self.rows
            .iter()
            .find(|r| !r.folder && r.path == path)
            .map(|r| r.ix)
            .filter(|ix| *ix < self.files.len())
    }

    /// The changed file under the keyboard cursor.
    pub fn commit_cursor_path(&self) -> Option<String> {
        let ix = self.selected?;
        self.rows
            .iter()
            .find(|r| !r.folder && r.ix == ix)
            .map(|r| r.path.clone())
    }

    /// The paths of every row of the files list in order, folders (Tree mode) included.
    pub fn commit_row_paths(&self) -> Vec<String> {
        self.rows.iter().map(|r| r.path.clone()).collect()
    }

    /// Opens the diff of the changed file `path` (the menu's "Open diff").
    pub fn open_commit_file_of(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(ix) = self.commit_file_index(path) {
            self.open_commit_file(ix, cx);
        }
    }

    /// Every file the commit's list shows at or beneath `folder`, shown or folded away.
    pub fn commit_files_under(&self, folder: &str) -> Vec<String> {
        let below = format!("{folder}/");
        let mut out: Vec<String> = self
            .files
            .iter()
            .map(|f| f.path.to_string_lossy().replace('\\', "/"))
            .collect();
        if let Some(tree) = self.tree_on_show() {
            out = tree
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect();
        }
        out.retain(|p| p.starts_with(&below));
        out
    }

    /// What the files shown are the changes of: the commit, or the comparison's target.
    pub fn shown_target(&self) -> (Option<Oid>, Option<gitpoulpi_core::domain::DiffTarget>) {
        match &self.mode {
            Mode::Commit(node, _) => (Some(node.id), None),
            Mode::Compare(spec) => (None, Some(spec.target.clone())),
            _ => (None, None),
        }
    }

    /// Whether the pane shows a commit (not the working changes or a comparison).
    pub fn shows_commit(&self) -> bool {
        matches!(self.mode, Mode::Commit(..))
    }

    /// A click on parent `i` of the shown commit: select it in the Log.
    pub fn jump_to_parent(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(p) = self.shown_parents().get(i).copied() {
            cx.emit(RightEvent::SelectParent(p));
        }
    }

    /// The names of the refs the details list on the commit.
    pub fn shown_ref_names(&self) -> Vec<String> {
        match &self.mode {
            Mode::Commit(node, _) => node.refs.iter().map(ref_label).collect(),
            _ => Vec::new(),
        }
    }

    /// The parents the details list, for tests.
    pub fn shown_parents(&self) -> Vec<Oid> {
        match &self.mode {
            Mode::Commit(node, _) => node.parents.clone(),
            _ => Vec::new(),
        }
    }

    pub(super) fn commit_view(
        &self,
        node: &CommitNode,
        stash: &Option<String>,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let (modified, added, deleted, renamed) = change_counts(&self.files);
        let date = crate::prefs::PrefsStore::get(cx)
            .dates()
            .format_verbose(node.timestamp);
        let mono = cx.theme().mono_font_family.clone();
        let head = stash
            .clone()
            .unwrap_or_else(|| node.id.to_hex()[..7].to_string());
        let parent_label = if node.parents.is_empty() {
            msg::commit_detail::ROOT.get().to_string()
        } else {
            msg::commit_detail::parent("").trim_end().to_string()
        };
        // The terminal UI names one parent (the first), right-aligned on the author's line.
        let first_parent = node.parents.first().copied().map(|p| {
            div()
                .id("parent")
                .debug_selector(|| "detail-parent".to_string())
                .px(zpx(3.0))
                .rounded(zpx(2.0))
                .font_family(mono.clone())
                .text_color(skin.accent)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .tooltip(crate::util::path_label::text_tip(
                    msg::tooltip::JUMP_TO_COMMIT_IN_GRAPH.get(),
                ))
                .children(crate::weight::text_probe("detail-parent-text"))
                .child(short(p))
                .on_click(cx.listener(move |this, _, _, cx| this.jump_to_parent(0, cx)))
        });
        let family = cx.theme().font_family.clone();
        // The author's picture (or the fallback badge) in front of the name, unless avatars are off.
        let avatars = self
            .log
            .as_ref()
            .and_then(|log| crate::panels::file_views::avatars::Avatars::of(log, cx));
        // Square, uncropped: the picture as the author chose it (the Log's rows keep their round ones).
        let avatar = avatars.as_ref().map(|a| {
            a.draw_square(
                &node.author_name,
                &node.author_email,
                &node.id.to_hex(),
                // Its own name for the tests: the Log's rows are numbered from 0.
                9000,
                DETAIL_AVATAR,
                skin,
            )
        });
        if let Some(a) = &avatars {
            a.flush(cx);
        }
        // The pane's first title: it leaves the collapse chevron its room.
        let details =
            super::widgets::boxed_first(skin, msg::commit_detail::TITLE.get().into(), None).child(
                // The Details font: the header lines' relative sizes and the message follow it.
                crate::fonts::scope(
                    gitpoulpi_config::FontArea::Details,
                    v_flex()
                        .px(zpx(8.0))
                        .pb(zpx(8.0))
                        .gap(zpx(3.0))
                        // The header lines (id, author, parent, date) are the pane's ordinary text, as its
                        // titles and file rows (the area's rem at its built-in size is the window's 16 px):
                        // the message and the counts set their own sizes.
                        .text_sm()
                        .child(
                            // The id line: a click copies the short id (the terminal UI's `CommitIdLine`).
                            h_flex()
                                .debug_selector(|| "detail-commit".to_string())
                                .id("detail-commit")
                                .gap(zpx(6.0))
                                .items_center()
                                .cursor_pointer()
                                .hover(|d| d.bg(skin.hover))
                                .tooltip(crate::util::path_label::text_tip(
                                    msg::tooltip::COPY.get(),
                                ))
                                .on_click(|_, window, cx| {
                                    crate::commands::run(
                                        crate::commands::Command::Palette(
                                            PaletteCommand::CopyCommitField(CommitField::ShortSha),
                                        ),
                                        window,
                                        cx,
                                    );
                                })
                                .child(
                                    div().text_color(skin.muted).child(
                                        msg::commit_detail::header("").trim_end().to_string(),
                                    ),
                                )
                                .child(
                                    div()
                                        .text_color(skin.accent)
                                        .font_family(mono.clone())
                                        .children(crate::weight::text_probe("detail-sha-text"))
                                        .child(head),
                                ),
                        )
                        .child(
                            h_flex()
                                .debug_selector(|| "detail-author".to_string())
                                .id("detail-author")
                                .on_click(amend_on_double(AmendScope::Author))
                                .on_mouse_down(
                                    gpui_kit::MouseButton::Right,
                                    cx.listener(|_, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(RightEvent::AmendMenu {
                                            scope: AmendScope::Author,
                                            at: ev.position,
                                        });
                                    }),
                                )
                                .gap(zpx(6.0))
                                .items_center()
                                .children(avatar)
                                .child({
                                    let email = node.author_email.clone();
                                    let name = if node.author_name.is_empty() {
                                        email.clone()
                                    } else {
                                        node.author_name.clone()
                                    };
                                    // The author's address is the name's tooltip, as in the terminal UI.
                                    div()
                                        .id("detail-author-name")
                                        .debug_selector(|| "detail-author-name".to_string())
                                        .cursor_text()
                                        .children(crate::weight::text_probe("detail-author-text"))
                                        .child(name)
                                        .when(!email.is_empty(), |d| {
                                            d.tooltip(move |window, cx| {
                                                crate::util::tip::guard(
                                                    gpui_kit::component::tooltip::Tooltip::new(
                                                        email.clone(),
                                                    )
                                                    .build(window, cx),
                                                    window,
                                                    cx,
                                                )
                                            })
                                        })
                                })
                                .child(div().flex_1())
                                .when(stash.is_none(), |d| {
                                    d.child(
                                        h_flex()
                                            .debug_selector(|| "detail-parents".to_string())
                                            .gap(zpx(4.0))
                                            .items_center()
                                            .child(div().text_color(skin.muted).child(parent_label))
                                            .children(first_parent),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .debug_selector(|| "detail-date".to_string())
                                .id("detail-date")
                                .on_click(amend_on_double(AmendScope::Date))
                                .gap(zpx(6.0))
                                .child(
                                    div()
                                        .text_color(skin.muted)
                                        .child(msg::commit_detail::AUTHORED.get()),
                                )
                                // Name and date are plain text, as in the terminal UI (only the summary is bold).
                                .child(
                                    div()
                                        .cursor_text()
                                        .children(crate::weight::text_probe("detail-date-text"))
                                        .child(date),
                                ),
                        )
                        .child(self.counts_row(modified, added, deleted, renamed, skin))
                        .child(v_flex().mt(zpx(6.0)).child(self.message_block(
                            &node.message,
                            family,
                            cx,
                        ))),
                ),
            );
        self.changed_files(details, skin, cx)
    }

    /// The probe of the filter row: it measures the row and decides whether the `LFS only` box shows its
    /// full label or the short one (the terminal UI's `lfs_box_layout`), and repaints the panel when that
    /// changed.
    fn lfs_probe(&self, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        let (short, me) = (self.lfs_short.clone(), cx.entity());
        gpui_kit::canvas(
            move |bounds, window, cx| {
                let size = zpx(13.0);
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
                let fits = lfs_full_fits(
                    bounds.size.width.as_f32(),
                    measure(msg::commit_detail::FILTER_FILES.get()),
                    measure(&format!("[x] {}", lfs_full())),
                    measure("0000000000") / 10.0,
                );
                if short.get() == fits {
                    short.set(!fits);
                    window.defer(cx, move |_, cx| me.update(cx, |_, cx| cx.notify()));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// The `LFS only` box at the right end of the filter row, for a repository that has LFS files (the
    /// terminal UI's `lfs_box_layout`): one setting for every file list.
    fn lfs_only_box(&self, skin: &Skin) -> Option<gpui_kit::Stateful<gpui_kit::Div>> {
        use gitpoulpi_app::keymap::Action;
        if !self.lfs_has_files {
            return None;
        }
        Some(
            h_flex()
                .id("commit-lfs-only")
                .debug_selector(|| "commit-lfs-only".to_string())
                .flex_none()
                .gap(zpx(4.0))
                .text_xs()
                .text_color(skin.muted)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(if self.lfs_only.is_some() {
                    "[x]"
                } else {
                    "[ ]"
                })
                .child(if self.lfs_short.get() {
                    LFS_SHORT.to_string()
                } else {
                    lfs_full()
                })
                .on_click(|_, window, cx| {
                    crate::commands::run(
                        crate::commands::Command::Action(Action::LogLfsOnly),
                        window,
                        cx,
                    );
                }),
        )
    }

    /// The details box above the changed-files box (shared with the comparison).
    pub(super) fn changed_files(
        &self,
        details: gpui_kit::Div,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        // Nothing listed: say why (still reading, the read failed, the commit changed no file) instead of
        // an empty box that reads like a commit that changed nothing.
        let placeholder = match (
            &self.files_loaded,
            self.files.is_empty(),
            self.rows.is_empty(),
        ) {
            (None, _, _) => Some(msg::commit_detail::LOADING.get().to_string()),
            (Some(Err(why)), _, _) => Some(msg::commit_detail::diff_error(why)),
            (Some(Ok(())), true, true) => {
                Some(msg::commit_detail::NO_FILE_CHANGES_PAREN.get().to_string())
            }
            _ => None,
        };
        let list = match placeholder {
            Some(text) => div()
                .debug_selector(|| "cfiles-placeholder".to_string())
                .flex_1()
                .px(zpx(8.0))
                .py(zpx(4.0))
                .text_sm()
                .text_color(skin.muted)
                .child(text),
            None => self.file_list(
                self.rows.clone(),
                &self.scroll,
                "cfiles",
                ListKind::Commit,
                cx,
                skin,
            ),
        };
        let (files_title, files_hint) = crate::util::info_hint::split_at_gap(&self.files_title());
        let files_box = boxed(
            skin,
            files_title.into(),
            files_hint.map(|h| ("cfiles-title-info", h)),
            None,
        )
        .flex_1()
        .min_h_0()
        .relative()
        .children(self.badge_of(NavTarget::CommitFiles, skin, cx))
        .child(self.controls(skin, cx))
        .child(
            h_flex()
                .relative()
                .children(self.badge_of(NavTarget::CommitFilter, skin, cx))
                .flex_none()
                .px(zpx(8.0))
                .pb(zpx(4.0))
                .gap(zpx(6.0))
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(msg::commit_detail::FILTER_FILES.get()),
                )
                .child(
                    div()
                        .debug_selector(|| "detail-filter".to_string())
                        .key_context(FILTER_CONTEXT)
                        .flex_1()
                        .on_action(cx.listener(|this, _: &FilterDown, window, cx| {
                            this.filter_down(window, cx)
                        }))
                        .child(Input::new(&self.filter).small().cleanable(true)),
                )
                .child(self.lfs_probe(cx))
                .children(self.lfs_only_box(skin)),
        )
        .child(list)
        // With the keyboard: the lines around the sub-pane lit (`util::focus_mark`).
        .when(self.files_focused, |d| {
            d.child(crate::util::focus_mark::area("cfiles"))
        });
        v_flex()
            .size_full()
            .child(details.flex_none())
            .child(self.details_separator(skin, cx))
            .child(files_box)
    }
}

gpui_kit::actions!(gp_commit_filter, [FilterDown]);

/// Key context around the Filter files field.
const FILTER_CONTEXT: &str = "GpCommitFilter";

/// Binds the field's Down (inside the Input, so it comes before the input's own).
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([gpui_kit::KeyBinding::new(
        "down",
        FilterDown,
        Some("GpCommitFilter > Input"),
    )]);
}

/// The short form of the `LFS only` box, as the terminal UI's.
pub const LFS_SHORT: &str = "LFS";

/// The full label of the box.
pub fn lfs_full() -> String {
    msg::commit_detail::LFS_ONLY
        .get()
        .trim_end_matches(char::is_whitespace)
        .to_string()
}

/// Columns the filter field keeps before the box shrinks (the terminal UI's `LFS_BOX_MIN_FIELD`).
const LFS_BOX_MIN_FIELD: f32 = 8.0;
/// What the field's frame takes beyond its text: padding and the clear button.
const FIELD_CHROME: f32 = 36.0;

/// Whether the full `[x] LFS only` fits in a filter row `row_w` px wide while the field keeps
/// `LFS_BOX_MIN_FIELD` columns (`cell_w` px each): the terminal UI's rule, in pixels.
pub fn lfs_full_fits(row_w: f32, label_w: f32, full_w: f32, cell_w: f32) -> bool {
    let room = row_w - 2.0 * zpx(8.0).as_f32() - 2.0 * zpx(6.0).as_f32() - label_w - full_w;
    room >= LFS_BOX_MIN_FIELD * cell_w + FIELD_CHROME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fence_is_longer_than_any_backtick_run_in_the_text() {
        assert_eq!(fenced("one"), "```\none\n```");
        let f = fenced("a ```` b");
        assert!(f.starts_with("`````\n") && f.ends_with("\n`````"), "{f}");
    }

    #[test]
    fn refs_read_like_the_refs_pane() {
        assert_eq!(
            ref_label(&RefKind::LocalBranch {
                name: "main".into()
            }),
            "main"
        );
        assert_eq!(
            ref_label(&RefKind::RemoteBranch {
                remote: "origin".into(),
                name: "main".into()
            }),
            "origin/main"
        );
    }
}
