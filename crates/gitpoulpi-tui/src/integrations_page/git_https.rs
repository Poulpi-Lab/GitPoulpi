//! The "Use this account for git over HTTPS on <host>" row of a connected
//! code-host profile (`git_https`): off by default. On, every repository with
//! an https remote on the profile's host fetches, pulls and pushes with this
//! account's token instead of the system credential helper, unless the
//! repository has its own `repo-auth` HTTPS setting. Saved at once, like the
//! rest of the page; turning it on has the refusals of the CLI
//! (`gitpoulpi_config::git_https_check`).

use super::*;
use crate::th;
use gitpoulpi_config::GitHttpsRefusal;
use gitpoulpi_i18n::msg::git_https_settings as gmsg;

impl IntegrationsPage {
    /// Whether the profile has the row: a code host (an issue tracker has no
    /// git remotes).
    pub(super) fn has_git_https(e: &Integration) -> bool {
        e.kind.category() == IntegrationCategory::Hosting
    }

    /// Flips the selected profile's setting. Turning it on is refused (with
    /// the reason under the row) for an address that is not `https://`
    /// and for a host another profile already has it on.
    pub(super) fn toggle_git_https(&mut self, env: &mut Env) {
        let Some(i) = self.selected_profile(env.config) else {
            return;
        };
        self.git_https_error = None;
        if !env.config.integrations[i].git_https {
            if let Err(why) = gitpoulpi_config::git_https_check(&env.config.integrations, i) {
                self.git_https_error = Some(match why {
                    GitHttpsRefusal::HostTaken(id) => gmsg::refused_taken(id),
                    _ => gmsg::REFUSED_ADDRESS.get().to_string(),
                });
                return;
            }
        }
        env.config.integrations[i].git_https ^= true;
        Self::write_config(env);
    }

    /// Paints the row and its help from row `y`; returns the next free row.
    pub(super) fn render_git_https(
        &mut self,
        frame: &mut Canvas,
        body: Rect,
        mut y: u16,
        e: &Integration,
        focused: bool,
        current: Option<Item>,
    ) -> u16 {
        let mark = if e.git_https { "[x]" } else { "[ ]" };
        let host = e.host().unwrap_or_default();
        self.control(
            frame,
            body,
            body.x,
            y,
            format!("{mark} {}", gmsg::row(host)),
            Item::GitHttps,
            current,
            focused,
            false,
        );
        y += 1;
        y += put_wrapped(
            frame,
            body,
            body.x,
            y,
            gmsg::HELP.get(),
            Style::default().fg(th().ui.muted),
            WHOLE,
        );
        if let Some(err) = &self.git_https_error {
            y += put_wrapped(
                frame,
                body,
                body.x,
                y,
                &format!("\u{26A0} {err}"),
                Style::default().fg(th().status.danger),
                3,
            );
        }
        y + 1
    }
}
