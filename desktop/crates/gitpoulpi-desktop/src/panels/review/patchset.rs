//! The patch sets of a Gerrit change: which one the review reads (`P`, `Review: Choose Patch Set...`, the
//! header's "Patch set" button) and which older one the diff starts from (`D`, `Review: Compare Patch Sets...`,
//! the "Compare" button). Each is a list of answers (the terminal UI's combobox): picking one reads the
//! request again at that patch set. Nothing is written to the host.
//!
//! The same rules as the terminal UI's `review_view/patchset.rs`: the newest is marked, the diff's old side
//! stays older than the new one, and Compare offers the target branch (the base) first.

use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::{Context, Window};

use super::ReviewView;
use crate::dialogs::{self, Choice, Spec};

impl ReviewView {
    /// The request has patch sets to choose from (Gerrit).
    pub fn has_patch_sets(&self) -> bool {
        self.loaded
            .as_ref()
            .is_some_and(|l| !l.host.detail.patch_sets.is_empty())
    }

    /// The patch set the review shows now.
    pub fn shown_patch_set(&self) -> Option<u32> {
        self.loaded.as_ref()?.host.detail.shown_patch_set
    }

    /// The older patch set the diff starts from (`None`: the target branch).
    pub fn compare_patch_set(&self) -> Option<u32> {
        self.target.compare_patch_set
    }

    /// The patch sets, newest first, with the words the list shows.
    pub fn patch_set_options(&self) -> Vec<(u32, String)> {
        let Some(l) = &self.loaded else {
            return Vec::new();
        };
        let sets = &l.host.detail.patch_sets;
        let latest = sets.iter().map(|p| p.number).max();
        sets.iter()
            .rev()
            .map(|p| {
                let n = u64::from(p.number);
                (
                    p.number,
                    if Some(p.number) == latest {
                        msg::patch_set_latest(n)
                    } else {
                        msg::patch_set_item(n)
                    },
                )
            })
            .collect()
    }

    /// What "Compare" offers: the base (`None`), then the patch sets older than the one shown.
    pub fn compare_options(&self) -> Vec<(Option<u32>, String)> {
        let shown = self.shown_patch_set();
        let mut out = vec![(None, msg::COMPARE_BASE.get().to_string())];
        if let Some(l) = &self.loaded {
            for p in l.host.detail.patch_sets.iter().rev() {
                if Some(p.number) < shown {
                    out.push((Some(p.number), msg::compare_item(u64::from(p.number))));
                }
            }
        }
        out
    }

    /// The button's words: the patch set shown, or the placeholder.
    pub fn patch_set_label(&self) -> String {
        match self.shown_patch_set() {
            Some(n) => self
                .patch_set_options()
                .into_iter()
                .find(|(k, _)| *k == n)
                .map(|(_, l)| l)
                .unwrap_or_else(|| msg::patch_set_item(u64::from(n))),
            None => msg::PATCH_SET_PLACEHOLDER.get().to_string(),
        }
    }

    /// The list of patch sets (the key and the palette row).
    pub fn open_patch_sets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_patch_sets() {
            return self.say(msg::WHY_NO_PATCH_SETS.get(), cx);
        }
        let options = self.patch_set_options();
        let numbers: Vec<u32> = options.iter().map(|(n, _)| *n).collect();
        self.ask(
            msg::PATCH_SET_PLACEHOLDER.get(),
            options.into_iter().map(|(_, l)| l).collect(),
            window,
            cx,
            move |this, ix, cx| {
                if let Some(n) = numbers.get(ix) {
                    this.pick_patch_set(*n, cx);
                }
            },
        );
    }

    /// The "compare with" list (the key and the palette row).
    pub fn open_compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_patch_sets() {
            return self.say(msg::WHY_NO_PATCH_SETS.get(), cx);
        }
        let options = self.compare_options();
        let froms: Vec<Option<u32>> = options.iter().map(|(f, _)| *f).collect();
        self.ask(
            msg::COMPARE_PLACEHOLDER.get(),
            options.into_iter().map(|(_, l)| l).collect(),
            window,
            cx,
            move |this, ix, cx| {
                if let Some(from) = froms.get(ix) {
                    this.pick_compare(*from, cx);
                }
            },
        );
    }

    fn ask(
        &mut self,
        title: &str,
        labels: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        picked: impl FnOnce(&mut Self, usize, &mut Context<Self>) + 'static,
    ) {
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: title.to_string(),
                lines: Vec::new(),
                choices: labels.into_iter().map(Choice::new).collect(),
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                let _ = me.update(cx, |this, cx| picked(this, ix, cx));
            },
            || {},
        );
    }

    /// Reads the review again at patch set `number`.
    pub fn pick_patch_set(&mut self, number: u32, cx: &mut Context<Self>) {
        if self.shown_patch_set() == Some(number) {
            return;
        }
        self.target.patch_set = Some(number);
        // The old side must stay older than the new one.
        if self.target.compare_patch_set.is_some_and(|k| k >= number) {
            self.target.compare_patch_set = None;
        }
        self.say(msg::loading_patch_set(u64::from(number)), cx);
        self.load();
        cx.notify();
    }

    /// Reads the review again with the diff starting from patch set `from` (`None`: the target branch).
    pub fn pick_compare(&mut self, from: Option<u32>, cx: &mut Context<Self>) {
        if self.target.compare_patch_set == from {
            return;
        }
        self.target.compare_patch_set = from;
        self.say(
            match from {
                Some(k) => msg::loading_compare(u64::from(k)),
                None => msg::REFRESHING.get().to_string(),
            },
            cx,
        );
        self.load();
        cx.notify();
    }
}
