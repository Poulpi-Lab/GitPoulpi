//! Settings search, as the terminal UI has it (`preferences/search.rs`): typing in the box at the top of
//! the section list opens a popup of "label  .  page" results under it; Up and Down (or Tab and
//! Shift+Tab) choose, Enter or a double click jumps to the row (its page, its sub-tab, the row selected),
//! Esc or a click away closes it. A result found only in the help text says "(description)".

use gitpoulpi_app::settings::{search, Page};
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::{App, Context, Window};

use crate::prefs::PrefsStore;

use super::view::{SettingsView, SubTab, Vis, Zone};

/// Results shown at once; the list scrolls past them.
pub const VISIBLE_ROWS: usize = 10;

/// Where a result lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    /// A row: (page index, item index).
    Item(usize, usize),
    /// The Keybindings tab of the Keyboard & mouse page.
    Keybindings,
    /// The Radar block of the Integrations page.
    Radar,
}

/// One result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub page: Page,
    pub tab: SubTab,
    pub at: Where,
    pub label: String,
    /// The page's name as the popup shows it (`Git & encoding (this repo)` for a repository page).
    pub page_title: String,
    /// Only the help text matched.
    pub in_help: bool,
}

impl Hit {
    /// The right part of a result line: the page, tagged when only the description matched.
    pub fn tail(&self) -> String {
        if self.in_help {
            format!(
                "  \u{00B7}  {} {}",
                self.page_title,
                screen::DESCRIPTION_TAG.get()
            )
        } else {
            format!("  \u{00B7}  {}", self.page_title)
        }
    }
}

/// The open popup.
#[derive(Debug, Default)]
pub struct Popup {
    pub hits: Vec<Hit>,
    pub selected: usize,
}

/// One searchable row: what the popup shows and what is matched (the help, and the English twins of the
/// three texts, so the English words still find a row while the interface is in another language).
#[derive(Default)]
struct Entry {
    hit: Option<Hit>,
    help: String,
    label_en: String,
    page_en: String,
    help_en: String,
}

/// Every searchable row of `pages`, tabs included, the terminal UI's corpus (`search_entries_now`): every
/// row but a heading, a read-only text or a colour strip (a row greyed out for now is still found), the
/// Radar block's controls on the Integrations page, and the Keybindings tab by its name.
fn entries_of(view: &SettingsView, pages: &[super::model::PageModel]) -> Vec<Entry> {
    let mut out = Vec::new();
    for (p, m) in pages.iter().enumerate() {
        let page_title = if m.page.is_repo_scoped() {
            screen::page_this_repo(m.page.title())
        } else {
            m.page.title().to_string()
        };
        let entry = |at: Where, tab: SubTab, label: String, help: String| Entry {
            hit: Some(Hit {
                page: m.page,
                tab,
                at,
                label,
                page_title: page_title.clone(),
                in_help: false,
            }),
            help,
            ..Entry::default()
        };
        for (i, item) in m.items.iter().enumerate() {
            if !search::searchable(&item.row.control) {
                continue;
            }
            out.push(entry(
                Where::Item(p, i),
                view.tab_of_item(p, i),
                item.row.label.trim().to_string(),
                item.row.help.clone().unwrap_or_default(),
            ));
        }
        // The Radar block of a connected code host is a card of the Integrations page, not rows: its
        // controls are found by name and the jump opens the card.
        if m.page == Page::Integrations {
            for label in search::radar_labels() {
                out.push(entry(
                    Where::Radar,
                    SubTab::List,
                    label.to_string(),
                    String::new(),
                ));
            }
        }
        // The keybindings tab holds an editor, not rows: it is found by its own name.
        if m.page == Page::Keybindings {
            out.push(entry(
                Where::Keybindings,
                SubTab::List,
                m.page.list_tab_title(),
                String::new(),
            ));
        }
    }
    out
}

impl SettingsView {
    /// The open popup, if any.
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Every searchable row of every page, with the English texts beside the translated ones when the
    /// interface is not English (the pages built again in English, matched row for row).
    fn search_entries(&self, cx: &App) -> Vec<Entry> {
        let mut out = entries_of(self, &self.pages);
        if gitpoulpi_i18n::current() != gitpoulpi_i18n::Lang::En {
            let english = gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, || {
                let pages = super::model::pages_with(PrefsStore::get(cx), &self.extras);
                entries_of(self, &pages)
                    .into_iter()
                    .map(|e| {
                        let (label, page) = e
                            .hit
                            .map(|h| (h.label, h.page.title().to_string()))
                            .unwrap_or_default();
                        (label, page, e.help)
                    })
                    .collect::<Vec<_>>()
            });
            // The English git words are a row of Chinese, Japanese and Korean only: it has no English twin.
            let own = |e: &Entry| match e.hit.as_ref().map(|h| &h.at) {
                Some(Where::Item(p, i)) => {
                    self.item(*p, *i).and_then(|i| i.key.as_deref())
                        == Some("desktop.ui.git_terms_english")
                }
                _ => false,
            };
            let mut twins: Vec<&mut Entry> = out.iter_mut().filter(|e| !own(e)).collect();
            if english.len() == twins.len() {
                for (entry, (label, page, help)) in twins.iter_mut().zip(english) {
                    entry.label_en = label;
                    entry.page_en = page;
                    entry.help_en = help;
                }
            }
        }
        out
    }

    /// The matches of `query`, best first: every word has to occur in the label, the page's name or the
    /// help (each in the interface language or in English), the shared rule.
    pub fn search_hits(&self, query: &str, cx: &App) -> Vec<Hit> {
        let words = search::query_words(query);
        if words.is_empty() {
            return Vec::new();
        }
        let mut entries = self.search_entries(cx);
        let ranked = search::rank(
            &words,
            entries.iter().map(|e| {
                let hit = e.hit.as_ref();
                search::Texts {
                    label: hit.map_or("", |h| h.label.as_str()),
                    label_en: &e.label_en,
                    page: hit.map_or("", |h| h.page_title.as_str()),
                    page_en: &e.page_en,
                    help: &e.help,
                    help_en: &e.help_en,
                }
            }),
        );
        ranked
            .into_iter()
            .filter_map(|(at, tier)| {
                let mut hit = entries.get_mut(at)?.hit.take()?;
                hit.in_help = tier == 2;
                Some(hit)
            })
            .collect()
    }

    /// Opens the popup (an empty query lists nothing yet).
    pub(super) fn open_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup.is_none() {
            self.dropdown_cancel(cx);
            self.popup = Some(Popup::default());
        }
    }

    /// The results of the query as typed.
    pub(super) fn refresh_popup(&mut self, cx: &App) {
        let hits = self.search_hits(&self.query, cx);
        if let Some(popup) = self.popup.as_mut() {
            popup.hits = hits;
            popup.selected = 0;
        }
    }

    /// Closes the popup and clears the box.
    pub fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = None;
        self.clear_query(window, cx);
        cx.notify();
    }

    /// The selected result `delta` on (stops at the ends).
    pub fn popup_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(p) = self.popup.as_mut() {
            let last = p.hits.len().saturating_sub(1) as isize;
            p.selected = (p.selected as isize + delta).clamp(0, last) as usize;
            self.popup_scroll.scroll_to_item(p.selected);
            cx.notify();
        }
    }

    /// Puts the selection on result `at` (the pointer over it).
    pub fn popup_select(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(p) = self.popup.as_mut() {
            if at < p.hits.len() && p.selected != at {
                p.selected = at;
                cx.notify();
            }
        }
    }

    /// Jumps to the selected result.
    pub fn popup_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hit = self
            .popup
            .as_ref()
            .and_then(|p| p.hits.get(p.selected).cloned());
        if let Some(hit) = hit {
            self.jump_to(&hit, window, cx);
        }
    }

    /// Switches to the hit's page and tab and lands on its row, the keyboard on the settings.
    pub fn jump_to(&mut self, hit: &Hit, window: &mut Window, cx: &mut Context<Self>) {
        self.popup = None;
        self.clear_query(window, cx);
        if hit.at == Where::Radar {
            // The terminal UI's `show_radar_options`: the Radar block of the first connected code host
            // that has one, else the page.
            self.set_page(Page::Integrations, window, cx);
            let first = PrefsStore::get(cx)
                .common()
                .integrations
                .iter()
                .find(|i| i.user.is_some() && super::integrations::rows::has_lists(i.kind))
                .map(|i| i.id.clone());
            if let Some(id) = first {
                self.focus_profile(&id, true, window, cx);
            }
            self.focus.focus(window, cx);
            return cx.notify();
        }
        self.set_page(hit.page, window, cx);
        self.remember_tab(hit.page, hit.tab);
        self.persist_tabs(cx);
        self.zone = Zone::Rows;
        self.row_cursor = None;
        let want = match hit.at {
            Where::Item(p, i) => Vis::Item(p, i),
            Where::Keybindings => Vis::Binding(0),
            Where::Radar => return,
        };
        if let Some(ix) = self.visible().iter().position(|v| *v == want) {
            self.selected = ix;
            self.flash = Some(ix);
            self.scroll.scroll_to_item(ix);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }
}
