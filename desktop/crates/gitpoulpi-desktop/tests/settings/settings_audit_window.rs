//! Page by page audit: every page of Settings, reached by a real click on its entry in the left menu,
//! shows the rows (labels and order) of the terminal UI's row model for that page - the shared
//! `gitpoulpi_app::settings` tables, pool and builders - and nothing else but the rows only the desktop
//! has (`desktop_only`) and the machine's own rows the desktop builds itself (listed below by name).
//! A row added, dropped or moved on one side only fails here.

use crate::gesture_common::{click_at, settle};
use gitpoulpi_app::settings::lists::editors::EditorsPage;
use gitpoulpi_app::settings::lists::{editors, profiles};
use gitpoulpi_app::settings::{
    self as shared, desktop_only, offered_to, pages, Control, Interface, NoFacts, Page, PoolCtx,
    Row, Target,
};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::{self, repo_pages, SettingsView};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::General), w, cx);
    })
    .unwrap();
    settle(cx, window);
    (window, dir, repo)
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

/// A label list without the empty and the decorative rows (colour strips, live previews).
fn labels(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|r| !matches!(r.control, Control::Swatches(_)))
        .map(|r| r.label.clone())
        .collect()
}

/// The terminal's rows of a page of the tables, as the desktop shows them: the rows the desktop offers
/// (a terminal-only key is not one), the headings that lead somewhere.
fn table_rows(page: Page) -> Vec<Row> {
    let config = Config::default();
    let cx = PoolCtx {
        config: &config,
        own: &config,
        facts: &NoFacts,
    };
    let pool = shared::pool(&cx);
    let mut out: Vec<Row> = Vec::new();
    for (p, table) in pages::tables() {
        if p != page {
            continue;
        }
        out.extend(pages::pick(
            table,
            pool.clone(),
            |r| r.key(),
            |r| {
                matches!(r.target, Target::None)
                    && matches!(r.control, Control::Info(_) | Control::Swatches(_))
            },
            Row::heading,
        ));
    }
    out.retain(|r| match r.key() {
        Some(key) => offered_to(Interface::Desktop, key),
        None => true,
    });
    out
}

/// Drops the headings that lead nowhere (the desktop's `tidy`).
fn tidy(rows: Vec<Row>, keep_tail: bool) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for r in rows {
        if matches!(r.control, Control::Heading)
            && out
                .last()
                .is_some_and(|l| matches!(l.control, Control::Heading))
        {
            out.pop();
        }
        out.push(r);
    }
    if !keep_tail
        && out
            .last()
            .is_some_and(|l| matches!(l.control, Control::Heading))
    {
        out.pop();
    }
    out
}

#[gpui_kit::test]
fn every_page_shows_the_terminals_row_model(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    let pages_listed = on_view(cx, window, |v, _, _| v.pages());
    assert!(pages_listed.len() >= 20, "{pages_listed:?}");
    let mut audited = Vec::new();
    for (n, page) in pages_listed.iter().copied().enumerate() {
        // A real click on the page's entry in the left menu.
        let at = crate::gesture_common::centre(cx, window, &format!("settings-page-{n}"));
        click_at(cx, window, at, Modifiers::default());
        assert_eq!(
            on_view(cx, window, |v, _, _| v.page()),
            page,
            "the click on entry {n} opens {page:?}"
        );
        let shown: Vec<String> = on_view(cx, window, |v, _, _| {
            v.page_rows(page)
                .iter()
                .filter(|it| !matches!(it.row.control, Control::Swatches(_)))
                .map(|it| it.row.label.clone())
                .collect()
        });
        let config = cx.update(|cx| PrefsStore::get(cx).common().clone());
        // The desktop-only rows (Menu bar, Zoom) close Appearance's Layout group, before Date and time.
        let only: Vec<String> = desktop_only::desktop_only_rows(Default::default(), 100)
            .into_iter()
            .filter(|o| o.page == page)
            .map(|o| o.row.label)
            .collect();
        let mut desktop_extra: Vec<String> = Vec::new();
        // The desktop's own Fonts section closes Appearance; its Log look rows close Log & graph.
        let ui = gitpoulpi_config::DesktopUiConfig::default();
        match page {
            Page::Appearance => desktop_extra.extend(
                desktop_only::font_rows(&ui, &[], |_| String::new())
                    .into_iter()
                    .map(|(r, _)| r.label),
            ),
            Page::LogGraph => desktop_extra.extend(
                desktop_only::log_look_rows(&ui)
                    .into_iter()
                    .map(|(r, _)| r.label),
            ),
            _ => {}
        }
        let expected: Option<Vec<String>> = match page {
            // The pages that are a table of the shared pool, plus the desktop-only rows.
            Page::General
            | Page::Sync
            | Page::Appearance
            | Page::LogGraph
            | Page::DiffEditor
            | Page::ConflictGlobal => {
                let mut rows = tidy(table_rows(page), false);
                if page == Page::ConflictGlobal {
                    rows.extend(shared::repo::conflict_global_rows(&config));
                }
                let mut l = labels(&rows);
                let date_time = gitpoulpi_i18n::msg::settings_ui::HEADING_DATE_TIME.get();
                let at = l.iter().position(|x| x == date_time).unwrap_or(l.len());
                l.splice(at..at, only);
                l.extend(desktop_extra);
                Some(l)
            }
            // The generic rows, then the right-hand view of the first product (GitHub) with no profile:
            // the strip's `+ Add profile`, the empty state and its Connect button.
            // The Launcher: the table's rows in the table's order, then the machine's own rows (the
            // per-place launchers, the alias status, PATH, the other installations) the desktop builds.
            Page::Launcher => {
                // The terminal UI's name and colour rows are the desktop's own name and colour rows here,
                // under the same labels (the desktop never writes the terminal ones).
                // `ui.reuse_window` is the desktop's single window here, in the desktop's words.
                let want: Vec<String> = labels(&tidy(table_rows(page), false))
                    .into_iter()
                    .map(|l| {
                        use gitpoulpi_i18n::msg::launcher as t;
                        if l == t::REUSE.get() {
                            t::REUSE_DESKTOP.get().to_string()
                        } else {
                            l
                        }
                    })
                    .collect();
                assert!(shown.len() > want.len(), "the machine's rows follow");
                assert_eq!(shown[..want.len()], want[..], "Launcher: the table's rows");
                audited.push(page);
                None
            }
            // The MCP server: the table's rows, the certificate fingerprint right under the key path.
            Page::AgentsMcp => {
                let mut want = labels(&tidy(table_rows(page), false));
                let at = want
                    .iter()
                    .position(|l| l == gitpoulpi_i18n::msg::mcp_security::TLS_KEY.get())
                    .expect("the key path row");
                want.insert(
                    at + 1,
                    gitpoulpi_i18n::msg::mcp_security::FINGERPRINT
                        .get()
                        .to_string(),
                );
                Some(want)
            }
            // The AI page's General tab, in the order of the terminal's `ai_general_fields`: Enable AI,
            // the default profile, the global instructions, one block per action (the code review's
            // context rows and the host replies' repository access inside theirs), Privacy, Limits.
            #[cfg(feature = "ai")]
            Page::Ai => {
                use gitpoulpi_app::settings::ai::AiSection;
                use gitpoulpi_config::{AiAction, AiLimits};
                use gitpoulpi_i18n::msg::{
                    ai_hosting_reply as hr, ai_limits as lim, ai_page as t, ai_privacy as pv,
                    review_options as rv,
                };
                let ai = &config.ai;
                let mut want: Vec<String> = vec![t::ENABLE_AI.get().to_string()];
                if !ai.profiles.is_empty() {
                    want.push(t::DEFAULT_PROFILE.get().to_string());
                }
                want.push(AiSection::Global.title().to_string());
                want.push(t::CUSTOM_INSTRUCTIONS.get().to_string());
                let built = |a: AiAction| {
                    !matches!(a, AiAction::RewriteScript | AiAction::RewriteRules)
                        || cfg!(feature = "history-rewrite")
                };
                for a in AiAction::ALL.into_iter().filter(|a| built(*a)) {
                    want.push(AiSection::Action(a).title().to_string());
                    want.push(t::PROFILE.get().to_string());
                    want.push(t::CUSTOM_INSTRUCTIONS.get().to_string());
                    if a == AiAction::CodeReview {
                        for l in [
                            rv::RUN_LABEL,
                            rv::CLAUDE_LABEL,
                            rv::AGENTS_LABEL,
                            rv::EXTRA_LABEL,
                        ] {
                            want.push(l.get().to_string());
                        }
                        want.push(gitpoulpi_i18n::msg::dialog::BROWSE.get().to_string());
                    }
                    if a == AiAction::HostingReply {
                        for l in [
                            hr::BASE_PROMPT_LABEL,
                            hr::REPO_HEADING,
                            hr::READ_REPOSITORY_LABEL,
                            hr::REUSE_SESSION_LABEL,
                            hr::CONTEXT_TTL_LABEL,
                        ] {
                            want.push(l.get().to_string());
                        }
                    }
                }
                for l in [
                    pv::SETTINGS_HEADING,
                    pv::REDACT_LABEL,
                    pv::EXCLUDE_LABEL,
                    pv::SENT_HEADING,
                ] {
                    want.push(l.get().to_string());
                }
                for a in AiAction::ALL.into_iter().filter(|a| built(*a)) {
                    if !matches!(
                        a,
                        AiAction::RewriteScript | AiAction::RewriteRules | AiAction::WorktreeName
                    ) {
                        want.push(
                            gitpoulpi_app::settings::lists::ai_profiles::action_label(a)
                                .to_string(),
                        );
                    }
                }
                want.push(lim::SETTINGS_HEADING.get().to_string());
                let general_end = want.len() + AiLimits::KEYS.len();
                let at = shown
                    .iter()
                    .position(|l| l == lim::SETTINGS_HEADING.get())
                    .expect("the limits heading");
                assert_eq!(
                    shown[..=at],
                    want[..],
                    "Ai: the General tab up to the limits (terminal's order)"
                );
                assert!(shown.len() >= general_end, "the twelve limits follow");
                audited.push(page);
                None
            }
            Page::Integrations => {
                use gitpoulpi_i18n::msg::integrations as msg;
                let mut l = labels(&tidy(table_rows(page), false));
                l.push(msg::ADD_PROFILE.get().to_string());
                l.push(msg::no_profile_yet(
                    gitpoulpi_config::IntegrationKind::Github.label(),
                ));
                l.push(msg::CONNECT_HINT.get().to_string());
                l.push(msg::CONNECT.get().to_string());
                Some(l)
            }
            Page::OpenIn | Page::Images => {
                let kind = if page == Page::OpenIn {
                    EditorsPage::OpenIn
                } else {
                    EditorsPage::Images
                };
                let list = settings::lists::editor_list(kind, &config);
                let default = settings::lists::editor_default(kind, &config);
                let mut rows = tidy(table_rows(page), true);
                rows.extend(editors::general_rows(kind, &list, &default));
                rows.extend(editors::item_rows(kind, &list, 0));
                Some(labels(&rows))
            }
            Page::Profiles => {
                let mut rows =
                    profiles::general_rows(&config.profiles, &config.general.active_profile);
                rows.extend(profiles::detail_rows(&config.profiles, 0));
                Some(labels(&rows))
            }
            // Repository pages: the shared builders over the repository of the active tab.
            Page::GitAndEncoding
            | Page::SparseCheckout
            | Page::Lfs
            | Page::Commit
            | Page::MergeBehavior
            | Page::CommitTemplate
            | Page::ConflictPrevention => {
                let snap = on_view(cx, window, |v, _, _| v.repo_snapshot().cloned())
                    .expect("a repository is open");
                repo_pages::rows(page, &snap, &config).map(|r| labels(&r))
            }
            _ => None,
        };
        match expected {
            Some(want) => {
                assert_eq!(
                    shown, want,
                    "{page:?}: the desktop rows (left) are not the terminal's row model (right)"
                );
                audited.push(page);
            }
            None => {
                // Built whole by one builder of the shared model plus the machine's own rows (the
                // launcher, the MCP server, the shortcuts, the AI profiles, the workflow, the
                // sequences, the keybindings): a page is never empty.
                assert!(
                    !shown.is_empty() || page == Page::Keybindings,
                    "{page:?} has rows"
                );
            }
        }
    }
    for page in [
        Page::General,
        Page::Sync,
        Page::Appearance,
        Page::LogGraph,
        Page::DiffEditor,
        Page::OpenIn,
        Page::Images,
        Page::Profiles,
        Page::GitAndEncoding,
        Page::Commit,
        Page::MergeBehavior,
        Page::CommitTemplate,
        Page::ConflictPrevention,
    ] {
        assert!(audited.contains(&page), "{page:?} was audited");
    }
}
