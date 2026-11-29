//! The Workflow page's master list: the bases, the topic types and the finish
//! rules of the selected topic type, each group under its header, and the
//! writers behind its buttons.
//!
//! The page edits a draft [`Workflow`]. A frontend keeps its [`Selection`]
//! (what the list points at), reads [`list_spec`], and turns each
//! [`ListOp`] into [`apply_op`], which changes the draft and returns the
//! selection afterwards. Nothing is written to a file here: Save does that.

mod draft;
mod rows;
mod values;

pub use draft::{branch_names, shared_path, ButtonOutcome, HookEdit, WfCtx, WorkflowDraft};
pub use values::{override_from, WfButton, WfTarget};

use super::lists::{unique_id, AddKind, ListItem, ListOp, ListSpec, Mark};
use gitpoulpi_core::workflow::{BaseBranch, BranchPattern, FinishTarget, TopicType, Workflow};
use gitpoulpi_i18n::msg::settings_workflow as t;

/// What the list's selection points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WfKind {
    #[default]
    General,
    Base,
    Topic,
    /// A finish rule of the selected topic type.
    Finish,
}

/// The selection: a kind and the index in each group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selection {
    pub kind: WfKind,
    pub base: usize,
    pub topic: usize,
    pub finish: usize,
}

impl Selection {
    /// The selected kind, falling back to the first rule when what the
    /// indexes point at is gone (removed, or the draft was replaced).
    pub fn kind(&self, wf: &Workflow) -> WfKind {
        match self.kind {
            WfKind::Base if self.base < wf.bases.len() => WfKind::Base,
            WfKind::Topic if self.topic < wf.topics.len() => WfKind::Topic,
            WfKind::Finish
                if wf
                    .topics
                    .get(self.topic)
                    .is_some_and(|tp| self.finish < tp.finish.len()) =>
            {
                WfKind::Finish
            }
            // Nothing valid selected: the first rule, or none at all.
            _ if !wf.bases.is_empty() => WfKind::Base,
            _ if !wf.topics.is_empty() => WfKind::Topic,
            _ => WfKind::General,
        }
    }

    /// The topic type whose finish rules the list shows.
    pub fn current_topic(&self, wf: &Workflow) -> Option<usize> {
        let n = wf.topics.len();
        (n > 0).then(|| self.topic.min(n - 1))
    }

    /// Replaces a selection that points at nothing by the first rule (the
    /// list has no General row: that is the other tab).
    pub fn normalised(mut self, wf: &Workflow) -> Self {
        let kind = self.kind(wf);
        let (nb, nt) = (wf.bases.len(), wf.topics.len());
        self.kind = kind;
        match kind {
            WfKind::Base => self.base = self.base.min(nb.saturating_sub(1)),
            WfKind::Topic => self.topic = self.topic.min(nt.saturating_sub(1)),
            WfKind::General | WfKind::Finish => {}
        }
        self
    }

    /// The list index of the selection.
    pub fn list_index(&self, wf: &Workflow) -> usize {
        let (nb, nt) = (wf.bases.len(), wf.topics.len());
        match self.kind(wf) {
            WfKind::General => 0,
            WfKind::Base => self.base.min(nb.saturating_sub(1)),
            WfKind::Topic => nb + self.topic.min(nt.saturating_sub(1)),
            WfKind::Finish => nb + nt + self.finish,
        }
    }

    /// The selection after the list item `index` was picked.
    pub fn select(mut self, wf: &Workflow, index: usize) -> Self {
        let (kind, at) = decode(wf, index);
        self.kind = kind;
        match kind {
            WfKind::General => {}
            WfKind::Base => self.base = at,
            WfKind::Topic => {
                if self.topic != at {
                    self.finish = 0;
                }
                self.topic = at;
            }
            WfKind::Finish => self.finish = at,
        }
        self
    }
}

/// List index -> (kind, index within its group).
pub fn decode(wf: &Workflow, i: usize) -> (WfKind, usize) {
    let (nb, nt) = (wf.bases.len(), wf.topics.len());
    if i < nb {
        (WfKind::Base, i)
    } else if i < nb + nt {
        (WfKind::Topic, i - nb)
    } else {
        (WfKind::Finish, i - nb - nt)
    }
}

/// The list: the bases, the topic types, and the finish rules of the topic
/// type in play, each group under its header.
pub fn list_spec(wf: &Workflow, sel: &Selection) -> ListSpec {
    let group = |g: &str| Some(g.to_string());
    let mut items = Vec::new();
    for b in &wf.bases {
        items.push(ListItem {
            label: if b.name.is_empty() {
                t::UNNAMED.get().to_string()
            } else {
                b.name.clone()
            },
            sub: b.parent.clone().filter(|p| !p.is_empty()),
            group: group(t::HEADING_BASES.get()),
            ..ListItem::default()
        });
    }
    for tp in &wf.topics {
        let problem = BranchPattern::parse(&tp.pattern).err();
        items.push(ListItem {
            label: tp.display_label().to_string(),
            sub: Some(tp.pattern.clone()).filter(|p| !p.is_empty()),
            mark: problem.map_or(Mark::None, |e| Mark::Problem(e.to_string())),
            group: group(t::HEADING_TOPICS.get()),
            ..ListItem::default()
        });
    }
    if let Some(tp) = sel.current_topic(wf).and_then(|i| wf.topics.get(i)) {
        for x in &tp.finish {
            items.push(ListItem {
                label: if x.into.is_empty() {
                    t::UNNAMED.get().to_string()
                } else {
                    x.into.clone()
                },
                sub: Some(tp.display_label().to_string()),
                group: group(t::GROUP_FINISH.get()),
                ..ListItem::default()
            });
        }
    }
    ListSpec {
        title: t::LIST_TITLE.get().to_string(),
        items,
        add: AddKind::Menu(vec![
            t::ADD_KIND_BASE.get().to_string(),
            t::ADD_KIND_TOPIC.get().to_string(),
            t::ADD_KIND_FINISH.get().to_string(),
        ]),
        duplicate: false,
        reorder: true,
        min_len: 0,
    }
}

/// Why a gesture changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A finish rule needs a topic type first ([`t::NEED_TOPIC`]).
    NeedTopic,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Self::NeedTopic => t::NEED_TOPIC.get(),
        }
    }
}

/// Applies a list gesture to the draft. `Ok(None)`: not a gesture of this
/// page, nothing changed. `Ok(Some(selection))`: the draft changed and the
/// selection is now `selection`.
pub fn apply_op(
    wf: &mut Workflow,
    sel: Selection,
    op: &ListOp,
) -> Result<Option<Selection>, Refusal> {
    let mut sel = sel;
    match *op {
        ListOp::Add(Some(0)) => {
            let name = unique_id("branch", |c| wf.bases.iter().any(|b| b.name == c));
            wf.bases.push(BaseBranch {
                name,
                ..Default::default()
            });
            sel.base = wf.bases.len() - 1;
            sel.kind = WfKind::Base;
        }
        ListOp::Add(Some(1)) => {
            let id = unique_id("topic", |c| wf.topics.iter().any(|tp| tp.id == c));
            let parent = wf.bases.first().map(|b| b.name.clone());
            wf.topics.push(TopicType {
                pattern: format!("{id}/{{slug}}"),
                id,
                parent,
                ..Default::default()
            });
            sel.topic = wf.topics.len() - 1;
            sel.finish = 0;
            sel.kind = WfKind::Topic;
        }
        ListOp::Add(Some(2)) => {
            let Some(ti) = sel.current_topic(wf) else {
                return Err(Refusal::NeedTopic);
            };
            let into = wf
                .topics
                .get(ti)
                .and_then(|tp| tp.parent.clone())
                .or_else(|| wf.bases.first().map(|b| b.name.clone()))
                .unwrap_or_default();
            if let Some(tp) = wf.topics.get_mut(ti) {
                tp.finish.push(FinishTarget {
                    into,
                    ..Default::default()
                });
                sel.finish = tp.finish.len() - 1;
                sel.topic = ti;
                sel.kind = WfKind::Finish;
            }
        }
        ListOp::Remove(i) => return Ok(remove(wf, sel, i)),
        ListOp::Move { from, to } => return Ok(shift_item(wf, sel, from, to)),
        _ => return Ok(None),
    }
    Ok(Some(sel))
}

fn remove(wf: &mut Workflow, mut sel: Selection, i: usize) -> Option<Selection> {
    let (kind, at) = decode(wf, i);
    let ti = sel.current_topic(wf).unwrap_or(0);
    match kind {
        WfKind::General => {}
        WfKind::Base => {
            if at < wf.bases.len() {
                let gone = wf.bases.remove(at);
                for b in &mut wf.bases {
                    if b.parent.as_deref() == Some(gone.name.as_str()) {
                        b.parent = None;
                    }
                }
                for tp in &mut wf.topics {
                    if tp.parent.as_deref() == Some(gone.name.as_str()) {
                        tp.parent = None;
                    }
                }
                sel.base = at.saturating_sub(1);
                sel.kind = if wf.bases.is_empty() {
                    WfKind::General
                } else {
                    WfKind::Base
                };
            }
        }
        WfKind::Topic => {
            if at < wf.topics.len() {
                wf.topics.remove(at);
                sel.topic = at.saturating_sub(1);
                sel.finish = 0;
                sel.kind = if wf.topics.is_empty() {
                    WfKind::General
                } else {
                    WfKind::Topic
                };
            }
        }
        WfKind::Finish => {
            let mut left = None;
            if let Some(tp) = wf.topics.get_mut(ti) {
                if at < tp.finish.len() {
                    tp.finish.remove(at);
                    left = Some(tp.finish.len());
                }
            }
            if let Some(left) = left {
                sel.finish = at.saturating_sub(1);
                sel.kind = if left == 0 {
                    WfKind::Topic
                } else {
                    WfKind::Finish
                };
            }
        }
    }
    Some(sel)
}

/// Moves within a group only (the list never offers a cross-group move).
fn shift_item(wf: &mut Workflow, mut sel: Selection, from: usize, to: usize) -> Option<Selection> {
    let (kind, a) = decode(wf, from);
    let (kind_to, b) = decode(wf, to);
    if kind != kind_to {
        return None;
    }
    let ti = sel.current_topic(wf).unwrap_or(0);
    fn shift<T>(v: &mut Vec<T>, a: usize, b: usize) -> bool {
        if a >= v.len() || b >= v.len() {
            return false;
        }
        let item = v.remove(a);
        v.insert(b, item);
        true
    }
    match kind {
        WfKind::General => {}
        WfKind::Base => {
            if shift(&mut wf.bases, a, b) {
                sel.base = b;
            }
        }
        WfKind::Topic => {
            if shift(&mut wf.topics, a, b) {
                sel.topic = b;
            }
        }
        WfKind::Finish => {
            let moved = wf
                .topics
                .get_mut(ti)
                .is_some_and(|tp| shift(&mut tp.finish, a, b));
            if moved {
                sel.finish = b;
            }
        }
    }
    Some(sel)
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    fn wf() -> Workflow {
        let mut w = Workflow::default();
        w.bases = vec![
            BaseBranch {
                name: "main".into(),
                ..Default::default()
            },
            BaseBranch {
                name: "dev".into(),
                parent: Some("main".into()),
                ..Default::default()
            },
        ];
        w
    }

    #[test]
    fn adds_select_the_new_item_and_a_finish_rule_needs_a_topic() {
        let mut w = wf();
        let sel = Selection::default();
        assert_eq!(
            apply_op(&mut w, sel, &ListOp::Add(Some(2))),
            Err(Refusal::NeedTopic)
        );
        let sel = apply_op(&mut w, sel, &ListOp::Add(Some(1)))
            .unwrap()
            .unwrap();
        assert_eq!((sel.kind, sel.topic), (WfKind::Topic, 0));
        assert_eq!(w.topics[0].pattern, "topic/{slug}");
        let sel = apply_op(&mut w, sel, &ListOp::Add(Some(2)))
            .unwrap()
            .unwrap();
        assert_eq!(sel.kind, WfKind::Finish);
        assert_eq!(w.topics[0].finish[0].into, "main");
        let sel = apply_op(&mut w, sel, &ListOp::Add(Some(0)))
            .unwrap()
            .unwrap();
        assert_eq!(
            (sel.kind, w.bases[2].name.as_str()),
            (WfKind::Base, "branch")
        );
        assert_eq!(list_spec(&w, &sel).items.len(), 3 + 1 + 1);
    }

    #[test]
    fn removing_a_base_unparents_its_children_and_moves_stay_in_a_group() {
        let mut w = wf();
        let sel = Selection {
            kind: WfKind::Base,
            ..Selection::default()
        };
        let after = apply_op(&mut w, sel, &ListOp::Remove(0)).unwrap().unwrap();
        assert!(w.bases[0].parent.is_none() && w.bases.len() == 1);
        assert_eq!(after.kind, WfKind::Base);
        let mut w = wf();
        w.topics.push(TopicType::default());
        assert_eq!(
            apply_op(&mut w, sel, &ListOp::Move { from: 0, to: 2 }),
            Ok(None)
        );
        let moved = apply_op(&mut w, sel, &ListOp::Move { from: 0, to: 1 })
            .unwrap()
            .unwrap();
        assert_eq!((moved.base, w.bases[1].name.as_str()), (1, "main"));
    }

    #[test]
    fn selection_falls_back_and_maps_to_list_indexes() {
        let mut w = wf();
        let stale = Selection {
            kind: WfKind::Topic,
            ..Selection::default()
        };
        assert_eq!(stale.kind(&w), WfKind::Base);
        w.topics.push(TopicType::default());
        let picked = Selection::default().select(&w, 2);
        assert_eq!((picked.kind, picked.topic), (WfKind::Topic, 0));
        assert_eq!(picked.list_index(&w), 2);
    }
}
