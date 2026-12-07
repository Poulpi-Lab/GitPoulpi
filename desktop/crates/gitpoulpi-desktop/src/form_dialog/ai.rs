//! "Write with AI" in the description of a form (the New issue and Create pull request forms), behind the `ai`
//! feature: the panel under the fields (`crate::ai::write`), a button beside Cancel and `Alt+E`. The draft
//! fills the description in one undo step; nothing is created until the form's own submit.

#[cfg(feature = "ai")]
pub use on::{escape, FormAi, SourceFor};

/// A build without AI has no panel to give Escape to.
#[cfg(not(feature = "ai"))]
pub fn escape(_: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> bool {
    false
}

#[cfg(feature = "ai")]
mod on {
    use std::rc::Rc;

    use gitpoulpi_i18n::msg;
    use gitpoulpi_link::md_ai::{AiContextSource, AiScope};
    use gpui_kit::{
        AnyElement, App, Context, Entity, Focusable as _, IntoElement as _,
        StatefulInteractiveElement as _, Subscription, Window,
    };

    use crate::ai::write::{WriteAi, WriteEvent};
    use crate::form_dialog::{FormView, Slot, Values};
    use crate::theme::Skin;
    use crate::zoom::zpx;
    use gpui_kit::Styled as _;

    /// What the helper is told when a draft is asked for: from what the fields hold now.
    pub type SourceFor = Rc<dyn Fn(&Values) -> Result<Box<dyn AiContextSource>, String>>;

    /// What a form gives its description: where it is, and what the text is about.
    pub struct FormAi {
        pub scope: AiScope,
        /// The index of the field the helper writes into (a multi-line one).
        pub field: usize,
        pub reads_repository: bool,
        pub source: SourceFor,
        panel: Option<(Entity<WriteAi>, Subscription)>,
    }

    impl FormAi {
        pub fn new(
            scope: AiScope,
            field: usize,
            reads_repository: bool,
            source: SourceFor,
        ) -> Self {
            Self {
                scope,
                field,
                reads_repository,
                source,
                panel: None,
            }
        }
    }

    /// Escape while the keyboard is in the open form's panel: stops a run, else closes the panel, and the
    /// form stays open (the dialog's own Escape must not take it). False when the keyboard is elsewhere.
    pub fn escape(window: &mut Window, cx: &mut App) -> bool {
        let Some(form) = crate::form_dialog::current(cx) else {
            return false;
        };
        let Some(panel) = form.read(cx).write_panel().cloned() else {
            return false;
        };
        if !panel.read(cx).has_focus(window, cx) {
            return false;
        }
        panel.update(cx, |p, cx| p.escape(window, cx));
        true
    }

    impl FormView {
        /// Gives the description its "Write with AI" help.
        pub fn set_write_ai(&mut self, ai: FormAi, cx: &mut Context<Self>) {
            self.write = Some(ai);
            cx.notify();
        }

        /// The panel (tests).
        pub fn write_panel(&self) -> Option<&Entity<WriteAi>> {
            self.write.as_ref()?.panel.as_ref().map(|(p, _)| p)
        }

        fn ensure_write(
            &mut self,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> Option<Entity<WriteAi>> {
            if !crate::ai::enabled() {
                return None;
            }
            let (field, scope, reads_repository, source) = {
                let ai = self.write.as_ref()?;
                if let Some((panel, _)) = &ai.panel {
                    return Some(panel.clone());
                }
                (
                    ai.field,
                    ai.scope.clone(),
                    ai.reads_repository,
                    ai.source.clone(),
                )
            };
            let Some(Slot::Area(area)) = self.inputs.get(field) else {
                return None;
            };
            let area = area.clone();
            let text_focus = area.read(cx).focus_handle(cx);
            let me = cx.entity().downgrade();
            let source_of: crate::ai::write::SourceOf = Rc::new(move |cx: &App| {
                let form = me
                    .upgrade()
                    .ok_or_else(|| msg::item_view::WHY_NO_VIEW.get().to_string())?;
                let values = form.read(cx).values(cx);
                source(&values)
            });
            let text_area = area.clone();
            let text_of: Rc<dyn Fn(&App) -> String> =
                Rc::new(move |cx: &App| text_area.read(cx).value().to_string());
            let (panel, sub) = crate::ai::attach::attach(
                scope,
                source_of,
                reads_repository,
                text_of,
                text_focus,
                window,
                cx,
                move |this: &mut Self, ev, window, cx| match ev {
                    WriteEvent::Drafted(draft) => {
                        area.update(cx, |a, cx| a.replace_all(draft.clone(), window, cx));
                        cx.notify();
                    }
                    WriteEvent::Closed => cx.notify(),
                    WriteEvent::Say(text) => {
                        this.error = Some(text.clone());
                        cx.notify();
                    }
                },
            );
            if let Some(ai) = self.write.as_mut() {
                ai.panel = Some((panel.clone(), sub));
            }
            Some(panel)
        }

        /// `Alt+E`, or the button: opens or closes the panel.
        pub fn toggle_write_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            let Some(panel) = self.ensure_write(window, cx) else {
                return;
            };
            panel.update(cx, |p, cx| p.toggle(window, cx));
            cx.notify();
        }

        /// The form has the help and AI is on.
        pub fn has_write_ai(&self) -> bool {
            self.write.is_some() && crate::ai::enabled()
        }

        pub(in crate::form_dialog) fn write_panel_element(&self) -> Option<AnyElement> {
            let (panel, _) = self.write.as_ref()?.panel.as_ref()?;
            Some(panel.clone().into_any_element())
        }

        pub(in crate::form_dialog) fn write_button(
            &self,
            skin: &Skin,
            cx: &mut Context<Self>,
        ) -> Option<AnyElement> {
            if !self.has_write_ai() {
                return None;
            }
            let open = self
                .write_panel()
                .is_some_and(|p: &Entity<WriteAi>| p.read(cx).is_open());
            let label = format!(
                "{}{} {}",
                if open { "\u{25CF} " } else { "" },
                crate::agent_view::SPARK,
                msg::md_editor::AI_BUTTON.get()
            );
            Some(
                crate::form_dialog::styled_button(
                    "form-write-ai",
                    label,
                    false,
                    false,
                    false,
                    skin,
                )
                .h(zpx(24.0))
                .px(zpx(8.0))
                .text_xs()
                .on_click(cx.listener(|this, _, window, cx| this.toggle_write_ai(window, cx)))
                .into_any_element(),
            )
        }

        /// A form is closing or its field changed away: a run stops with the panel.
        pub(in crate::form_dialog) fn dismiss_write(&mut self, cx: &mut Context<Self>) {
            if let Some((panel, _)) = self.write.as_ref().and_then(|a| a.panel.as_ref()) {
                panel.update(cx, |p, cx| p.dismiss(cx));
            }
        }
    }
}

#[cfg(not(feature = "ai"))]
mod off {
    use crate::form_dialog::FormView;
    use crate::theme::Skin;

    impl FormView {
        pub(in crate::form_dialog) fn write_panel_element(&self) -> Option<gpui_kit::AnyElement> {
            None
        }

        pub(in crate::form_dialog) fn write_button(
            &self,
            _: &Skin,
            _: &mut gpui_kit::Context<Self>,
        ) -> Option<gpui_kit::AnyElement> {
            None
        }

        pub(in crate::form_dialog) fn dismiss_write(&mut self, _: &mut gpui_kit::Context<Self>) {}

        pub fn toggle_write_ai(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut gpui_kit::Context<Self>,
        ) {
        }
    }
}
