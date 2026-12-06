//! The toolbar's per-repository profile field (the terminal UI's `profile_bar`): which `[[profiles]]` entry
//! signs this repository's commits. Shown with two profiles or more (or when a workspace's default
//! applies), pinned at the toolbar's far end (the last place of a column); the buttons give way to it. A
//! click, or `Repository: Change Profile...`, opens its list under it (above it on a bottom toolbar).

use gitpoulpi_i18n::msg::profile_bar as pb;
use gitpoulpi_link::profile_choice::ProfileChoice;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::Workspace;
use crate::combo_popup::{self, ComboEvent, ComboPopup};
use crate::prefs::PrefsStore;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The widest the field gets, in terminal cells (the terminal UI's `MAX_FIELD`).
const MAX_FIELD_CELLS: f32 = 40.0;

impl Workspace {
    /// The field's model now: the settings' profiles, this repository's stored choice and the active
    /// workspace (read from disk once, then after every pick).
    pub(in crate::app) fn profile_choice(&self, cx: &gpui_kit::App) -> ProfileChoice {
        let config = PrefsStore::get(cx).common();
        let mut side = self.profile_side.borrow_mut();
        let side = side.get_or_insert_with(|| {
            crate::profile::read_side(&self.backend.repo_root(), self.backend.session())
        });
        crate::profile::choice(config, side)
    }

    /// The field's width for `choice`: its widest row, the padding and the arrow, at most 40 cells.
    pub(in crate::app) fn profile_field_width(
        &self,
        choice: &ProfileChoice,
        measure: &dyn Fn(&str) -> f32,
    ) -> f32 {
        let widest = choice
            .options()
            .iter()
            .map(|(label, _)| measure(label))
            .fold(0.0f32, f32::max);
        (widest + 2.0 * zpx(8.0).as_f32() + zpx(18.0).as_f32())
            .min(zpx(MAX_FIELD_CELLS * 9.0).as_f32())
    }

    /// The field as drawn in the toolbar: the profile in force and its arrow.
    pub(in crate::app) fn profile_field(
        &self,
        choice: &ProfileChoice,
        width: f32,
        vertical: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let open = self.profile_combo.is_some();
        let probe = self.profile_bounds.clone();
        let hover = skin.tb_bg_hover;
        h_flex()
            .id("tb-profile")
            .debug_selector(|| "tb-profile".to_string())
            .relative()
            .flex_none()
            .h(zpx(24.0))
            .when(vertical, |d| d.w_full())
            .when(!vertical, |d| d.w(gpui_kit::px(width)))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .rounded(zpx(3.0))
            .bg(skin.input_bg)
            .text_sm()
            .text_color(skin.text)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(
                gpui_kit::canvas(move |b, _, _| probe.set(b), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(
                gpui_kit::div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(choice.shown_label())),
            )
            .child(
                gpui_kit::div()
                    .flex_none()
                    .text_color(if open { skin.accent } else { skin.muted })
                    .child("\u{25BE}"),
            )
            .tooltip(crate::util::tip::text(pb::TOOLTIP.get()))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.profile_combo.is_some() {
                    return this.close_profile_combo(window, cx);
                }
                this.open_profile_combo(window, cx)
            }))
            .into_any_element()
    }

    /// `Repository: Change Profile...` and a click on the field: its list, on the repository's choice.
    pub fn open_profile_combo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choice = self.profile_choice(cx);
        if !choice.visible() {
            return self.say(pb::NOT_ENOUGH.get(), cx);
        }
        let rows = crate::profile::rows(&choice);
        // The field where it was drawn; one not drawn (a narrow bar) leaves the list at the toolbar's end.
        let mut field = self.profile_bounds.get();
        if field.size.width.as_f32() <= 0.0 {
            let bar = self.toolbar_bounds.get();
            field = gpui_kit::Bounds::new(
                gpui_kit::point(bar.right() - zpx(200.0), bar.origin.y),
                gpui_kit::size(zpx(200.0), bar.size.height),
            );
        }
        let back_to = window.focused(cx);
        let view = cx.new(|cx| ComboPopup::new(rows, field, "tb-profile", cx));
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &ComboEvent, window, cx| {
            let ev = ev.clone();
            this.close_profile_combo(window, cx);
            if let ComboEvent::Picked(id) = ev {
                let backend = this.backend.clone();
                *this.profile_side.borrow_mut() = None;
                window.defer(cx, move |window, cx| {
                    crate::profile::apply_pick(backend, id, window, cx)
                });
            }
        });
        let focus = view.read(cx).focus_handle(cx);
        self.profile_combo = Some(combo_popup::Open {
            view,
            target: (),
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    pub(in crate::app) fn close_profile_combo(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.profile_combo.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// The open list, for tests and the window.
    pub fn profile_combo(&self) -> Option<&gpui_kit::Entity<ComboPopup>> {
        self.profile_combo.as_ref().map(|o| &o.view)
    }

    pub(in crate::app) fn profile_overlay(
        &self,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> Option<AnyElement> {
        let open = self.profile_combo.as_ref()?;
        Some(combo_popup::overlay(&open.view, window, cx))
    }
}
