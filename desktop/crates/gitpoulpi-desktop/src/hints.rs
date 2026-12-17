//! Text-field hints that follow the interface language. A field's placeholder is a string the toolkit keeps,
//! so a language switch left every open field with its old hint; a field made with [`input`] or
//! [`textarea`] (or registered with [`follow`] / [`follow_area`]) gets its hint again from the catalog
//! whenever the language or the git vocabulary changes ([`refresh`], called by the settings store).

use std::rc::Rc;

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{App, AppContext as _, Context, Entity, Global, WeakEntity, Window};

/// What a hint is: read from the catalog each time, so it is in the language in force.
pub type HintFn = Rc<dyn Fn() -> String>;

enum Field {
    Line(WeakEntity<InputState>),
    Area(WeakEntity<TextareaState>),
}

#[derive(Default)]
struct Hints(Vec<(Field, HintFn)>);
impl Global for Hints {}

fn register(cx: &mut App, field: Field, text: HintFn) {
    if !cx.has_global::<Hints>() {
        cx.set_global(Hints::default());
    }
    cx.global_mut::<Hints>().0.push((field, text));
}

/// A one-line field whose hint is `text()` in the language in force, now and after every switch.
pub fn input<T: 'static>(
    text: impl Fn() -> String + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Entity<InputState> {
    let first = text();
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(first));
    follow(&input, text, cx);
    input
}

/// Registers an existing one-line field: its hint follows the language.
pub fn follow(input: &Entity<InputState>, text: impl Fn() -> String + 'static, cx: &mut App) {
    register(cx, Field::Line(input.downgrade()), Rc::new(text));
}

/// Registers an existing text area: its hint follows the language.
pub fn follow_area(
    area: &Entity<TextareaState>,
    text: impl Fn() -> String + 'static,
    cx: &mut App,
) {
    register(cx, Field::Area(area.downgrade()), Rc::new(text));
}

/// Puts every registered field's hint in the language in force, and forgets the fields that are gone.
/// Deferred: it may be called inside a window's own update (a Settings click), and the hints are set
/// through the window.
pub fn refresh(cx: &mut App) {
    cx.defer(|cx| {
        let Some(hints) = cx.try_global::<Hints>() else {
            return;
        };
        let live: Vec<(Field, HintFn)> = hints
            .0
            .iter()
            .filter_map(|(f, t)| match f {
                Field::Line(w) => w.upgrade().map(|e| (Field::Line(e.downgrade()), t.clone())),
                Field::Area(w) => w.upgrade().map(|e| (Field::Area(e.downgrade()), t.clone())),
            })
            .collect();
        let Some(window) = cx.windows().first().copied() else {
            cx.set_global(Hints(live));
            return;
        };
        let _ = window.update(cx, |_, window, cx| {
            for (field, text) in &live {
                match field {
                    Field::Line(w) => {
                        if let Some(e) = w.upgrade() {
                            e.update(cx, |i, cx| i.set_placeholder(text(), window, cx));
                        }
                    }
                    Field::Area(w) => {
                        if let Some(e) = w.upgrade() {
                            e.update(cx, |i, cx| i.set_placeholder(text(), window, cx));
                        }
                    }
                }
            }
        });
        cx.set_global(Hints(live));
    });
}
