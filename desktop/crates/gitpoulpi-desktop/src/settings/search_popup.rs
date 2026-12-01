//! Settings search, as the terminal UI has it (`preferences/search.rs`): typing in the box at the top of
//! the section list opens a popup of "label  .  page" results under it; Up and Down (or Tab and
//! Shift+Tab) choose, Enter or a double click jumps to the row (its page, its sub-tab, the row selected),
//! Esc or a click away closes it. A result found only in the help text says "(description)".

use gitpoulpi_app::settings::{search, Control, Page};
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::{Context, Window};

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

struct Entry {
    hit: Hit,
    help: String,
}

impl SettingsView {
    /// The open popup, if any.
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Every searchable row of every page, tabs included.
    fn search_entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        for (p, m) in self.pages.iter().enumerate() {
            let page_title = if m.page.is_repo_scoped() {
                screen::page_this_repo(m.page.title())
            } else {
                m.page.title().to_string()
            };
            for (i, item) in m.items.iter().enumerate() {
                if matches!(
                    item.row.control,
                    Control::Heading | Control::Info(_) | Control::Swatches(_)
                ) || !item.selectable()
                {
                    continue;
                }
                out.push(Entry {
                    hit: Hit {
                        page: m.page,
                        tab: self.tab_of_item(p, i),
                        at: Where::Item(p, i),
                        label: item.row.label.trim().to_string(),
                        page_title: page_title.clone(),
                        in_help: false,
                    },
                    help: item.row.help.clone().unwrap_or_default(),
                });
            }
            // The keybindings tab holds an editor, not rows: it is found by its own name.
            if m.page == Page::Keybindings {
                out.push(Entry {
                    hit: Hit {
                        page: m.page,
                        tab: SubTab::List,
                        at: Where::Keybindings,
                        label: m.page.list_tab_title(),
                        page_title: page_title.clone(),
                        in_help: false,
                    },
                    help: String::new(),
                });
            }
        }
        out
    }

    /// The matches of `query`, best first: every word has to occur in the label, the page's name or the
    /// help (each in the interface language or in English).
    pub fn search_hits(&self, query: &str) -> Vec<Hit> {
        let words = search::query_words(query);
        if words.is_empty() {
            return Vec::new();
        }
        let english =
            |f: &dyn Fn() -> String| gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, f);
        let mut scored: Vec<(u8, usize, Hit)> = Vec::new();
        for (order, entry) in self.search_entries().into_iter().enumerate() {
            let page_en = english(&|| entry.hit.page.title().to_string());
            let label_en = english(&|| entry.hit.label.clone());
            let Some(tier) = search::tier(
                &words,
                search::Texts {
                    label: &entry.hit.label,
                    label_en: &label_en,
                    page: &entry.hit.page_title,
                    page_en: &page_en,
                    help: &entry.help,
                    help_en: &entry.help,
                },
            ) else {
                continue;
            };
            let mut hit = entry.hit;
            hit.in_help = tier == 2;
            scored.push((tier, order, hit));
        }
        scored.sort_by_key(|(tier, order, _)| (*tier, *order));
        scored.into_iter().map(|(_, _, h)| h).collect()
    }

    /// Opens the popup (an empty query lists nothing yet).
    pub(super) fn open_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup.is_none() {
            self.dropdown_cancel(cx);
            self.popup = Some(Popup::default());
        }
    }

    /// The results of the query as typed.
    pub(super) fn refresh_popup(&mut self) {
        let hits = self.search_hits(&self.query);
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
        self.set_page(hit.page, window, cx);
        self.remember_tab(hit.page, hit.tab);
        self.persist_tabs(cx);
        self.zone = Zone::Rows;
        self.row_cursor = None;
        let want = match hit.at {
            Where::Item(p, i) => Vis::Item(p, i),
            Where::Keybindings => Vis::Binding(0),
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
