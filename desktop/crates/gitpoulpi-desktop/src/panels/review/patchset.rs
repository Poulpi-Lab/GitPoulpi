//! The patch sets of a Gerrit change: which one the review reads (`P`, `Review: Choose Patch Set...`, the
//! header's "Patch set" field) and which older one the diff starts from (`D`, `Review: Compare Patch Sets...`,
//! the "Compare" field). Each is a list hung under its field (the terminal UI's combobox): picking one reads the
//! request again at that patch set. Nothing is written to the host.
//!
//! The same rules as the terminal UI's `review_view/patchset.rs`: the newest is marked, the diff's old side
//! stays older than the new one, and Compare offers the target branch (the base) first.

use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_patchset::{
    compare_choices, parse_pick, patch_set_choices, pick_compare, pick_patch_set,
};
use gpui_kit::{Context, Window};

use super::ReviewView;
use crate::combo_popup::{ComboEvent, ComboPopup, ComboRow};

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
        patch_set_choices(&l.host.detail.patch_sets, self.shown_patch_set())
            .map(|c| {
                c.options
                    .into_iter()
                    .filter_map(|o| Some((parse_pick(&o.value)?, o.label)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What "Compare" offers: the base (`None`), then the patch sets older than the one shown.
    pub fn compare_options(&self) -> Vec<(Option<u32>, String)> {
        let sets = self
            .loaded
            .as_ref()
            .map(|l| l.host.detail.patch_sets.as_slice())
            .unwrap_or_default();
        compare_choices(sets, self.shown_patch_set(), self.target.compare_patch_set)
            .options
            .into_iter()
            .map(|o| (parse_pick(&o.value).filter(|n| *n != 0), o.label))
            .collect()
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

    /// The list of patch sets (the key, the palette row and the header's field), hung under the field with
    /// the one shown ticked, as the terminal UI's combobox.
    pub fn open_patch_sets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_patch_sets() {
            return self.say(msg::WHY_NO_PATCH_SETS.get(), cx);
        }
        let shown = self.shown_patch_set();
        let rows = self
            .patch_set_options()
            .into_iter()
            .map(|(n, label)| ComboRow::new(label, n.to_string(), Some(n) == shown))
            .collect();
        let field = self.patch_set_at.get();
        self.open_list(rows, field, false, window, cx);
    }

    /// The "compare with" list (the key, the palette row and the header's field), the base first.
    pub fn open_compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_patch_sets() {
            return self.say(msg::WHY_NO_PATCH_SETS.get(), cx);
        }
        let now = self.target.compare_patch_set;
        let rows = self
            .compare_options()
            .into_iter()
            .map(|(from, label)| {
                ComboRow::new(
                    label,
                    from.map_or(String::new(), |n| n.to_string()),
                    from == now,
                )
            })
            .collect();
        let field = self.compare_at.get();
        self.open_list(rows, field, true, window, cx);
    }

    fn open_list(
        &mut self,
        rows: Vec<ComboRow>,
        field: gpui_kit::Bounds<gpui_kit::Pixels>,
        compare: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::{AppContext as _, Focusable as _};
        self.close_patch_list(window, cx);
        let back_to = window.focused(cx);
        let prefix = if compare {
            "rv-compare"
        } else {
            "rv-patch-set"
        };
        let view = cx.new(|cx| ComboPopup::new(rows, field, prefix, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            move |this, _, ev: &ComboEvent, window, cx| {
                let ev = ev.clone();
                this.close_patch_list(window, cx);
                if let ComboEvent::Picked(value) = ev {
                    let n = value.parse::<u32>().ok();
                    match (compare, n) {
                        (true, from) => this.pick_compare(from, cx),
                        (false, Some(n)) => this.pick_patch_set(n, cx),
                        (false, None) => {}
                    }
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.patch_list = Some(crate::combo_popup::Open {
            view,
            target: compare,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn close_patch_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.patch_list.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// The patch set or Compare list while it is open.
    pub(super) fn patch_list_overlay(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        self.patch_list
            .as_ref()
            .map(|o| crate::combo_popup::overlay(&o.view, window, cx))
    }

    /// Reads the review again at patch set `number`.
    pub fn pick_patch_set(&mut self, number: u32, cx: &mut Context<Self>) {
        let shown = self.shown_patch_set();
        if let Some(text) = pick_patch_set(&mut self.target, shown, number) {
            self.say(text, cx);
            self.load();
            cx.notify();
        }
    }

    /// Reads the review again with the diff starting from patch set `from` (`None`: the target branch).
    pub fn pick_compare(&mut self, from: Option<u32>, cx: &mut Context<Self>) {
        if let Some(text) = pick_compare(&mut self.target, from) {
            self.say(text, cx);
            self.load();
            cx.notify();
        }
    }
}
