//! The banner strips over the Log, as the terminal UI draws them: one row on the Log's top border row, a
//! second one on its bottom border row (a third has no room and is not drawn). In the terminal UI's order:
//! the operation (merge, cherry-pick, revert, rebase or `git am`), the running sequence, the pending
//! auto-stash, the stale index lock, the proactive conflict badge, then the notice of the repository's own
//! sequences nobody trusted yet (a question, so it only takes a row the others left free), the notice of
//! the tags a remote deleted (`gone_tags.rs`), and last the desktop's own offer of a font (`cjk_font`). Every strip is one painter: the
//! theme's banner fill, the warning-coloured words that give way to an ellipsis, and the buttons on the
//! right (the destructive one in the banner's danger fill, a hover in the button hover fill).
//!
//! The badge asks the daemon (`PredictConflicts`, debounced) once per key: a hash of every branch's target
//! (a commit, a fetch, a checkout). It is shown only while the answer's HEAD is the HEAD now.

use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use crate::zoom::zpx;
use gitpoulpi_core::domain::conflict_prevention::{ConflictPrediction, PredictionStatus};
use gitpoulpi_core::domain::{Oid, OperationKind, Ref, RefKind};
use gitpoulpi_i18n::msg::conflict_prevention as t;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::commit::BannerButton;
use super::Workspace;
use crate::commands::git_ops::StuckOp;
use crate::theme::Skin;

/// What the daemon waits for before it merges: the repository must be quiet.
const DEBOUNCE_MS: u64 = 2000;

/// The room the words keep before a button is dropped to make some, in characters (the terminal UI's
/// `MIN_TEXT_ROOM`).
const MIN_TEXT_CELLS: usize = 24;

/// How many strips the Log's two border rows have room for.
const SLOTS: usize = 2;

/// What a strip button does.
#[derive(Clone, Copy)]
pub(in crate::app) enum StripAct {
    Banner(BannerButton),
    Stuck(StuckOp),
    Badge,
    /// Review, Trust or Ignore of the repository's own sequences: the palette commands' twins.
    RepoSequences(crate::commands::sequence_ops::SequenceOp),
    /// Continue or Abort group of a grouped push or pull paused on conflicts (`group_strip.rs`).
    Group(super::group_strip::GroupBtn),
    /// Review... or Later of the tags a remote deleted (`gone_tags.rs`): the palette commands' twins.
    Refs(crate::commands::refs_ops::RefOp),
    /// Download, Details... or No thanks of the font offer (`cjk_font`): the palette rows' twins.
    CjkFont(crate::cjk_font::ui::Act),
}

pub(in crate::app) struct StripBtn {
    pub id: &'static str,
    pub label: String,
    pub danger: bool,
    pub act: StripAct,
    /// Greyed and inert (the paused group's Continue until the daemon says the resolution is concluded).
    pub disabled: bool,
}

pub(in crate::app) struct Strip {
    pub id: &'static str,
    /// The words at every length they can be drawn at, longest first (the first that fits is drawn, the last
    /// one cut with an ellipsis when none does).
    pub texts: Vec<String>,
    /// A tooltip of the words, when they leave something out.
    pub tip: Option<String>,
    /// Empty: the buttons that leave the words too little room are dropped from the left (the last one
    /// stays). Else each button's priority (0 = kept longest): the strip never loses a button, what does not
    /// fit folds into a `...` at the end whose menu runs the same command (the terminal UI's
    /// `paint_strip_folding`; only a stuck-state button can fold).
    pub fold: Vec<u8>,
    pub buttons: Vec<StripBtn>,
}

/// A superseded request (another window asked) is asked again after this (the terminal UI's rule).
const RETRY_AFTER: Duration = Duration::from_secs(3);

/// The proactive badge's state: the last answer and the key it was asked for, the request in flight, a
/// failed key and the wait before a superseded request is asked again (the terminal UI's `ConflictBadge`).
#[derive(Default)]
pub(in crate::app) struct ConflictBadge {
    known: Option<(u64, ConflictPrediction)>,
    asked: Option<u64>,
    failed: Option<u64>,
    retry_at: Option<Instant>,
}

/// Hash of what a prediction depends on: every branch's target (a tag is nobody's base).
pub(in crate::app) fn key_of(refs: &[Ref]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for r in refs {
        match &r.kind {
            RefKind::LocalBranch { name } => (0u8, name, r.is_head).hash(&mut hasher),
            RefKind::RemoteBranch { remote, name } => (1u8, remote, name).hash(&mut hasher),
            RefKind::Tag { .. } => continue,
        }
        r.target.hash(&mut hasher);
    }
    hasher.finish()
}

impl ConflictBadge {
    /// The prediction to show: conflicts, for the HEAD that is checked out now.
    pub(in crate::app) fn shown(&self, head: Option<Oid>) -> Option<&ConflictPrediction> {
        let (_, p) = self.known.as_ref()?;
        let head = head?;
        (p.status == PredictionStatus::Conflicts && p.head.as_deref() == Some(&head.to_hex()))
            .then_some(p)
    }

    /// Whether a request for `key` must be sent now; when so it is marked in flight. Nothing is asked when
    /// the answer is known, in flight or failed for this key, or while a superseded request waits to be
    /// asked again.
    pub(in crate::app) fn should_ask(&mut self, key: u64, now: Instant) -> bool {
        let answered = matches!(&self.known, Some((k, _)) if *k == key);
        let waiting = self.retry_at.is_some_and(|at| now < at);
        if answered || self.asked == Some(key) || waiting || self.failed == Some(key) {
            return false;
        }
        self.retry_at = None;
        self.asked = Some(key);
        true
    }

    /// The daemon answered the request for `asked`; `current` is the key of the branches now (`None` on
    /// a detached HEAD). A superseded answer is asked again after [`RETRY_AFTER`]; an answer to a question
    /// no longer asked is dropped; a failure is not asked again for the same key.
    pub(in crate::app) fn answered(
        &mut self,
        asked: u64,
        current: Option<u64>,
        answer: Result<ConflictPrediction, ()>,
        now: Instant,
    ) {
        self.asked = None;
        match answer {
            Ok(p) if p.status == PredictionStatus::Superseded => {
                self.retry_at = Some(now + RETRY_AFTER);
            }
            Ok(p) if current == Some(asked) => self.known = Some((asked, p)),
            Ok(_) => {}
            Err(()) => self.failed = Some(asked),
        }
    }

    /// What was answered may no longer apply (Settings changed: a switch or the Base branches may have).
    pub(in crate::app) fn forget(&mut self) {
        *self = Self::default();
    }
}

/// "Conflicts with origin/main in 2 files".
pub fn badge_text(p: &ConflictPrediction) -> String {
    t::badge(p.files.len() as u64, p.base_ref.as_deref().unwrap_or("?"))
}

/// The font for the interface's language, offered once: Download, Details..., No thanks.
fn cjk_font_strip() -> Option<Strip> {
    use crate::cjk_font::ui::{offer, Act};
    let words = offer()?;
    let button = |id, label, act| StripBtn {
        id,
        label,
        danger: false,
        act: StripAct::CjkFont(act),
        disabled: false,
    };
    Some(Strip {
        id: "cjk-font-offer",
        fold: Vec::new(),
        texts: vec![words.text],
        tip: Some(words.tip),
        buttons: vec![
            button("cjk-font-download", words.download, Act::Download),
            button("cjk-font-details", words.details, Act::Details),
            button("cjk-font-decline", words.decline, Act::Decline),
        ],
    })
}

impl Workspace {
    /// Asks the daemon for a prediction when the branches moved (once per key; the daemon supersedes an older
    /// request). Nothing to ask about on a detached or unborn HEAD: the old answer is dropped.
    pub(in crate::app) fn tick_conflict_badge(&mut self, cx: &mut Context<Self>) {
        let refs = self.refs.read(cx).snapshot().refs;
        if gitpoulpi_app::ref_rules::head_oid(&refs).is_none() {
            self.badge = ConflictBadge::default();
            return;
        }
        let key = key_of(&refs);
        if !self.badge.should_ask(key, Instant::now()) {
            return;
        }
        let asked = self.backend.call_typed::<ConflictPrediction>(
            OperationKind::PredictConflicts,
            serde_json::json!({ "debounce_ms": DEBOUNCE_MS }),
        );
        cx.spawn(async move |this, cx| {
            let answer = asked.await.map_err(|_| ());
            let _ = this.update(cx, |ws, cx| {
                let refs = ws.refs.read(cx).snapshot().refs;
                let current = gitpoulpi_app::ref_rules::head_oid(&refs).map(|_| key_of(&refs));
                ws.badge.answered(key, current, answer, Instant::now());
                cx.notify();
            });
        })
        .detach();
    }

    /// Hands the badge an answer for the branches as they are now (what the daemon's reply does).
    pub fn adopt_prediction(&mut self, p: ConflictPrediction, cx: &mut Context<Self>) {
        let key = key_of(&self.refs.read(cx).snapshot().refs);
        self.badge.known = Some((key, p));
        cx.notify();
    }

    fn badge_strip(&self, cx: &mut Context<Self>) -> Option<Strip> {
        let head = self.refs.read(cx).head_oid();
        let p = self.badge.shown(head)?;
        Some(Strip {
            id: "conflict-badge",
            tip: None,
            fold: Vec::new(),
            texts: vec![badge_text(p)],
            buttons: vec![StripBtn {
                id: "conflict-badge-show",
                label: t::BADGE_BUTTON.get().to_string(),
                danger: false,
                act: StripAct::Badge,
                disabled: false,
            }],
        })
    }

    /// The repository defines sequences nobody trusted yet (or that changed since): Review, Trust, Ignore.
    fn repo_sequences_strip(&self) -> Option<Strip> {
        use crate::commands::sequence_ops::SequenceOp as Op;
        use gitpoulpi_i18n::msg::sequence_run as m;
        let notice = crate::sequence_run::repo::notice()?;
        let button = |id, label: &str, op| StripBtn {
            id,
            label: label.to_string(),
            danger: false,
            act: StripAct::RepoSequences(op),
            disabled: false,
        };
        Some(Strip {
            id: "repo-sequences",
            tip: None,
            fold: Vec::new(),
            texts: vec![format!(
                "\u{25b6} {}",
                crate::sequence_run::repo::notice_text(&notice)
            )],
            buttons: vec![
                button(
                    "repo-sequences-review",
                    m::REPO_BUTTON_REVIEW.get(),
                    Op::RepoReview,
                ),
                button(
                    "repo-sequences-trust",
                    m::REPO_BUTTON_TRUST.get(),
                    Op::RepoTrust,
                ),
                button(
                    "repo-sequences-ignore",
                    m::REPO_BUTTON_IGNORE.get(),
                    Op::RepoIgnore,
                ),
            ],
        })
    }

    /// A click on a strip button.
    fn strip_click(&mut self, act: StripAct, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            StripAct::Banner(b) => self.banner_click(b, window, cx),
            StripAct::Stuck(op) => self.run_stuck_op(op, window, cx),
            StripAct::Badge => self.show_predicted_conflicts(cx),
            StripAct::Group(b) => self.group_strip_click(b, window, cx),
            StripAct::Refs(op) => self.run_ref_op(op, None, window, cx),
            StripAct::CjkFont(act) => window.defer(cx, move |window, cx| {
                crate::cjk_font::ui::run(act, window, cx)
            }),
            // Run after this update: the review opens a dialog and the answers rebuild the keymap.
            StripAct::RepoSequences(op) => window.defer(cx, move |window, cx| {
                crate::commands::sequence_ops::run(op, window, cx);
                cx.refresh_windows();
            }),
        }
    }

    /// The Log wrapped in its strips: the first on the top row, the second on the bottom row.
    pub(in crate::app) fn with_log_strips(
        &self,
        log: AnyElement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut strips: Vec<AnyElement> = Vec::new();
        if let Some(s) = self.operation_strip(cx) {
            strips.push(self.paint_strip(s, window, cx));
        }
        strips.extend(self.sequence_strip(cx));
        // The terminal UI's order: the pending auto-stash, the paused grouped push, the stale index lock.
        let mut stuck = self.stuck_strips(cx);
        let lock_at = stuck
            .iter()
            .position(|s| s.id == "stuck-lock")
            .unwrap_or(stuck.len());
        if let Some(group) = self.group_strip() {
            stuck.insert(lock_at, group);
        }
        for s in stuck {
            strips.push(self.paint_strip(s, window, cx));
        }
        if let Some(s) = self.badge_strip(cx) {
            strips.push(self.paint_strip(s, window, cx));
        }
        if let Some(s) = self.repo_sequences_strip() {
            strips.push(self.paint_strip(s, window, cx));
        }
        // The tags a remote deleted: after every banner above, as in the terminal UI.
        if let Some(s) = self.gone_tags_strip() {
            strips.push(self.paint_strip(s, window, cx));
        }
        // The font offer says nothing about the repository: it takes a row nothing else wants.
        if let Some(s) = cjk_font_strip() {
            strips.push(self.paint_strip(s, window, cx));
        }
        if strips.is_empty() {
            return log;
        }
        strips.truncate(SLOTS);
        let mut strips = strips.into_iter();
        let top = strips.next();
        let bottom = strips.next();
        v_flex()
            .size_full()
            .children(top)
            .child(div().flex_1().min_h_0().child(log))
            .children(bottom)
            .into_any_element()
    }

    fn paint_strip(&self, strip: Strip, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let (fill, hover) = (skin.banner_bg, skin.button_hover);
        let strip_id = strip.id;
        // What fits is decided from the row's real width, as the terminal UI does it from its columns: the
        // buttons that leave less than a text's minimum room are dropped from the left (the last one, Abort
        // or Drop, stays), then the first text that fits is drawn.
        let measure = |text: &str, size: gpui_kit::Pixels| -> f32 {
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: window.text_style().font(),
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
        let rem = window.rem_size();
        let (text_size, button_size) = (rem * 0.875, rem * 0.75);
        let (pad, gap) = (zpx(10.0).as_f32(), zpx(8.0).as_f32());
        let widths: Vec<f32> = strip
            .buttons
            .iter()
            .map(|b| measure(&b.label, button_size) + 2.0 * zpx(10.0).as_f32())
            .collect();
        let room = self.strip_room.get();
        let min_text = measure(&"n".repeat(MIN_TEXT_CELLS), text_size);
        let more_w = measure("\u{22EF}", button_size) + 2.0 * zpx(10.0).as_f32();
        let kept_width = |kept: &[bool]| -> f32 {
            widths
                .iter()
                .zip(kept)
                .filter(|(_, k)| **k)
                .map(|(w, _)| w + gap)
                .sum::<f32>()
        };
        let kept: Vec<bool> = if room <= 0.0 {
            vec![true; widths.len()]
        } else if strip.fold.len() == widths.len() && !widths.is_empty() {
            // The words keep up to half the row, at least the minimum: the buttons fold before the words are
            // cut shorter.
            let words = strip
                .texts
                .iter()
                .map(|t| measure(t, text_size))
                .fold(0.0_f32, f32::max);
            let keep = words.min(room / 2.0).max(min_text);
            let items: Vec<(f32, u8)> = widths
                .iter()
                .copied()
                .zip(strip.fold.iter().copied())
                .collect();
            super::view_bar::fit_bar(&items, room - 2.0 * pad - keep - gap, gap, more_w).kept
        } else {
            let mut first = 0;
            let from =
                |first: usize| -> Vec<bool> { (0..widths.len()).map(|i| i >= first).collect() };
            while first + 1 < widths.len() && kept_width(&from(first)) + min_text > room - 2.0 * pad
            {
                first += 1;
            }
            from(first)
        };
        let folded = kept.iter().any(|k| !k);
        let more_room = if folded && !strip.fold.is_empty() {
            more_w + gap
        } else {
            0.0
        };
        let text_room = room - 2.0 * pad - kept_width(&kept) - more_room;
        let chosen = if room > 0.0 {
            strip
                .texts
                .iter()
                .position(|t| measure(t, text_size) <= text_room)
                .unwrap_or(strip.texts.len().saturating_sub(1))
        } else {
            0
        };
        let text = strip.texts.get(chosen).cloned().unwrap_or_default();
        let more: Option<AnyElement>;
        let measured = self.strip_room.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |b, _, cx| {
                let w = b.size.width.as_f32();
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
        h_flex()
            .id(strip.id)
            .debug_selector(move || strip_id.to_string())
            .relative()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(10.0))
            .gap(zpx(8.0))
            .items_center()
            .bg(fill)
            .text_sm()
            .text_color(skin.warning)
            .child(probe)
            .child(
                div()
                    .id("strip-text")
                    .debug_selector(move || format!("{strip_id}-text-{chosen}"))
                    .when_some(strip.tip, |d, tip| {
                        d.tooltip(crate::util::path_label::owned_tip(tip))
                    })
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(text),
            )
            .children(
                {
                    let mut shown = Vec::new();
                    let mut hidden = Vec::new();
                    for (b, keep) in strip.buttons.into_iter().zip(kept) {
                        if keep {
                            shown.push(b);
                        } else {
                            hidden.push(b);
                        }
                    }
                    if strip.fold.is_empty() {
                        hidden.clear();
                    }
                    more = (!hidden.is_empty()).then(|| {
                        let rows: Vec<(String, bool, StuckOp)> = hidden
                            .into_iter()
                            .filter_map(|b| match b.act {
                                StripAct::Stuck(op) => Some((b.label, b.danger, op)),
                                _ => None,
                            })
                            .collect();
                        div()
                            .debug_selector(move || format!("{strip_id}-more"))
                            .id(gpui_kit::SharedString::from(format!("{strip_id}-more")))
                            .flex_none()
                            .px(zpx(10.0))
                            .h(zpx(22.0))
                            .flex()
                            .items_center()
                            .rounded(zpx(3.0))
                            .bg(skin.button)
                            .text_xs()
                            .cursor_pointer()
                            .text_color(skin.on_button)
                            .hover(move |d| d.bg(hover))
                            .child("\u{22EF}")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let at = window.mouse_position();
                                this.open_strip_overflow(rows.clone(), at, window, cx)
                            }))
                            .into_any_element()
                    });
                    shown
                }
                .into_iter()
                .map(|b| {
                    let act = b.act;
                    let id = b.id;
                    let rest = if b.danger {
                        skin.banner_danger_bg
                    } else {
                        skin.button
                    };
                    let disabled = b.disabled;
                    let button = div()
                        .debug_selector(move || id.to_string())
                        .id(id)
                        .flex_none()
                        .px(zpx(10.0))
                        .h(zpx(22.0))
                        .flex()
                        .items_center()
                        .rounded(zpx(3.0))
                        .bg(rest)
                        .text_xs()
                        .child(b.label);
                    // A disabled button is greyed and inert (the terminal UI's `disabled` strip button).
                    if disabled {
                        button.text_color(skin.muted)
                    } else {
                        button
                            .cursor_pointer()
                            .text_color(skin.on_button)
                            .hover(move |d| d.bg(hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.strip_click(act, window, cx)
                            }))
                    }
                }),
            )
            .children(more)
            .into_any_element()
    }

    /// The `...` of a folding strip was clicked: the buttons that did not fit, as a menu titled "More" (the
    /// terminal UI's overflow menu); a row runs what the folded button runs.
    fn open_strip_overflow(
        &mut self,
        rows: Vec<(String, bool, StuckOp)>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::commands::refs_ops::RefOp;
        use crate::ref_menu::Item;
        let items = rows
            .into_iter()
            .map(|(label, danger, op)| {
                if danger {
                    Item::danger(label, RefOp::Stuck(op))
                } else {
                    Item::act(label, RefOp::Stuck(op))
                }
            })
            .collect::<Vec<_>>();
        let title = gitpoulpi_i18n::msg::button_bar::MORE.get().to_string();
        self.show_menu(
            move |cx| {
                crate::ref_menu::RefMenu::new(items, at, cx)
                    .with_title(title)
                    .with_selectors("strip-more")
            },
            crate::ref_target::RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conflicts() -> ConflictPrediction {
        ConflictPrediction {
            status: PredictionStatus::Conflicts,
            ..Default::default()
        }
    }

    fn superseded() -> ConflictPrediction {
        ConflictPrediction {
            status: PredictionStatus::Superseded,
            ..Default::default()
        }
    }

    #[test]
    fn a_key_is_asked_once_while_its_request_is_in_flight() {
        let (mut badge, now) = (ConflictBadge::default(), Instant::now());
        assert!(badge.should_ask(7, now));
        assert!(!badge.should_ask(7, now), "in flight");
        badge.answered(7, Some(7), Ok(conflicts()), now);
        assert!(!badge.should_ask(7, now), "answered");
        assert!(badge.should_ask(8, now), "the branches moved");
    }

    /// A superseded request (another window asked) is asked again only after the wait, as in the terminal UI.
    #[test]
    fn a_superseded_request_is_asked_again_after_three_seconds() {
        let (mut badge, now) = (ConflictBadge::default(), Instant::now());
        assert!(badge.should_ask(7, now));
        badge.answered(7, Some(7), Ok(superseded()), now);
        assert!(!badge.should_ask(7, now), "waits");
        assert!(!badge.should_ask(7, now + Duration::from_secs(2)));
        assert!(badge.should_ask(7, now + RETRY_AFTER), "then retries");
    }

    #[test]
    fn a_failure_is_not_asked_again_for_the_same_key_and_a_stale_answer_is_dropped() {
        let (mut badge, now) = (ConflictBadge::default(), Instant::now());
        assert!(badge.should_ask(7, now));
        badge.answered(7, Some(7), Err(()), now);
        assert!(!badge.should_ask(7, now), "failed for this key");
        assert!(badge.should_ask(8, now));
        // The branches moved on while it was in flight: the answer to key 8 is for a question no longer asked.
        badge.answered(8, Some(9), Ok(conflicts()), now);
        assert!(badge.known.is_none());
    }

    #[test]
    fn forgetting_asks_again_even_after_an_answer_or_a_failure() {
        let (mut badge, now) = (ConflictBadge::default(), Instant::now());
        assert!(badge.should_ask(7, now));
        badge.answered(7, Some(7), Ok(conflicts()), now);
        badge.forget();
        assert!(badge.should_ask(7, now), "Settings changed: ask again");
        badge.answered(7, Some(7), Err(()), now);
        badge.forget();
        assert!(badge.should_ask(7, now));
    }
}
