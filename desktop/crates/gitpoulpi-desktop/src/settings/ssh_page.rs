//! The two buttons of the SSH page: "Generate a key pair" (in process, no `ssh-keygen`, an existing
//! file is never overwritten, the paths are written to `ssh.private_key_path` / `ssh.public_key_path`)
//! and "Forget all usernames and passwords" (asks first, then drops every token of the connected
//! profiles from the credential helper). Neither shows a secret.

use gitpoulpi_app::settings::Action;
use gitpoulpi_i18n::msg::{settings_general, settings_screen as screen};
use gpui_kit::{Context, Window};

use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;

impl SettingsView {
    /// A button of the SSH page. `true` when it was one of them.
    pub(super) fn press_ssh(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            Action::GenerateSshKey => self.generate_ssh_key(cx),
            Action::ForgetCredentials => self.ask_forget_credentials(window, cx),
            _ => return false,
        }
        true
    }

    fn generate_ssh_key(&mut self, cx: &mut Context<Self>) {
        let Some(home) = gitpoulpi_config::home_dir() else {
            self.say(Notice::error(screen::NO_HOME.get()), cx);
            return;
        };
        let key_type = gitpoulpi_hosting::ssh_key::KeyType::from_setting(
            &PrefsStore::get(cx).common().ssh.key_type,
        );
        let path = home
            .join(".ssh")
            .join(format!("gitpoulpi_{}", key_type.name()));
        cx.spawn(async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    gitpoulpi_hosting::ssh_key::generate_typed_and_write(
                        &path,
                        "gitpoulpi",
                        key_type,
                    )
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let notice = match made {
                    Ok(key) => {
                        let private = key.private_key_path.display().to_string();
                        let public = key.public_key_path.display().to_string();
                        let written = PrefsStore::set_setting(cx, "ssh.private_key_path", &private)
                            .and_then(|()| {
                                PrefsStore::set_setting(cx, "ssh.public_key_path", &public)
                            });
                        match written {
                            Ok(()) => Notice::info(screen::key_generated(
                                key.private_key_path.display(),
                                &key.fingerprint,
                            )),
                            Err(why) => Notice::error(why),
                        }
                    }
                    Err(why) => Notice::error(why),
                };
                this.say(notice, cx);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    fn ask_forget_credentials(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spec = Spec {
            title: settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS
                .get()
                .to_string(),
            // The terminal UI's question of a destructive button: "<label>? This cannot be undone."
            lines: vec![screen::confirm_action(
                settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get(),
            )],
            choices: vec![
                Choice::new(screen::CANCEL.get()),
                Choice::destructive(settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get()),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        };
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            spec,
            move |answer, cx| {
                if answer == 1 {
                    let _ = me.update(cx, |v, cx| v.forget_credentials(cx));
                }
            },
            || {},
        );
    }

    /// Drops the token of every connected profile from the credential helper.
    pub fn forget_credentials(&mut self, cx: &mut Context<Self>) {
        let tokens = super::integrations::check::env(cx).tokens;
        let refs: Vec<String> = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .map(|i| i.token_ref.clone())
            .collect();
        let total = refs.len();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    refs.into_iter()
                        .map(|r| {
                            let cleared = tokens.delete(&r).is_ok();
                            (r, cleared)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let cleared = done.iter().filter(|(_, ok)| *ok).count();
                for (r, ok) in done {
                    if ok {
                        this.extras.integrations.presence.insert(r, false);
                    }
                }
                this.say(Notice::info(screen::tokens_cleared(cleared, total)), cx);
                this.rebuild(cx);
            });
        })
        .detach();
    }
}
