//! `Copy as Mermaid gitGraph` (`Shift+Y`): the selected commits (or the one under the cursor) as a Mermaid
//! `gitGraph` script, the text the CLI's `log --format mermaid` prints too. The terminal UI's popup
//! (`mermaid_popup.rs`): which commits, how much detail, which direction, the fence, a live preview of the
//! exact text Copy puts on the clipboard. Detail, direction and fence are remembered (`ui.mermaid_*` of
//! `config.toml`).

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_core::domain::{
    attach_refs, commits_to_tip, mermaid_git_graph, CommitNode, MermaidDetail, MermaidOptions,
    MermaidOrientation, Oid,
};
use gitpoulpi_i18n::msg::mermaid as m;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, ClipboardItem, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::LogPanel;
use crate::form_dialog::{self, ComboOption, Field, FormSpec};
use crate::prefs::PrefsStore;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The fields of the form, in the terminal UI's order.
const SCOPE: usize = 0;
const DETAIL: usize = 1;
const DIRECTION: usize = 2;
const FENCE: usize = 3;

/// The script for `commits`.
pub(super) fn script(commits: &[CommitNode], head: Option<Oid>, opts: &MermaidOptions) -> String {
    mermaid_git_graph(commits, head, opts)
}

fn detail_label(d: MermaidDetail) -> &'static str {
    match d {
        MermaidDetail::Structure => m::DETAIL_STRUCTURE.get(),
        MermaidDetail::Refs => m::DETAIL_REFS.get(),
        MermaidDetail::Subjects => m::DETAIL_SUBJECTS.get(),
        MermaidDetail::Full => m::DETAIL_FULL.get(),
    }
}

fn orientation_label(o: MermaidOrientation) -> &'static str {
    match o {
        MermaidOrientation::Lr => m::ORIENTATION_LR.get(),
        MermaidOrientation::Tb => m::ORIENTATION_TB.get(),
    }
}

/// The value of the scope rows.
const SELECTION: &str = "selection";
const TO_HEAD: &str = "to_head";

/// What the open form works from.
struct Source {
    picked: Vec<CommitNode>,
    to_head: Vec<CommitNode>,
    head: Option<Oid>,
    subject_width: usize,
}

impl Source {
    fn text(
        &self,
        scope: &str,
        detail: MermaidDetail,
        orientation: MermaidOrientation,
        fence: bool,
    ) -> String {
        let commits = if scope == TO_HEAD {
            &self.to_head
        } else {
            &self.picked
        };
        script(
            commits,
            self.head,
            &MermaidOptions {
                detail,
                orientation,
                fence,
                subject_width: self.subject_width,
            },
        )
    }
}

/// The scrollable box under the fields with the exact text Copy puts on the clipboard.
pub struct MermaidPreview {
    text: String,
}

impl Render for MermaidPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(m::PREVIEW.get().to_string()),
            )
            .child(
                div()
                    .id("mermaid-preview")
                    .debug_selector(|| "mermaid-preview".to_string())
                    .h(zpx(220.0))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(3.0))
                    .p_1()
                    .text_xs()
                    .font_family(crate::fonts::MONO_FAMILY)
                    .text_color(skin.text)
                    .children(
                        self.text
                            .lines()
                            .map(|l| div().whitespace_nowrap().child(l.to_string())),
                    )
                    .when(self.text.is_empty(), |d| d.child(" ")),
            )
    }
}

/// The open form's preview (tests read what it shows).
pub fn current_preview(cx: &App) -> Option<String> {
    let form = form_dialog::current(cx)?;
    PREVIEW.with(|p| {
        p.borrow()
            .as_ref()
            .and_then(|(f, v)| (f == &form.entity_id()).then(|| v.read(cx).text.clone()))
    })
}

thread_local! {
    static PREVIEW: RefCell<Option<(gpui_kit::EntityId, Entity<MermaidPreview>)>> = const { RefCell::new(None) };
}

impl LogPanel {
    /// Opens the form for the selected commits.
    pub fn copy_mermaid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut nodes: Vec<CommitNode> = self.data.nodes.as_ref().clone();
        attach_refs(&mut nodes, &self.data.refs);
        let mut selected = self.target_commits();
        selected.retain(|id| nodes.iter().any(|n| n.id == *id));
        if selected.is_empty() {
            return self.say(m::NO_COMMITS.get(), cx);
        }
        let head = self.data.head;
        let picked: Vec<CommitNode> = nodes
            .iter()
            .filter(|n| selected.contains(&n.id))
            .cloned()
            .collect();
        let to_head = head
            .map(|h| commits_to_tip(&nodes, &selected, h))
            .unwrap_or_default();
        let ui = PrefsStore::get(cx).common().ui.clone();
        let source = Rc::new(Source {
            head,
            subject_width: ui.mermaid_subject_width as usize,
            picked,
            to_head,
        });
        let mut scopes = vec![ComboOption::new(
            m::scope_selection(source.picked.len() as u64),
            SELECTION,
        )];
        let mut scope = SELECTION;
        if head.is_some() && source.to_head.len() > source.picked.len() {
            scopes.push(ComboOption::new(
                m::scope_to_head(source.to_head.len() as u64),
                TO_HEAD,
            ));
            // One commit alone is a dot: the useful default is the run to HEAD.
            if source.picked.len() == 1 {
                scope = TO_HEAD;
            }
        }
        let details: Vec<ComboOption> = MermaidDetail::ALL
            .into_iter()
            .map(|d| ComboOption::new(detail_label(d), d.as_str()))
            .collect();
        let directions: Vec<ComboOption> = MermaidOrientation::ALL
            .into_iter()
            .map(|o| ComboOption::new(orientation_label(o), o.as_str()))
            .collect();
        let spec = FormSpec {
            title: m::TITLE.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::combo(m::SCOPE_LABEL.get(), "", scopes, scope, false),
                Field::combo(
                    m::DETAIL_LABEL.get(),
                    "",
                    details,
                    ui.mermaid_detail.as_str(),
                    false,
                ),
                Field::combo(
                    m::ORIENTATION_LABEL.get(),
                    "",
                    directions,
                    ui.mermaid_orientation.as_str(),
                    false,
                ),
                Field::check(m::FENCE.get(), ui.mermaid_fence),
            ],
            submit: m::COPY_BUTTON.get().to_string(),
            cancel: m::CLOSE_BUTTON.get().to_string(),
        };
        let first = source.text(
            scope,
            ui.mermaid_detail,
            ui.mermaid_orientation,
            ui.mermaid_fence,
        );
        let preview = cx.new(|_| MermaidPreview { text: first });
        let copy_source = source.clone();
        let form = form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |values, _window, cx| {
                let (scope, detail, orientation, fence) = read(&values);
                let text = copy_source.text(&scope, detail, orientation, fence);
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                crate::commands::status::set(cx, msg_copied(&text));
            },
        );
        PREVIEW.with(|p| *p.borrow_mut() = Some((form.entity_id(), preview.clone())));
        let weak_form = form.downgrade();
        let shown = preview.clone();
        form.update(cx, |f, cx| {
            // The terminal UI's order: Copy, then Close.
            f.set_submit_first(cx);
            // The terminal UI's label column left of Scope, Detail and Direction.
            f.set_beside(0, cx);
            f.set_body(preview.into(), cx);
            f.set_hints(
                || {
                    vec![
                        ("Tab".to_string(), m::HINT_NEXT.get().to_string()),
                        ("Enter".to_string(), m::HINT_COPY.get().to_string()),
                        (
                            "\u{2191}/\u{2193}".to_string(),
                            m::HINT_SCROLL.get().to_string(),
                        ),
                    ]
                },
                cx,
            );
            f.set_on_edit(Rc::new(move |ix, _window, cx| {
                let Some(form) = weak_form.upgrade() else {
                    return;
                };
                let values = form.read(cx).values(cx);
                let (scope, detail, orientation, fence) = read(&values);
                remember(ix, detail, orientation, fence, cx);
                let text = source.text(&scope, detail, orientation, fence);
                shown.update(cx, |p, cx| {
                    p.text = text;
                    cx.notify();
                });
            }));
        });
    }
}

/// The form's answer: scope, detail, direction, fence.
fn read(values: &form_dialog::Values) -> (String, MermaidDetail, MermaidOrientation, bool) {
    (
        values.text(SCOPE).to_string(),
        MermaidDetail::parse(values.text(DETAIL)).unwrap_or_default(),
        MermaidOrientation::parse(values.text(DIRECTION)).unwrap_or_default(),
        values.check(FENCE),
    )
}

/// Writes the one setting field `ix` changed, as the terminal UI does.
fn remember(
    ix: usize,
    detail: MermaidDetail,
    orientation: MermaidOrientation,
    fence: bool,
    cx: &mut App,
) {
    match ix {
        DETAIL => PrefsStore::set_common(cx, "ui.mermaid_detail", detail.as_str().into(), |c| {
            c.ui.mermaid_detail = detail
        }),
        DIRECTION => PrefsStore::set_common(
            cx,
            "ui.mermaid_orientation",
            orientation.as_str().into(),
            |c| c.ui.mermaid_orientation = orientation,
        ),
        FENCE => PrefsStore::set_common(cx, "ui.mermaid_fence", fence.to_string(), |c| {
            c.ui.mermaid_fence = fence
        }),
        _ => {}
    }
}

/// The status line after a copy: "copied Mermaid gitGraph (first line...)".
fn msg_copied(text: &str) -> String {
    gitpoulpi_i18n::msg::input::copied(
        m::COPIED_WHAT.get(),
        text.lines().next().unwrap_or_default().to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_is_a_git_graph() {
        let node = CommitNode {
            id: Oid([1; 20]),
            parents: vec![],
            summary: "first".into(),
            message: "first".into(),
            author_name: "Ada".into(),
            author_email: String::new(),
            timestamp: 0,
            refs: vec![],
        };
        let opts = MermaidOptions {
            detail: Default::default(),
            orientation: Default::default(),
            fence: false,
            subject_width: 40,
        };
        assert!(script(&[node], None, &opts).contains("gitGraph"));
    }
}
