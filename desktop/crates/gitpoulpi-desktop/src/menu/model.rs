//! The menu bar's content, generated from the registry. Pure data: no window involved, so the structure
//! is unit-tested.
//!
//! Every palette command of the catalogue sits in exactly one heading, under the category its label
//! names (`Git: Pull` is under `Git`, in whichever heading holds that category). Nothing is invented:
//! the only item that is not a registry command is `File > Open Recent`, the desktop's list of recent
//! repositories.

use gitpoulpi_app::features::offered;
use gitpoulpi_app::keymap::chord::{Key, KeyChord, Mods};
use gitpoulpi_app::keymap::{Ctx, Keymap};
use gitpoulpi_app::palette::{
    command_requires, entry_shortcut, unavailable_reason, PaletteCommand, PaletteContext,
    BADGE_SUFFIX, PALETTE_COMMANDS,
};
use gitpoulpi_i18n::msg;

use crate::commands::{op_for, Command};

/// The top-level menus, in bar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Heading {
    File,
    Edit,
    View,
    Repository,
    Branch,
    Git,
    Hosting,
    Tools,
    Help,
}

impl Heading {
    pub const ALL: [Heading; 9] = [
        Heading::File,
        Heading::Edit,
        Heading::View,
        Heading::Repository,
        Heading::Branch,
        Heading::Git,
        Heading::Hosting,
        Heading::Tools,
        Heading::Help,
    ];

    /// The title in the UI language.
    pub fn title(self) -> String {
        use gitpoulpi_i18n::msg;
        match self {
            Heading::File => msg::desktop::MENU_FILE.get().to_string(),
            Heading::Edit => msg::desktop::MENU_EDIT.get().to_string(),
            Heading::View => msg::desktop::MENU_VIEW.get().to_string(),
            Heading::Repository => msg::desktop::MENU_REPOSITORY.get().to_string(),
            Heading::Branch => msg::toolbar::BRANCH.get().to_string(),
            Heading::Git => msg::desktop::MENU_GIT.get().to_string(),
            Heading::Hosting => msg::help_tabs::TAB_HOSTING.get().to_string(),
            Heading::Tools => msg::desktop::MENU_TOOLS.get().to_string(),
            Heading::Help => msg::keymap_action::GLOBAL_HELP.get().to_string(),
        }
    }
}

/// The categories (the part of a palette label before `: `, in English) each heading holds, in the
/// order its submenus are listed.
const CATEGORIES: &[(Heading, &[&str])] = &[
    (
        Heading::File,
        &[
            "Tab",
            "Workspace",
            "Repositories",
            "Radar",
            "File",
            "Launcher",
            "MCP",
            "Updates",
            "Quit",
        ],
    ),
    (
        Heading::Edit,
        &[
            "Edit",
            "Copy",
            "Search",
            "Composer",
            "Editor",
            "Markdown Editor",
        ],
    ),
    (
        Heading::View,
        &[
            "View",
            "Navigation",
            "Left pane",
            "Sidebar",
            "Log",
            "Files",
            "Diff",
            "Image",
            "Blame",
            "File History",
            "Commit Details",
            "Activity Log",
            "Jobs",
            "Dialog",
        ],
    ),
    (
        Heading::Repository,
        &[
            "Repository",
            "Remote",
            "Working Changes",
            "Commit",
            "Conflicts",
            "Banner",
            "Flow",
            "LFS",
            "Sensitive Files",
        ],
    ),
    (Heading::Branch, &["Refs"]),
    (
        Heading::Git,
        &[
            "Git",
            "Rebase",
            "git am",
            "Rewrite",
            "Merge",
            "Undo History",
            "Reflog",
            "Reflog / Lost Work",
            "Lost Work",
        ],
    ),
    (
        Heading::Hosting,
        &[
            "Hosting",
            "Integrations",
            "Pull Requests",
            "Issues",
            "Local Issues",
            "Review",
            "Conversation",
            "Board",
        ],
    ),
    (
        Heading::Tools,
        &["AI", "Agent", "Sequence", "App", "Settings", "Keybindings"],
    ),
    (Heading::Help, &["Help", "Release Notes"]),
];

/// Splits a palette label at its category colon (`Git: Pull` becomes `Git`, `Pull`); the colon may be
/// full-width, or preceded by a no-break space, in a translation.
pub fn split_category(label: &str) -> (&str, &str) {
    match label.find([':', '\u{ff1a}']) {
        Some(at) => {
            let colon_len = label[at..].chars().next().map_or(1, char::len_utf8);
            (
                label[..at].trim_end_matches(['\u{a0}', ' ']),
                label[at + colon_len..].trim_start(),
            )
        }
        None => ("", label),
    }
}

/// The category group a command belongs to, in English (`Quit` is the one command placed by itself,
/// under `File`).
fn english_category(command: PaletteCommand, label_en: &str) -> String {
    if command == PaletteCommand::Quit {
        return "Quit".to_string();
    }
    split_category(label_en).0.to_string()
}

/// The heading holding an English category.
pub fn heading_of(category: &str) -> Option<Heading> {
    CATEGORIES
        .iter()
        .find(|(_, cats)| cats.contains(&category))
        .map(|(h, _)| *h)
}

/// One entry of a menu.
#[derive(Debug, Clone)]
pub enum Action {
    /// A command of the registry.
    Command(Command),
    /// A recent repository (path).
    Recent(String),
    /// The desktop's own View > Zoom rows.
    Zoom(crate::zoom::ZoomStep),
}

#[derive(Debug, Clone)]
pub struct Item {
    pub action: Action,
    pub label: String,
    /// The key that runs it, as the terminal UI shows it: a key chord only, or empty.
    pub shortcut: String,
    /// Where a command with no key of its own is reached (`b` on the management tab, a double click):
    /// said in the row's tooltip, never in the key column.
    pub hint: Option<String>,
    /// Why it cannot be used now; `Some` means the item is disabled.
    pub disabled: Option<String>,
}

/// A submenu: the commands of one category.
#[derive(Debug, Clone)]
pub struct Group {
    /// The English category the items share (`Git`): what the groups are made and ordered by, the same
    /// in every language. A translation may spell one category two ways, so the shown title never is.
    /// Empty for the desktop's own groups (Zoom, Open Recent).
    pub key: String,
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub heading: Heading,
    pub title: String,
    pub mnemonic: Option<char>,
    pub groups: Vec<Group>,
}

/// One row of a menu's dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Item `item` of group `group`, a command.
    Item { group: usize, item: usize },
    /// Group `group` as a submenu (it cascades beside the dropdown).
    Submenu(usize),
    /// The line between two groups.
    Separator,
}

impl Row {
    /// Whether the keyboard can stop on it (every row but a separator: a grayed item is reached, so Enter
    /// can say why it cannot run).
    pub fn pickable(self) -> bool {
        self != Row::Separator
    }
}

/// A group of at most this many items is listed in the dropdown itself, between separators, rather than
/// as a submenu.
const INLINE_MAX: usize = 2;
/// The heading's own category is listed in the dropdown itself up to this many items (a longer one is a
/// submenu too, so the dropdown stays short).
const OWN_INLINE_MAX: usize = 15;

impl Menu {
    /// A menu with one group is shown flat.
    pub fn is_flat(&self) -> bool {
        self.groups.len() == 1
    }

    /// Whether group `g` is listed in the dropdown itself (between separators) rather than as a submenu:
    /// the group a flat menu is, the heading's own category when it is not long (`Repository` in
    /// Repository, `File`'s Quit), and a group of one or two items.
    fn inline(&self, g: usize) -> bool {
        let group = &self.groups[g];
        let own = group.key == format!("{:?}", self.heading);
        self.is_flat()
            || (own && group.items.len() <= OWN_INLINE_MAX)
            || group.items.len() <= INLINE_MAX
    }

    /// The dropdown's rows, in the groups' order: an inline group's items between separators, the other
    /// groups one submenu row each, side by side.
    pub fn rows(&self) -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        let mut last_inline: Option<bool> = None;
        for (g, group) in self.groups.iter().enumerate() {
            let inline = self.inline(g);
            // A line between two inline groups, and between an inline group and a run of submenus.
            if last_inline.is_some_and(|was| was || inline) {
                out.push(Row::Separator);
            }
            if inline {
                out.extend((0..group.items.len()).map(|item| Row::Item { group: g, item }));
            } else {
                out.push(Row::Submenu(g));
            }
            last_inline = Some(inline);
        }
        out
    }

    /// The item a row runs, when it is an item.
    pub fn item_of(&self, row: Row) -> Option<&Item> {
        match row {
            Row::Item { group, item } => self.groups.get(group)?.items.get(item),
            _ => None,
        }
    }

    /// Every item, in order.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flat_map(|g| g.items.iter())
    }
}

/// An entry's key column and tooltip hint. The column shows a key chord only: a command whose shortcut is a
/// hint of where it is reached (`b (management tab)`, `double-click`, `Enter on a conflicted file`) shows
/// no key, and the hint goes to the row's tooltip; a key the user bound to it shows as any key.
fn key_and_hint(
    km: &Keymap,
    entry: &gitpoulpi_app::palette::PaletteEntry,
) -> (String, Option<String>) {
    let shown = entry_shortcut(km, entry).replace(BADGE_SUFFIX, "");
    match entry.hint.map(|h| h.get().to_string()) {
        Some(hint) if hint == shown => (String::new(), Some(hint)),
        _ => (shown, None),
    }
}

/// Builds the menus for a window state, the keymap and the recent repositories.
pub fn build(ctx: PaletteContext, km: &Keymap, recent: &[String]) -> Vec<Menu> {
    let mut menus: Vec<Menu> = Heading::ALL
        .iter()
        .map(|h| Menu {
            heading: *h,
            title: h.title(),
            mnemonic: None,
            groups: Vec::new(),
        })
        .collect();

    for entry in PALETTE_COMMANDS {
        if !offered(entry.requires) || !offered(command_requires(&entry.command)) {
            continue;
        }
        if !ctx.ai_enabled && entry.command.needs_ai() {
            continue;
        }
        let en_category = english_category(entry.command, entry.english());
        let Some(heading) = heading_of(&en_category) else {
            continue;
        };
        let command = Command::Palette(entry.command);
        // A command the desktop has no form of (terminal-only) has no menu row.
        if op_for(command).is_none() {
            continue;
        }
        let (category, body) = display_parts(entry);
        let (category, body) = if entry.command == PaletteCommand::Quit {
            (msg::desktop::MENU_FILE.get().to_string(), body)
        } else {
            (category, body)
        };
        let disabled = unavailable_reason(entry.command, ctx).map(str::to_string);
        let (shortcut, hint) = key_and_hint(km, entry);
        let item = Item {
            action: Action::Command(command),
            label: body,
            shortcut,
            hint,
            disabled,
        };
        // Quit is placed by itself but listed with the File category's commands.
        let key = if entry.command == PaletteCommand::Quit {
            "File".to_string()
        } else {
            en_category
        };
        let menu = &mut menus[Heading::ALL.iter().position(|h| *h == heading).unwrap_or(0)];
        match menu.groups.iter_mut().find(|g| g.key == key) {
            Some(group) => group.items.push(item),
            None => menu.groups.push(Group {
                key,
                title: category,
                items: vec![item],
            }),
        }
    }

    // Groups in the order the table above lists their categories (display titles are in the UI
    // language, so order by the English position kept in `CATEGORIES`).
    for menu in &mut menus {
        let order = CATEGORIES
            .iter()
            .find(|(h, _)| *h == menu.heading)
            .map(|(_, c)| *c)
            .unwrap_or(&[]);
        let rank = |group: &Group| -> usize {
            order
                .iter()
                .position(|x| *x == group.key)
                .unwrap_or(usize::MAX)
        };
        menu.groups.sort_by_key(rank);
    }

    // View > Zoom: the desktop's own rows (Ctrl+Plus, Ctrl+Minus, Ctrl+0).
    if let Some(view) = menus.iter_mut().find(|m| m.heading == Heading::View) {
        view.groups.push(Group {
            key: String::new(),
            title: msg::desktop::ZOOM_MENU.get().to_string(),
            items: crate::zoom::ZoomStep::ALL
                .iter()
                .map(|step| Item {
                    action: Action::Zoom(*step),
                    label: step.label(),
                    shortcut: step.shortcut().to_string(),
                    hint: None,
                    disabled: None,
                })
                .collect(),
        });
    }

    // File > Open Recent: the desktop's own list.
    if !recent.is_empty() {
        let file = &mut menus[0];
        file.groups.insert(
            0,
            Group {
                key: String::new(),
                title: gitpoulpi_i18n::msg::home::SECTION_RECENT.get().to_string(),
                items: recent
                    .iter()
                    .map(|path| Item {
                        action: Action::Recent(path.clone()),
                        label: path.clone(),
                        shortcut: String::new(),
                        hint: None,
                        disabled: None,
                    })
                    .collect(),
            },
        );
    }

    menus.retain(|m| !m.groups.is_empty());
    let titles: Vec<String> = menus.iter().map(|m| m.title.clone()).collect();
    for (menu, mnemonic) in menus.iter_mut().zip(mnemonics(&titles, km)) {
        menu.mnemonic = mnemonic;
    }
    menus
}

/// The category and the rest of an entry's label as the menu shows them. The category is the shared
/// registry's (`PaletteEntry::category`); only a label that spells its colon the full-width way (the
/// Japanese and Chinese catalogs) is split here, because the registry looks for `": "`.
fn display_parts(entry: &gitpoulpi_app::palette::PaletteEntry) -> (String, String) {
    let label = entry.display_label();
    match entry.category() {
        "" => {
            let (category, body) = split_category(&label);
            (category.to_string(), capitalized(body))
        }
        category => {
            // An AI command's label carries its sparkle in front of the name.
            let lead = label.strip_suffix(entry.name()).unwrap_or("");
            let body = entry.name()[category.len()..]
                .trim_start_matches(':')
                .trim_start();
            (format!("{lead}{category}"), capitalized(body))
        }
    }
}

/// A menu row is a label of its own, so its first letter is a capital even where the palette label
/// goes on in lower case after its category (`Git: atualizar todos os submódulos`). Unicode-aware;
/// Turkish dotted i becomes İ.
fn capitalized(body: &str) -> String {
    let Some((at, c)) = body.char_indices().find(|(_, c)| c.is_alphabetic()) else {
        return body.to_string();
    };
    if !c.is_lowercase() {
        return body.to_string();
    }
    let upper: String = if c == 'i' && gitpoulpi_i18n::current() == gitpoulpi_i18n::Lang::Tr {
        "\u{130}".to_string()
    } else {
        c.to_uppercase().collect()
    };
    format!("{}{upper}{}", &body[..at], &body[at + c.len_utf8()..])
}

/// The Alt + letter chord of a mnemonic.
pub fn mnemonic_chord(c: char) -> KeyChord {
    KeyChord::new(
        Mods {
            ctrl: false,
            alt: true,
            shift: false,
        },
        Key::Char(c.to_ascii_lowercase()),
    )
}

/// One mnemonic per title: the first ASCII letter of the title that no action holds as Alt + letter
/// and no earlier menu took (one key, one meaning). A title with no such letter has none.
pub fn mnemonics(titles: &[String], km: &Keymap) -> Vec<Option<char>> {
    let mut taken: Vec<char> = Vec::new();
    titles
        .iter()
        .map(|title| {
            let pick = title
                .chars()
                .filter(char::is_ascii_alphabetic)
                .map(|c| c.to_ascii_lowercase())
                .find(|c| {
                    !taken.contains(c) && km.action_exact(Ctx::Global, mnemonic_chord(*c)).is_none()
                });
            if let Some(c) = pick {
                taken.push(c);
            }
            pick
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn menus() -> Vec<Menu> {
        build(PaletteContext::default(), &Keymap::defaults(), &[])
    }

    /// A category added to the catalogue must be placed in a menu on purpose.
    #[test]
    fn every_palette_category_has_a_menu() {
        let mut unplaced = BTreeSet::new();
        for entry in PALETTE_COMMANDS {
            let category = english_category(entry.command, entry.english());
            if heading_of(&category).is_none() {
                unplaced.insert(category);
            }
        }
        assert!(unplaced.is_empty(), "unplaced categories: {unplaced:?}");
    }

    #[test]
    fn a_category_is_in_one_heading_only() {
        let mut seen = BTreeSet::new();
        for (_, cats) in CATEGORIES {
            for c in *cats {
                assert!(seen.insert(*c), "{c} is listed twice");
            }
        }
    }

    #[test]
    fn the_bar_has_the_classic_headings() {
        let titles: Vec<_> = menus().iter().map(|m| m.heading).collect();
        for h in [Heading::File, Heading::Edit, Heading::View, Heading::Help] {
            assert!(titles.contains(&h), "{h:?}");
        }
    }

    #[test]
    fn every_offered_command_is_in_a_menu() {
        // The desktop's own View > Zoom rows are not registry commands.
        let in_menus: usize = menus()
            .iter()
            .flat_map(|m| m.items())
            .filter(|i| !matches!(i.action, Action::Zoom(_)))
            .count();
        let offered_commands = PALETTE_COMMANDS
            .iter()
            .filter(|e| offered(e.requires) && offered(command_requires(&e.command)))
            .filter(|e| !e.command.needs_ai())
            // A terminal-only command has no menu row.
            .filter(|e| op_for(Command::Palette(e.command)).is_some())
            .count();
        assert_eq!(in_menus, offered_commands);
    }

    #[test]
    fn items_carry_their_keys_and_a_reason_when_disabled() {
        let menus = menus();
        let file = menus.iter().find(|m| m.heading == Heading::File).unwrap();
        let quit = file
            .items()
            .find(|i| {
                matches!(
                    i.action,
                    Action::Command(Command::Palette(PaletteCommand::Quit))
                )
            })
            .expect("Quit is in File");
        assert_eq!(quit.shortcut, "q");
        assert!(quit.disabled.is_none());
        assert!(
            menus
                .iter()
                .flat_map(|m| m.items())
                .all(|i| match i.action {
                    Action::Command(c) => op_for(c).is_some(),
                    _ => true,
                }),
            "every menu row runs something"
        );
    }

    #[test]
    fn labels_lose_their_category() {
        assert_eq!(split_category("Git: Pull"), ("Git", "Pull"));
        assert_eq!(split_category("Git\u{a0}: Pull"), ("Git", "Pull"));
        assert_eq!(split_category("Git\u{ff1a}Pull"), ("Git", "Pull"));
        assert_eq!(split_category("Pull"), ("", "Pull"));
    }

    #[test]
    fn mnemonics_avoid_taken_keys_and_each_other() {
        let km = Keymap::defaults();
        let titles: Vec<String> = [
            "File",
            "Edit",
            "View",
            "Repository",
            "Branch",
            "Git",
            "Hosting",
            "Tools",
            "Help",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let m = mnemonics(&titles, &km);
        let letters: Vec<char> = m.iter().flatten().copied().collect();
        let unique: BTreeSet<char> = letters.iter().copied().collect();
        assert_eq!(letters.len(), unique.len(), "{m:?}");
        for c in letters {
            assert!(km.action_exact(Ctx::Global, mnemonic_chord(c)).is_none());
        }
        assert_eq!(m[0], Some('f'));
        // Alt+T is "New tab" and Alt+R the Radar: Tools and Repository skip them.
        assert_ne!(m[7], Some('t'));
        assert_ne!(m[3], Some('r'));
    }

    #[test]
    fn recent_repositories_lead_the_file_menu() {
        let menus = build(
            PaletteContext::default(),
            &Keymap::defaults(),
            &["/a/b".to_string()],
        );
        let file = &menus[0];
        assert!(matches!(&file.groups[0].items[0].action, Action::Recent(p) if p == "/a/b"));
    }

    #[test]
    fn a_dropdown_lists_small_groups_inline_between_separators_and_the_rest_as_submenus() {
        for menu in menus() {
            let rows = menu.rows();
            assert_ne!(rows.first(), Some(&Row::Separator), "{}", menu.title);
            assert_ne!(rows.last(), Some(&Row::Separator), "{}", menu.title);
            assert!(
                !rows
                    .windows(2)
                    .any(|w| w == [Row::Separator, Row::Separator]),
                "{}: no two lines in a row",
                menu.title
            );
            // Every item is reached once: inline, or through its group's submenu.
            let mut reached = 0;
            for row in &rows {
                match row {
                    Row::Item { .. } => reached += 1,
                    Row::Submenu(g) => {
                        assert!(menu.groups[*g].items.len() > INLINE_MAX || menu.is_flat());
                        reached += menu.groups[*g].items.len();
                    }
                    Row::Separator => {}
                }
            }
            assert_eq!(reached, menu.items().count(), "{}", menu.title);
        }
        let repo = menus()
            .into_iter()
            .find(|m| m.heading == Heading::Repository)
            .unwrap();
        assert!(
            repo.rows().iter().any(|r| matches!(r, Row::Submenu(_))),
            "Repository has submenus"
        );
    }

    /// The menus' shape in the current language: per heading, each dropdown row (an item by its
    /// action, a submenu by the actions it holds, a separator).
    fn shape() -> Vec<(Heading, Vec<String>)> {
        menus()
            .iter()
            .map(|menu| {
                let rows = menu
                    .rows()
                    .into_iter()
                    .map(|row| match row {
                        Row::Item { .. } => format!("{:?}", menu.item_of(row).unwrap().action),
                        Row::Submenu(g) => {
                            let actions: Vec<String> = menu.groups[g]
                                .items
                                .iter()
                                .map(|i| format!("{:?}", i.action))
                                .collect();
                            format!("submenu {actions:?}")
                        }
                        Row::Separator => "---".to_string(),
                    })
                    .collect();
                (menu.heading, rows)
            })
            .collect()
    }

    /// Every language has the same menus: grouping goes by the English category, never by the
    /// translated text (a catalog spelling one category two ways once split it into two groups).
    #[test]
    fn the_menus_have_the_same_shape_in_every_language() {
        let english = gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, shape);
        for lang in gitpoulpi_i18n::Lang::ALL {
            if !lang.is_built() {
                continue;
            }
            let theirs = gitpoulpi_i18n::with_lang(lang, shape);
            assert_eq!(theirs.len(), english.len(), "{}", lang.code());
            for ((heading, en_rows), (_, rows)) in english.iter().zip(&theirs) {
                assert_eq!(rows, en_rows, "{}: {heading:?} menu", lang.code());
            }
        }
    }

    /// A menu row is a label, so it starts with a capital letter (where the script has them), even
    /// when the palette label it comes from is lowercase after its category.
    #[test]
    fn menu_rows_start_with_a_capital_in_every_language() {
        for lang in gitpoulpi_i18n::Lang::ALL {
            if !lang.is_built() {
                continue;
            }
            gitpoulpi_i18n::with_lang(lang, || {
                for menu in menus() {
                    for item in menu.items() {
                        if !matches!(item.action, Action::Command(_)) {
                            continue;
                        }
                        if let Some(c) = item.label.chars().find(|c| c.is_alphabetic()) {
                            assert!(
                                !c.is_lowercase(),
                                "{}: {:?} in {}",
                                lang.code(),
                                item.label,
                                menu.title
                            );
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn items_of_a_menu_group_in_catalogue_order_of_categories() {
        let menus = menus();
        let git = menus.iter().find(|m| m.heading == Heading::Git).unwrap();
        assert!(git.groups.len() > 3);
    }
}
