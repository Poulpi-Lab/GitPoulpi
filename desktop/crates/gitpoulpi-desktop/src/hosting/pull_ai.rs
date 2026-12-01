//! The Create pull request form's "Generate title and description" button (the terminal UI's AI button on
//! the Title row, shown only while AI is on). It asks the AI job path for a title and description of the
//! branches the form holds, then fills Title and Description; a failure or a cancel is said in the form
//! and the fields stay. The window hands the answer over (`apply_ai`).

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_i18n::msg;
use gpui_kit::{App, Entity, Window};

use super::forms::{self, PullSeed};
use crate::form_dialog::{FormView, Values};

type Sink = Box<dyn Fn(Result<(String, String), String>, &mut Window, &mut App)>;

thread_local! {
    /// Who wants the next generated text: the open Create pull request form.
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Gives the form its button (only while AI is on).
pub fn attach(form: &Entity<FormView>, seed: &PullSeed, cx: &mut App) {
    if !crate::ai::enabled() {
        return;
    }
    set_button(form.downgrade(), seed.clone(), false, cx);
}

fn set_button(
    weak: gpui_kit::WeakEntity<FormView>,
    seed: PullSeed,
    generating: bool,
    cx: &mut App,
) {
    let Some(form) = weak.upgrade() else { return };
    let text = if generating {
        msg::pull_request::GENERATING.get()
    } else {
        msg::pull_request::GENERATE.get()
    };
    let label = format!("{} {text}", crate::ai::SPARK);
    let run: crate::form_dialog::ExtraRun = {
        let weak = weak.clone();
        Rc::new(move |window, cx| {
            if !generating {
                generate(&weak, &seed, window, cx)
            }
        })
    };
    form.update(cx, |f, cx| f.set_extra(label, run, cx));
}

/// The button: the form's own checks first (the title is the one thing the AI writes), then the request.
fn generate(
    weak: &gpui_kit::WeakEntity<FormView>,
    seed: &PullSeed,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(form) = weak.upgrade() else { return };
    let layout = forms::pull_layout(seed);
    let mut values: Values = form.read(cx).values(cx);
    if let Some(t) = values.texts.get_mut(layout.title) {
        *t = "-".into();
    }
    if let Err(why) = forms::pull_check(seed, &values) {
        form.update(cx, |f, cx| f.set_error(Some(why), cx));
        return;
    }
    let request = crate::ai::AiRequest::PullRequest {
        source: values.text(layout.from_branch).to_string(),
        target: values.text(layout.to_branch).to_string(),
    };
    set_button(weak.clone(), seed.clone(), true, cx);
    form.update(cx, |f, cx| f.set_error(None, cx));
    let (weak2, seed2) = (weak.clone(), seed.clone());
    SINK.with(|s| {
        *s.borrow_mut() = Some(Box::new(move |result, window, cx| {
            set_button(weak2.clone(), seed2.clone(), false, cx);
            let Some(form) = weak2.upgrade() else { return };
            match result {
                Ok((title, body)) => form.update(cx, |f, cx| {
                    f.set_text(layout.title, &title, window, cx);
                    f.set_text(layout.body, &body, window, cx);
                    f.set_error(None, cx);
                }),
                Err(why) => form.update(cx, |f, cx| {
                    f.set_error(Some(msg::window::ai_failed(&why)), cx)
                }),
            }
        }));
    });
    let started = crate::app::workspace_of(cx)
        .map(|ws| ws.update(cx, |ws, cx| ws.try_start_ai(request, window, cx)))
        .unwrap_or_else(|| Err(msg::input::COULD_NOT_START.get().to_string()));
    if let Err(why) = started {
        generated(Err(why), window, cx);
    }
}

/// The AI's answer (or why there is none), for the open form if it still is.
pub fn generated(result: Result<(String, String), String>, window: &mut Window, cx: &mut App) {
    let sink = SINK.with(|s| s.borrow_mut().take());
    if let Some(sink) = sink {
        sink(result, window, cx);
    }
}
