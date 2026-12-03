//! The two text fields of a commit message: a one-line summary with its character counter and a
//! description of several lines. The reword and amend popup and the interactive rebase's Reword row use the
//! same pair, so a message is edited the same way everywhere (the terminal UI embeds one form in the other).

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::FrameFill as _;
use crate::zoom::zpx;
use gitpoulpi_app::reword::split_message;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::v_flex;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _,
    Subscription, Window,
};

use crate::theme::Skin;

pub struct MessageFields {
    pub summary: Entity<InputState>,
    pub description: Entity<TextareaState>,
}

/// What a field reports to its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldNews {
    /// Something was typed.
    Changed,
    /// Enter in the summary: the keyboard goes on to the description.
    SummaryEnter,
    /// Ctrl+Enter in the description: apply.
    Apply,
}

impl MessageFields {
    /// Both fields on `message`, the summary first. `on_news` is told what happened in them.
    pub fn new<V: 'static>(
        message: &str,
        window: &mut Window,
        cx: &mut Context<V>,
        on_news: impl Fn(&mut V, FieldNews, &mut Window, &mut Context<V>) + Clone + 'static,
    ) -> (Self, Vec<Subscription>) {
        let (summary_text, description_text) = split_message(message);
        let summary = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            s.set_value(summary_text, window, cx);
            s
        });
        let description = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx).auto_grow(4, 10);
            s.set_value(description_text, window, cx);
            s
        });
        let news = on_news.clone();
        let mut subs = vec![cx.subscribe_in(
            &summary,
            window,
            move |this: &mut V, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => news(this, FieldNews::Changed, window, cx),
                InputEvent::PressEnter { .. } => news(this, FieldNews::SummaryEnter, window, cx),
                _ => {}
            },
        )];
        subs.push(cx.subscribe_in(
            &description,
            window,
            move |this: &mut V, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => on_news(this, FieldNews::Changed, window, cx),
                InputEvent::PressEnter {
                    secondary: true, ..
                } => on_news(this, FieldNews::Apply, window, cx),
                _ => {}
            },
        ));
        (
            Self {
                summary,
                description,
            },
            subs,
        )
    }

    /// The edited message: the summary, then (when there is one) a blank line and the description.
    pub fn text(&self, cx: &App) -> String {
        let summary = self.summary.read(cx).value().to_string();
        let description = self.description.read(cx).value().to_string();
        let summary = summary.trim_end();
        let description = description.trim_matches('\n').trim_end();
        if description.trim().is_empty() {
            summary.to_string()
        } else {
            format!("{summary}\n\n{description}")
        }
    }

    /// Replaces both fields with `message`.
    pub fn set(&self, message: &str, window: &mut Window, cx: &mut App) {
        let (summary, description) = split_message(message);
        self.summary
            .update(cx, |s, cx| s.set_value(summary, window, cx));
        self.description
            .update(cx, |s, cx| s.set_value(description, window, cx));
    }

    pub fn focus_summary(&self, window: &mut Window, cx: &mut App) {
        let handle = self.summary.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    pub fn focus_description(&self, window: &mut Window, cx: &mut App) {
        let handle = self.description.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.summary.read(cx).focus_handle(cx)
    }

    /// The two fields with their labels and the counter.
    pub fn render(
        &self,
        summary_label: String,
        description_label: String,
        cx: &App,
    ) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        // The terminal UI's counter: the characters left of the 72, red past it, amber with few left.
        let remaining = crate::daemon::staging::summary_remaining(
            self.summary.read(cx).value().chars().count(),
        );
        let counter_color = match crate::panels::right::counter_tone(remaining) {
            crate::panels::right::CounterTone::Danger => skin.danger,
            crate::panels::right::CounterTone::Warning => skin.warning,
            crate::panels::right::CounterTone::Muted => skin.muted,
        };
        // In a dialog the user sized, the description takes the room (the terminal's body follows the rect).
        v_flex()
            .fills_frame()
            .gap_2()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        gpui_kit::component::h_flex()
                            .justify_between()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(summary_label))
                            .child(
                                div()
                                    .id("message-counter")
                                    .debug_selector(move || format!("message-counter-{remaining}"))
                                    .text_color(counter_color)
                                    .child(remaining.to_string()),
                            ),
                    )
                    .child(div().child(Input::new(&self.summary)).nav_spot()),
            )
            .child(
                v_flex()
                    .fills_frame()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(description_label)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "message-description".into())
                            .frame_body(zpx(110.0))
                            .flex()
                            .flex_col()
                            .child(Textarea::new(&self.description).h(gpui_kit::relative(1.0)))
                            .nav_spot(),
                    ),
            )
    }
}
