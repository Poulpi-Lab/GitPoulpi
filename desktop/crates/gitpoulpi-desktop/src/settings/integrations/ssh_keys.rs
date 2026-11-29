//! The per-profile SSH key of the Integrations page (ADR-0008): generate a key in process (and add its
//! public half to the provider), attach an existing private key, remove the key from the profile or
//! delete it with its files. The IO is `gitpoulpi_link::integrations_ssh`, run off the window's thread
//! over the page's token store and transport, so a test never opens a socket or touches the real
//! keychain; keys are written under `~/.ssh` (a test installs another folder with [`install_dir`]).
//! A private key is never read or shown: only its path and the fingerprint of the public file.

use std::path::PathBuf;

use gitpoulpi_app::settings::{Action, Btn, Row};
use gitpoulpi_config::{Integration, SshMode};
use gitpoulpi_i18n::msg::{integrations as msg, integrations_ssh as io_msg};
use gitpoulpi_link::integrations_ssh::{self as ssh_io, GenerateRequest, SshOutcome};
use gpui_kit::{App, Context, Global, Window};

use super::check;
use super::rows::{Facts, SSH_KEY};
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};
use crate::prefs::PrefsStore;
use crate::settings::model::Item;
use crate::settings::view::SettingsView;

/// The button names (`Action::Host`).
pub const GENERATE: &str = "ssh_key.generate";
pub const CUSTOM: &str = "ssh_key.custom";
pub const REMOVE: &str = "ssh_key.remove";
pub const DELETE: &str = "ssh_key.delete";

/// Where generated keys go, when it is not `~/.ssh` (tests).
struct Dir(PathBuf);
impl Global for Dir {}

/// Puts the keys somewhere else than `~/.ssh` (tests).
pub fn install_dir(cx: &mut App, dir: PathBuf) {
    cx.set_global(Dir(dir));
}

fn ssh_dir(cx: &App) -> Result<PathBuf, String> {
    match cx.try_global::<Dir>() {
        Some(Dir(dir)) => Ok(dir.clone()),
        None => {
            gitpoulpi_hosting::ssh_key::ssh_dir().map_err(|_| msg::NO_SSH_HOME.get().to_string())
        }
    }
}

/// The rows of the SSH section of `i`: what key it uses and the buttons that change it.
pub fn items(i: &Integration, facts: &Facts) -> Vec<Item> {
    let key = |row: Row| Item {
        row,
        key: Some(format!("{SSH_KEY}{}", i.id)),
    };
    let heading = Item {
        row: Row::heading(&format!(
            "{} - {}",
            msg::SSH_HEADING.get(),
            gitpoulpi_app::settings::integrations::profile_label(i)
        )),
        key: None,
    };
    let busy = facts.ssh_job.as_ref().filter(|(id, _)| *id == i.id);
    let mut buttons = Vec::new();
    let mut note = msg::SSH_DEFAULT_NOTE.get().to_string();
    match i.ssh.as_ref().filter(|s| s.mode != SshMode::Default) {
        None => {
            buttons.push(Btn::new(msg::GENERATE_KEY.get(), Action::Host(GENERATE)));
            buttons.push(Btn::new(msg::USE_THIS_KEY.get(), Action::Host(CUSTOM)));
        }
        Some(ssh) => {
            let host = i.host().unwrap_or_else(|| i.id.clone());
            let mut parts = vec![match ssh.mode {
                SshMode::Generated => msg::SSH_GENERATED_KEY.get(),
                _ => msg::SSH_CUSTOM_KEY.get(),
            }
            .to_string()];
            if let Some(title) = &ssh.title {
                parts.push(title.clone());
            }
            if let Some(path) = &ssh.private_key_path {
                parts.push(format!("{}: {path}", msg::KEY_PRIVATE.get()));
            }
            if let Some(path) = &ssh.public_key_path {
                parts.push(format!("{}: {path}", msg::KEY_PUBLIC.get()));
            }
            if let Some(print) = facts.fingerprints.get(&i.id) {
                parts.push(print.clone());
            }
            parts.push(match &ssh.remote_key_id {
                Some(id) => msg::key_added_to(&host, id),
                None => msg::key_not_added(&host),
            });
            note = parts.join(" | ");
            buttons.push(Btn::new(msg::SSH_REMOVE.get(), Action::Host(REMOVE)));
            buttons.push(Btn::new(msg::DELETE.get(), Action::Host(DELETE)));
        }
    }
    if busy.is_some() {
        for b in &mut buttons {
            b.enabled = false;
        }
    }
    let mut row = Row::buttons(msg::SSH_HEADING.get(), buttons).with_help(&note);
    if let Some((_, what)) = busy {
        row = row.with_help(what.as_str());
    }
    vec![heading, key(row)]
}

impl SettingsView {
    /// A button of the SSH block of the profile `id`.
    pub(super) fn ssh_press(
        &mut self,
        id: &str,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .find(|i| i.id == id)
            .cloned()
        else {
            return;
        };
        if self.extras.integrations.ssh_job.is_some() {
            return;
        }
        self.extras.integrations.focus = Some(profile.id.clone());
        match name {
            GENERATE => self.ask_generate(profile, window, cx),
            CUSTOM => self.ask_custom(profile, window, cx),
            REMOVE => self.start_remove(profile, false, cx),
            DELETE => self.ask_delete(profile, window, cx),
            _ => {}
        }
        self.rebuild(cx);
    }

    /// "Generate key": the title (the provider shows it) and whether to add the public half there.
    fn ask_generate(&mut self, profile: Integration, window: &mut Window, cx: &mut Context<Self>) {
        let host = profile.host().unwrap_or_else(|| profile.id.clone());
        let spec = FormSpec {
            title: msg::GENERATE_KEY.get().to_string(),
            intro: Vec::new(),
            fields: vec![
                Field::text(
                    msg::KEY_TITLE.get(),
                    gitpoulpi_hosting::ssh_key::profile_key_title(&host),
                    "",
                ),
                Field::check(msg::add_public_key(&host), true),
            ],
            submit: msg::GENERATE_KEY.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |v, _, cx| {
                let title = v.text(0).trim().to_string();
                let upload = v.check(1);
                let profile = profile.clone();
                let _ = me.update(cx, |this, cx| {
                    this.start_generate(profile, title, upload, cx)
                });
            },
        );
    }

    fn start_generate(
        &mut self,
        profile: Integration,
        title: String,
        upload: bool,
        cx: &mut Context<Self>,
    ) {
        let ssh_dir = match ssh_dir(cx) {
            Ok(dir) => dir,
            Err(why) => return self.say(Notice::error(why), cx),
        };
        let title = if title.is_empty() {
            gitpoulpi_hosting::ssh_key::profile_key_title(
                &profile.host().unwrap_or_else(|| profile.id.clone()),
            )
        } else {
            title
        };
        let env = check::env(cx);
        let req = GenerateRequest {
            integration: profile.clone(),
            ssh_dir,
            title,
            upload,
        };
        self.spawn_ssh(
            profile.id,
            msg::JOB_GENERATING.get().to_string(),
            move || ssh_io::generate(&env.tokens, env.transport, req),
            cx,
        );
    }

    /// "Use an existing key": the path of its private file (`~/` is the home folder).
    fn ask_custom(&mut self, profile: Integration, window: &mut Window, cx: &mut Context<Self>) {
        let spec = FormSpec {
            title: msg::USE_THIS_KEY.get().to_string(),
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::PRIVATE_KEY_FILE.get(),
                "~/.ssh/id_ed25519",
                "",
            )],
            submit: msg::USE_THIS_KEY.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |v| {
                if v.text(0).trim().is_empty() {
                    Err(io_msg::CHOOSE_KEY_PATH.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, _, cx| {
                let path = v.text(0).trim().to_string();
                let id = profile.id.clone();
                let _ = me.update(cx, |this, cx| this.use_custom_key(id, path, cx));
            },
        );
    }

    /// Attaches the file; nothing is read from it, only `<path>.pub` is looked for.
    fn use_custom_key(&mut self, id: String, path: String, cx: &mut Context<Self>) {
        match ssh_io::attach_custom(&path, gitpoulpi_config::home_dir().as_deref()) {
            Ok(ssh) => self.finish_ssh(
                &id,
                Ok(SshOutcome::Attached {
                    ssh,
                    note: msg::USE_THIS_KEY.get().to_string(),
                }),
                cx,
            ),
            Err(why) => self.say(Notice::error(why), cx),
        }
    }

    /// "Remove" detaches the key (and deletes it on the provider when GitPoulpi added it there).
    fn start_remove(&mut self, profile: Integration, delete_files: bool, cx: &mut Context<Self>) {
        let env = check::env(cx);
        let what = if delete_files {
            msg::JOB_DELETING.get()
        } else {
            msg::JOB_REMOVING.get()
        };
        let id = profile.id.clone();
        self.spawn_ssh(
            id,
            what.to_string(),
            move || ssh_io::remove(&env.tokens, env.transport, &profile, delete_files),
            cx,
        );
    }

    /// "Delete": asks first, since the files go too.
    fn ask_delete(&mut self, profile: Integration, window: &mut Window, cx: &mut Context<Self>) {
        let host = profile.host().unwrap_or_else(|| profile.id.clone());
        let mut lines = vec![msg::DELETE_KEY_Q.get().to_string()];
        if let Some(ssh) = &profile.ssh {
            lines.extend(ssh.private_key_path.iter().cloned());
            lines.extend(ssh.public_key_path.iter().cloned());
            lines.push(if ssh.remote_key_id.is_some() {
                msg::delete_note_remote(&host)
            } else {
                msg::DELETE_NOTE.get().to_string()
            });
        }
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::SSH_HEADING.get().to_string(),
                lines,
                choices: vec![
                    Choice::new(msg::KEEP.get()),
                    Choice::destructive(msg::DELETE_FILES.get()),
                ],
                hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
                    .get()
                    .to_string(),
                highlight_first: false,
                yes_no_keys: false,
            },
            move |answer, cx| {
                if answer == 1 {
                    let _ = me.update(cx, |this, cx| this.start_remove(profile, true, cx));
                }
            },
            || {},
        );
    }

    /// Runs `work` on a worker thread; its outcome is applied by [`SettingsView::finish_ssh`].
    fn spawn_ssh(
        &mut self,
        id: String,
        what: String,
        work: impl FnOnce() -> Result<SshOutcome, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.extras.integrations.ssh_job = Some((id.clone(), what));
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { work() }).await;
            let _ = this.update(cx, |this, cx| this.finish_ssh(&id, answer, cx));
        })
        .detach();
        self.rebuild(cx);
    }

    /// A key job ended: the profile takes the key (or loses it), once, as one write of the list.
    fn finish_ssh(&mut self, id: &str, answer: Result<SshOutcome, String>, cx: &mut Context<Self>) {
        self.extras.integrations.ssh_job = None;
        let outcome = match answer {
            Ok(outcome) => outcome,
            Err(why) => {
                self.say(Notice::error(why), cx);
                self.rebuild(cx);
                return;
            }
        };
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let Some(at) = list.iter().position(|i| i.id == id) else {
            return;
        };
        let note = match outcome {
            SshOutcome::Attached { ssh, note } => {
                list[at].ssh = Some(ssh);
                note
            }
            SshOutcome::Detached { note } => {
                list[at].ssh = None;
                note
            }
        };
        self.extras.integrations.fingerprints.remove(id);
        let result = self.write_integrations(&list, cx);
        match result {
            Ok(()) => self.say(Notice::info(note), cx),
            Err(why) => self.say(Notice::error(why), cx),
        }
        self.probe_fingerprints(cx);
        self.rebuild(cx);
    }

    /// Reads the fingerprint of every profile's public key file, off the window's thread.
    pub(in crate::settings) fn probe_fingerprints(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<(String, String)> = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .filter_map(|i| {
                let path = i.ssh.as_ref()?.public_key_path.clone()?;
                Some((i.id.clone(), path))
            })
            .collect();
        if paths.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    paths
                        .into_iter()
                        .filter_map(|(id, path)| Some((id, ssh_io::fingerprint_of_file(&path)?)))
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.extras.integrations.fingerprints.extend(found);
                this.rebuild(cx);
            });
        })
        .detach();
    }
}
