//! Which Settings page an agent's `ui show settings` names: the wire enum
//! (`gitpoulpi_ipc::ui::SettingsPage`, legacy ids included) mapped to the
//! shared page list (`gitpoulpi_app::settings::Page`). It lives here, not in
//! `gitpoulpi-app`, because the app crate may not depend on the protocol.

use gitpoulpi_app::settings::Page;
use gitpoulpi_ipc::ui::SettingsPage;

/// The page a settings-page id names (the legacy ids included).
pub fn page_of(page: SettingsPage) -> Page {
    use SettingsPage as P;
    match page {
        P::General => Page::General,
        P::Launcher => Page::Launcher,
        P::ConflictPreventionGlobal => Page::ConflictGlobal,
        P::Sync => Page::Sync,
        P::Profiles => Page::Profiles,
        P::Ssh => Page::Ssh,
        P::Integrations => Page::Integrations,
        P::Ai => Page::Ai,
        P::AgentsMcp => Page::AgentsMcp,
        P::Appearance | P::UiCustomization => Page::Appearance,
        P::LogGraph => Page::LogGraph,
        P::DiffEditor | P::Editor => Page::DiffEditor,
        P::OpenIn => Page::OpenIn,
        P::Images => Page::Images,
        P::GitBackend => Page::GitBackend,
        P::KeyboardMouse | P::KeyboardShortcuts => Page::Keybindings,
        P::Sequences => Page::Sequences,
        P::GitEncoding => Page::GitAndEncoding,
        P::RepoAi => Page::RepoAi,
        P::Workflow => Page::Workflow,
        P::SparseCheckout => Page::SparseCheckout,
        P::Lfs => Page::Lfs,
        P::Commit => Page::Commit,
        P::MergeBehavior => Page::MergeBehavior,
        P::CommitTemplate => Page::CommitTemplate,
        P::ConflictPrevention => Page::ConflictPrevention,
        P::SshCredentials => Page::RepoAuth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wire_id_names_a_page_whose_id_round_trips() {
        for id in SettingsPage::IDS {
            let page = SettingsPage::parse(id).unwrap();
            let mapped = page_of(page);
            if !page.is_legacy() || id == "general" {
                assert_eq!(mapped.id(), id, "{id}");
            }
        }
        assert_eq!(page_of(SettingsPage::Editor), Page::DiffEditor);
        assert_eq!(page_of(SettingsPage::UiCustomization), Page::Appearance);
        assert_eq!(page_of(SettingsPage::KeyboardShortcuts), Page::Keybindings);
    }
}
