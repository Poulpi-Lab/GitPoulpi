//! A Log out of sight gives its commits back (`app::tabs::warm`): the held list, its graph layout and
//! everything derived from them are dropped, the selected row's identity is kept, and [`LogPanel::thaw`]
//! reads the list again (as deep as it was) before the tab is shown. The selection, the scroll position,
//! the columns, the search and the marks stay where they were: only the data goes.

use gpui_kit::Context;

use super::data::{LogData, RowKey};
use super::LogPanel;

impl LogPanel {
    /// Drops the commits held, keeping what the rows were. `false` (nothing dropped) while something
    /// works on the rows: a load in flight, a menu, a popup or the inline name box open.
    pub fn cool(&mut self) -> bool {
        if self.cold.is_some() {
            return true;
        }
        if !self.loaded_once
            || self.reloading
            || self.menu.is_some()
            || self.ref_popup.is_some()
            || self.inline_name.is_some()
            || self.chooser.is_some()
            || self.author_popup.is_some()
        {
            return false;
        }
        let key = self.data.key_at(self.selected);
        self.cold = Some(key);
        self.data = LogData::default();
        self._page = None;
        self._layout = None;
        true
    }

    /// The commits were dropped ([`LogPanel::cool`]) and are not read again yet.
    pub fn is_cold(&self) -> bool {
        self.cold.is_some()
    }

    /// Reads the commits a [`LogPanel::cool`] dropped (the reload keeps the selection on its row).
    pub fn thaw(&mut self, cx: &mut Context<Self>) {
        if self.cold.is_some() && !self.reloading {
            self.load_started = std::time::Instant::now();
            self.reload(cx);
        }
    }

    /// The selected row's identity a reload landing on a cold Log goes back to (consumed).
    pub(super) fn take_cold_key(&mut self) -> Option<Option<RowKey>> {
        self.cold.take()
    }
}
