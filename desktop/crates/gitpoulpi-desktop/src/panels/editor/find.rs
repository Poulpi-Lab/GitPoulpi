//! The editor's search bar and go-to-line field.

use gitpoulpi_i18n::msg::editor as msg;
use gpui_kit::component::input::InputEvent;
use gpui_kit::{AppContext as _, Context, Focusable as _, Window};

use super::{surface, EditorPanel, FindBar};
use gpui_kit::component::input::InputState;

impl EditorPanel {
    // -- find and go to line -----------------------------------------------------------------------

    /// Ctrl+F: opens the search bar over the editor, seeded with a one-line selection.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self
            .doc
            .selection()
            .map(|(a, b)| self.doc.text()[a..b].to_string())
            .filter(|s| !s.contains('\n') && !s.is_empty());
        if self.find.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(msg::FIND.get()));
            crate::hints::follow(&input, || msg::FIND.get().to_string(), cx);
            self._subs.push(cx.subscribe_in(
                &input,
                window,
                |this: &mut Self, input, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        let q = input.read(cx).value().to_string();
                        this.set_query(q, cx);
                    }
                    InputEvent::PressEnter { shift, .. } => this.find_step(!*shift, window, cx),
                    _ => {}
                },
            ));
            self.find = Some(FindBar {
                input,
                query: String::new(),
                matches: Vec::new(),
                current: None,
                version: u64::MAX,
            });
        }
        if let Some(f) = self.find.as_ref() {
            let input = f.input.clone();
            if let Some(seed) = seed {
                input.update(cx, |i, cx| i.set_value(seed, window, cx));
            }
            window.focus(&input.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.take().is_some() {
            self.surface.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub fn find_open(&self) -> bool {
        self.find.is_some()
    }

    /// The query changed: select its first match from the selection's start.
    pub fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        if let Some(f) = self.find.as_mut() {
            f.query = query.clone();
            f.version = u64::MAX;
        }
        self.refresh_matches();
        if let Some((a, b)) = (!query.is_empty())
            .then(|| {
                let from = self.doc.selection().map_or(self.doc.cursor(), |(a, _)| a);
                self.doc.find(&query, from, true)
            })
            .flatten()
        {
            self.doc.select_range(a, b);
            self.surface.follow = true;
            self.refresh_matches();
        }
        cx.notify();
    }

    pub(super) fn refresh_matches(&mut self) {
        let version = self.doc.version();
        let Some(f) = self.find.as_mut() else { return };
        if f.version != version {
            f.version = version;
            f.matches.clear();
            if !f.query.is_empty() {
                let hay = self.doc.text().to_ascii_lowercase();
                let needle = f.query.to_ascii_lowercase();
                f.matches = hay
                    .match_indices(&needle)
                    .take(5000)
                    .map(|(i, m)| i..i + m.len())
                    .collect();
            }
        }
        // Which match the selection starts on, whatever the cache: selecting a match does not change the
        // text, and the count must still say "1 of 5" (the terminal UI's rule: the selection's start).
        let sel = self.doc.selection();
        f.current = sel.and_then(|(a, _)| f.matches.iter().position(|r| r.start == a));
    }

    /// F3 / Enter: the next (or previous) match from the selection.
    pub fn find_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_none() {
            // F3 with the bar closed: the terminal UI opens it (seeded with a one-line selection, the match
            // Esc left selected) and steps at once.
            let seed = self
                .doc
                .selection()
                .map(|(a, b)| self.doc.text()[a..b].to_string())
                .filter(|s| !s.contains('\n') && !s.is_empty());
            self.open_find(window, cx);
            if let (Some(f), Some(seed)) = (self.find.as_mut(), seed) {
                f.query = seed;
                f.version = u64::MAX;
            }
        }
        let Some(f) = self.find.as_ref() else {
            return;
        };
        let query = f.query.clone();
        if query.is_empty() {
            return;
        }
        let from = match (self.doc.selection(), forward) {
            (Some((_, b)), true) => b,
            (Some((a, _)), false) => a,
            (None, _) => self.doc.cursor(),
        };
        match self.doc.find(&query, from, forward) {
            Some((a, b)) => {
                self.doc.select_range(a, b);
                self.surface.follow = true;
                if let Some(f) = self.find.as_mut() {
                    f.version = u64::MAX;
                }
                self.refresh_matches();
            }
            None => self.say(msg::no_match_for(&query), cx),
        }
        cx.notify();
    }

    /// Where the selected text occurs again on `line`, as document byte ranges: the terminal UI tints every
    /// occurrence of a one-line, non-blank selection (so a match Esc left selected keeps its others lit).
    pub fn occurrences_in(&self, line: usize) -> Vec<std::ops::Range<usize>> {
        let Some((a, b)) = self.doc.selection() else {
            return Vec::new();
        };
        let needle = &self.doc.text()[a.min(b)..a.max(b)];
        if needle.is_empty() || needle.contains('\n') || needle.trim().is_empty() {
            return Vec::new();
        }
        let start = self.doc.line_start(line);
        self.doc
            .line(line)
            .match_indices(needle)
            .map(|(i, m)| start + i..start + i + m.len())
            .collect()
    }

    /// The number of matches of the query and which one is selected (1-based).
    pub fn match_count(&self) -> (usize, Option<usize>) {
        self.find
            .as_ref()
            .map_or((0, None), |f| (f.matches.len(), f.current.map(|c| c + 1)))
    }

    /// Opens the go-to-line field.
    pub fn open_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(gitpoulpi_i18n::msg::desktop::GO_TO_LINE_PLACEHOLDER.get())
        });
        crate::hints::follow(
            &input,
            || {
                gitpoulpi_i18n::msg::desktop::GO_TO_LINE_PLACEHOLDER
                    .get()
                    .to_string()
            },
            cx,
        );
        self._subs.push(cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, input, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    let line = input.read(cx).value().trim().parse::<usize>().ok();
                    this.goto = None;
                    this.surface.focus.focus(window, cx);
                    match line {
                        Some(n) => surface::go_to_line(this, n, cx),
                        None => this.say(
                            gitpoulpi_i18n::msg::desktop::GO_TO_LINE_INVALID
                                .get()
                                .to_string(),
                            cx,
                        ),
                    }
                }
            },
        ));
        window.focus(&input.read(cx).focus_handle(cx), cx);
        self.goto = Some(input);
        cx.notify();
    }

    pub fn goto_open(&self) -> bool {
        self.goto.is_some()
    }

    pub fn close_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.goto.take().is_some() {
            self.surface.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Moves the caret to line `line` (1-based).
    pub fn go_to_line(&mut self, line: usize, cx: &mut Context<Self>) {
        surface::go_to_line(self, line, cx);
    }
}
