//! The Radar tab of the window: pinned right after the Home, closable like a repository tab (its cross, a
//! middle click, `Radar: Close tab`), and gone altogether while the build has no Radar or
//! `general.radar_enabled` is off. A tab closed by the user stays closed for the session across restarts
//! until the Radar is opened again (`Alt+R`, `Radar: Open`, a click on a Radar entry of a menu).

use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, Context, Entity, Window};

use super::model::Which;
use super::Shell;
use crate::commands::status;
use crate::panels::radar::{self, RadarEvent, RadarView};

impl Shell {
    /// Whether the tab bar shows the Radar tab.
    pub fn radar_tab_visible(&self) -> bool {
        radar::offered() && !self.radar_closed
    }

    /// The Radar view, once it was shown.
    pub fn radar(&self) -> Option<&Entity<RadarView>> {
        self.radar.as_ref().map(|r| &r.0)
    }

    /// Builds the view the first time the tab is shown.
    pub(super) fn ensure_radar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.radar.is_some() {
            return;
        }
        let session = self.session.clone();
        let dir = crate::prefs::PrefsStore::get(cx)
            .paths()
            .map(|p| p.config_dir().to_path_buf());
        let view = cx.new(|cx| RadarView::new(&session, dir, window, cx));
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &RadarEvent, window, cx| {
            this.on_radar_event(ev.clone(), window, cx)
        });
        self.radar = Some((view, sub));
    }

    /// `Alt+R`, `Radar: Open`, the tab: shows the Radar (reopening a closed tab).
    pub fn open_radar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !radar::offered() {
            return status::set(cx, msg::palette::WHY_RADAR_CLOSED.get());
        }
        if self.radar_closed {
            self.radar_closed = false;
            self.store.set_radar_closed(false);
        }
        self.activate(Which::Radar, window, cx);
    }

    /// The tab's cross, a middle click, `Radar: Close tab`: the view and its worker go, the tab stays
    /// closed for the session.
    pub fn close_radar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.radar_closed {
            return;
        }
        let was_active = self.active == Which::Radar;
        if let Some((view, _)) = self.radar.take() {
            view.update(cx, |v, cx| v.set_active(false, cx));
        }
        self.radar_closed = true;
        self.store.set_radar_closed(true);
        if was_active {
            self.activate(Which::Home, window, cx);
        }
        cx.notify();
    }

    /// Hands an action of the Radar to the tab of the repository enclosing `path`, when it is one.
    pub(crate) fn carry_to(
        &mut self,
        path: &std::path::Path,
        then: Option<gitpoulpi_link::radar::pending::Pending>,
        cx: &mut Context<Self>,
    ) {
        let Some(then) = then else { return };
        let Some(root) = crate::daemon::find_root(path) else {
            return;
        };
        if let Some(ws) = self.index_of(&root).and_then(|i| self.workspace_at(i)) {
            ws.update(cx, |w, cx| w.carry_radar(then, cx));
        }
    }

    fn on_radar_event(&mut self, ev: RadarEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            RadarEvent::OpenRepo(path) => self.open_path(&path, window, cx),
            RadarEvent::OpenRepoThen(path, then) => {
                self.open_path(&path, window, cx);
                self.carry_to(&path, Some(then), cx);
            }
            RadarEvent::Clone(url, integration, project) => {
                self.clone_dialog_radar(&url, &integration, &project, window, cx)
            }
            RadarEvent::CloneThen(url, then, integration, project, note) => {
                self.clone_dialog_then(&url, then, (&integration, &project, note), window, cx)
            }
            RadarEvent::Back => self.activate(Which::Home, window, cx),
            RadarEvent::CloseTab => self.close_radar(window, cx),
            RadarEvent::Say(text) => status::set(cx, text),
        }
    }
}
