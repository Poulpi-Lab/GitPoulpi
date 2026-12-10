//! How long one step through the File History takes to show (Up / Down, a click on a row): from the step to
//! the first frame that paints what it shows, split into the wait for the read, the layout of the rows and
//! the paint. One `debug` line in the application log (`[log] level = "debug"`; the Activity Log's
//! Application tab), so a slow step can be measured on the machine that shows it, with real key presses.
//! The read part includes the History's debounce (`history_model::DEBOUNCE`, 40 ms) for a key press.

use std::time::Instant;

/// One step on its way to the screen.
#[derive(Debug, Clone)]
pub struct StepTimer {
    started: Instant,
    /// The read answered (the diff or the file came), and the rows were laid out.
    read: Option<Instant>,
    built: Option<Instant>,
    what: &'static str,
}

impl StepTimer {
    pub fn new(started: Instant, what: &'static str) -> Self {
        Self {
            started,
            read: None,
            built: None,
            what,
        }
    }

    pub fn read_now(&mut self) {
        self.read.get_or_insert_with(Instant::now);
    }

    pub fn built_now(&mut self) {
        self.read_now();
        self.built.get_or_insert_with(Instant::now);
    }

    pub fn is_built(&self) -> bool {
        self.built.is_some()
    }

    /// The frame that shows the step was painted: its line in the application log.
    pub fn painted(&self) {
        let now = Instant::now();
        let ms = |a: Instant, b: Instant| b.saturating_duration_since(a).as_millis();
        let read = self.read.unwrap_or(now);
        let built = self.built.unwrap_or(now);
        tracing::debug!(
            target: "desktop",
            "{} step - {} ms (read {} ms, layout {} ms, paint {} ms)",
            self.what,
            ms(self.started, now),
            ms(self.started, read),
            ms(read, built),
            ms(built, now),
        );
    }

    /// An element painted with the frame: it writes the step's line once that frame is painted.
    pub fn probe(self) -> impl gpui_kit::IntoElement {
        use gpui_kit::Styled as _;
        gpui_kit::canvas(|_, _, _| {}, move |_, _, _, _| self.painted())
            .absolute()
            .size_0()
    }
}
