//! The Refs pane's sections share its height as the terminal UI's sidebar does (`sidebar_layout::
//! section_heights`): every open section asks for its content, and when they do not all fit the tallest
//! automatic section gives a whole row back first (a later one on a tie), then the ones the user sized, down to
//! one row each. Every section keeps its own scrollbar, so the hosting sections under LOCAL / REMOTE /
//! ... stay in view instead of being pushed out of the pane. With room to spare nothing grows past its
//! content.
//!
//! In pixels: the bodies are what is fitted; the headers, borders, gaps and splitters around them are a
//! fixed amount measured from the last frame (`chrome`).

use std::collections::HashMap;

/// A section of the stack: one of the Refs pane's kinds or a hosting list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Refs(usize),
    Hosting(u8),
}

/// The fitted body heights, shared by the Refs pane and its hosting sections.
pub type Fitted = std::rc::Rc<std::cell::RefCell<HashMap<Slot, f32>>>;

/// One open section: what its body asks for, the least it keeps, whether the user sized it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    pub slot: Slot,
    pub body: f32,
    pub min: f32,
    pub user: bool,
}

/// The body heights for `budget` pixels of bodies, `step` (one row) at a time.
pub fn fit(budget: f32, wants: &[Want], step: f32) -> HashMap<Slot, f32> {
    let mut h: Vec<f32> = wants.iter().map(|w| w.body.max(w.min)).collect();
    let total = |h: &[f32]| h.iter().sum::<f32>();
    for user_pass in [false, true] {
        while total(&h) > budget + 0.5 {
            let victim = wants
                .iter()
                .enumerate()
                .filter(|(i, w)| w.user == user_pass && h[*i] > w.min + 0.5)
                .max_by(|(i, _), (j, _)| {
                    h[*i]
                        .partial_cmp(&h[*j])
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(i.cmp(j))
                })
                .map(|(i, _)| i);
            let Some(i) = victim else { break };
            h[i] = (h[i] - step).max(wants[i].min);
        }
    }
    wants.iter().zip(h).map(|(w, h)| (w.slot, h)).collect()
}

impl super::RefsPanel {
    /// Shares the pane's height between the open sections for this frame: their bodies as [`fit`] gives
    /// them, measured against what the last frame drew (the headers, borders and gaps around the bodies are
    /// the stack's height less the bodies it drew).
    pub(super) fn fit_sections(&mut self, cx: &mut gpui_kit::Context<Self>) {
        use super::model::Kind;
        let view = self.pane_scroll.bounds().size.height.as_f32();
        // What the stack drew, from its first child's top to its last child's bottom (not the viewport: a
        // stack shorter than the pane must still read as short, or it would never grow back).
        let n = self.pane_scroll.children_count();
        let content = match (
            self.pane_scroll.bounds_for_item(0),
            n.checked_sub(1)
                .and_then(|last| self.pane_scroll.bounds_for_item(last)),
        ) {
            (Some(first), Some(last)) => (last.bottom() - first.top()).as_f32(),
            _ => view + self.pane_scroll.max_offset().y.as_f32().abs(),
        };
        let step = super::row_h();
        let mut wants = Vec::new();
        if self.maximized_kind().is_none() {
            for s in &self.sections {
                let kind = s.kind;
                let rows = s.rows.len();
                if self.closed.contains(&kind) || rows == 0 {
                    continue;
                }
                let ki = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
                let user = self.user_rows(kind);
                let body = match user {
                    Some(n) => Self::body_px(usize::from(n)),
                    None => Self::auto_body_px(rows),
                };
                wants.push(Want {
                    slot: Slot::Refs(ki),
                    body,
                    min: Self::body_px(1),
                    user: user.is_some(),
                });
            }
            for (key, body, min) in self.hosting.read(cx).natural_bodies() {
                wants.push(Want {
                    slot: Slot::Hosting(key),
                    body,
                    min,
                    user: false,
                });
            }
        }
        let prev = self.fitted.borrow().clone();
        let next = if view <= 0.0 || wants.is_empty() {
            HashMap::new()
        } else {
            // The bodies the last frame drew, whatever the sections ask for now: after a fold (or rows that
            // came) the stack measured is still the last frame's, and only its own bodies tell its chrome.
            let drawn: f32 = if self.fit_drawn.is_empty() {
                wants.iter().map(|w| w.body).sum()
            } else {
                self.fit_drawn.values().sum()
            };
            let chrome = (content - drawn).max(0.0);
            fit(view - chrome, &wants, step)
        };
        self.fit_drawn = wants
            .iter()
            .map(|w| (w.slot, next.get(&w.slot).map_or(w.body, |h| h.min(w.body))))
            .collect();
        if next != prev {
            *self.fitted.borrow_mut() = next;
            self.hosting.update(cx, |_, cx| cx.notify());
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(slot: Slot, body: f32, user: bool) -> Want {
        Want {
            slot,
            body,
            min: 24.0,
            user,
        }
    }

    #[test]
    fn room_enough_keeps_every_body_at_its_content() {
        let w = [
            want(Slot::Refs(0), 120.0, false),
            want(Slot::Hosting(0), 96.0, false),
        ];
        let h = fit(400.0, &w, 24.0);
        assert_eq!(h[&Slot::Refs(0)], 120.0);
        assert_eq!(h[&Slot::Hosting(0)], 96.0);
    }

    #[test]
    fn the_tallest_automatic_section_gives_first_and_everything_fits() {
        let w = [
            want(Slot::Refs(0), 240.0, false),
            want(Slot::Refs(1), 96.0, false),
            want(Slot::Hosting(0), 240.0, false),
            want(Slot::Hosting(1), 120.0, false),
        ];
        let h = fit(480.0, &w, 24.0);
        let sum: f32 = h.values().sum();
        assert!(sum <= 480.5, "{h:?}");
        assert_eq!(h[&Slot::Refs(1)], 96.0, "the short one keeps its content");
        assert!(h[&Slot::Hosting(1)] > 24.0, "the issues keep rows: {h:?}");
    }

    #[test]
    fn a_sized_section_gives_only_after_the_automatic_ones_and_never_below_one_row() {
        let w = [
            want(Slot::Refs(0), 200.0, true),
            want(Slot::Refs(1), 200.0, false),
        ];
        let h = fit(250.0, &w, 24.0);
        assert_eq!(h[&Slot::Refs(0)], 200.0);
        assert_eq!(h[&Slot::Refs(1)], 32.0, "whole rows: 200 less 7 rows of 24");
        let h = fit(10.0, &w, 24.0);
        assert_eq!(h[&Slot::Refs(0)], 24.0);
        assert_eq!(h[&Slot::Refs(1)], 24.0);
    }
}
