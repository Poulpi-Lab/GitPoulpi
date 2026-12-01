//! The per-profile SSH key of the Integrations page (ADR-0008): generate a key in process (and add its
//! public half to the provider), attach an existing private key, remove the key from the profile or
//! delete it with its files. The IO is `gitpoulpi_link::integrations_ssh`, run off the window's thread
//! over the page's token store and transport, so a test never opens a socket or touches the real
//! keychain; keys are written under `~/.ssh` (a test installs another folder with [`install_dir`]).
//! A private key is never read or shown: only its path and the fingerprint of the public file.

use std::path::PathBuf;

use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::{Integration, SshMode};
use gitpoulpi_i18n::msg::{integrations as msg, integrations_ssh as io_msg};
use gitpoulpi_link::integrations_ssh::{self as ssh_io, GenerateRequest, SshOutcome};
use gpui_kit::{App, Context, Global, Window};

use super::check;
use super::rows::{
    Facts, HEAD_KEY, SSH_GO_KEY, SSH_JOB_KEY, SSH_KEY, SSH_PATH_KEY, SSH_TITLE_KEY, SSH_UPLOAD_KEY,
    SSH_USE_KEY,
};
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog;
use crate::prefs::PrefsStore;
use crate::settings::model::Item;
use crate::settings::view::SettingsView;

/// The button names (`Action::Host`).
pub const MODE_DEFAULT: &str = "ssh_key.mode_default";
pub const MODE_GENERATE: &str = "ssh_key.mode_generate";
pub const MODE_CUSTOM: &str = "ssh_key.mode_custom";
pub const GO: &str = "ssh_key.go";
pub const USE: &str = "ssh_key.use";
pub const BROWSE: &str = "ssh_key.browse";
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

/// The rows of the SSH section of `i`, as the terminal UI's: the heading, the running job, then the
/// attached key's lines and its Remove / Delete buttons, or the choice (default key, generate one, use
/// a file) with the fields of the picked way.
pub fn items(i: &Integration, facts: &Facts) -> Vec<Item> {
    let key = |row: Row| Item {
        row,
        key: Some(format!("{SSH_KEY}{}", i.id)),
    };
    let own = |prefix: &str, row: Row| Item {
        row,
        key: Some(format!("{prefix}{}", i.id)),
    };
    let host = i.host().unwrap_or_else(|| i.id.clone());
    let busy = facts.ssh_job.as_ref().filter(|(id, _)| *id == i.id);
    let mut out = vec![Item {
        row: Row::heading(msg::SSH_HEADING.get()),
        key: Some(format!("{HEAD_KEY}ssh:{}", i.id)),
    }];
    if let Some((_, what)) = busy {
        out.push(own(
            SSH_JOB_KEY,
            Row::plain(
                &format!("{what}\u{2026}"),
                Control::Info(String::new()),
                Target::None,
            ),
        ));
    }
    let has_key = i
        .ssh
        .as_ref()
        .is_some_and(|s| s.mode != SshMode::Default && s.private_key_path.is_some());
    if has_key {
        let mut buttons = vec![
            Btn::new(msg::SSH_REMOVE.get(), Action::Host(REMOVE)),
            Btn::new(msg::DELETE.get(), Action::Host(DELETE)),
        ];
        if busy.is_some() {
            for b in &mut buttons {
                b.enabled = false;
            }
        }
        out.push(key(Row::buttons("", buttons)));
        return out;
    }
    out.push(key(Row::buttons(
        "",
        vec![
            Btn::new(msg::RADIO_DEFAULT.get(), Action::Host(MODE_DEFAULT)),
            Btn::new(msg::RADIO_GENERATE.get(), Action::Host(MODE_GENERATE)),
            Btn::new(msg::RADIO_CUSTOM.get(), Action::Host(MODE_CUSTOM)),
        ],
    )));
    match facts
        .ssh_mode
        .get(&i.id)
        .copied()
        .unwrap_or(SshMode::Default)
    {
        SshMode::Default => out.push(Item {
            row: Row::plain(
                msg::SSH_DEFAULT_NOTE.get(),
                Control::Info(String::new()),
                Target::None,
            ),
            key: None,
        }),
        SshMode::Generated => {
            out.push(own(
                SSH_TITLE_KEY,
                Row::plain(
                    msg::KEY_TITLE.get(),
                    Control::Text(facts.ssh_title.get(&i.id).cloned().unwrap_or_default()),
                    Target::None,
                )
                .with_placeholder(&gitpoulpi_hosting::ssh_key::profile_key_title(&host)),
            ));
            out.push(own(
                SSH_UPLOAD_KEY,
                Row::plain(
                    &msg::add_public_key(&host),
                    Control::Toggle(facts.ssh_upload.get(&i.id).copied().unwrap_or(true)),
                    Target::None,
                ),
            ));
            let mut go = Btn::new(msg::GENERATE_KEY.get(), Action::Host(GO));
            go.enabled = busy.is_none();
            out.push(own(SSH_GO_KEY, Row::buttons("", vec![go])));
        }
        SshMode::Custom => {
            let path = facts.ssh_path.get(&i.id).cloned().unwrap_or_default();
            out.push(own(
                SSH_PATH_KEY,
                Row::plain(
                    msg::PRIVATE_KEY_FILE.get(),
                    Control::Text(path.clone()),
                    Target::None,
                )
                .with_placeholder("~/.ssh/id_work"),
            ));
            let browse = Btn::new(msg::BROWSE.get(), Action::Host(BROWSE));
            let mut use_it = Btn::new(msg::USE_THIS_KEY.get(), Action::Host(USE));
            use_it.enabled = !path.trim().is_empty();
            out.push(own(SSH_USE_KEY, Row::buttons("", vec![browse, use_it])));
        }
    }
    out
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
        let f = &mut self.extras.integrations;
        match name {
            MODE_DEFAULT => {
                f.ssh_mode.insert(profile.id.clone(), SshMode::Default);
            }
            MODE_GENERATE => {
                f.ssh_mode.insert(profile.id.clone(), SshMode::Generated);
            }
            MODE_CUSTOM => {
                f.ssh_mode.insert(profile.id.clone(), SshMode::Custom);
            }
            GO => {
                let title = f.ssh_title.get(&profile.id).cloned().unwrap_or_default();
                let upload = f.ssh_upload.get(&profile.id).copied().unwrap_or(true);
                self.start_generate(profile, title, upload, cx);
            }
            USE => {
                let path = f.ssh_path.get(&profile.id).cloned().unwrap_or_default();
                if path.trim().is_empty() {
                    self.say(Notice::error(io_msg::CHOOSE_KEY_PATH.get()), cx);
                } else {
                    let id = profile.id.clone();
                    self.use_custom_key(id, path.trim().to_string(), cx);
                }
            }
            BROWSE => {
                let id = profile.id.clone();
                let start = f.ssh_path.get(&id).cloned().unwrap_or_default();
                let me = cx.entity().downgrade();
                form_dialog::choose_path_from(&start, false, window, cx, move |path, _w, cx| {
                    let _ = me.update(cx, |v, cx| {
                        v.extras
                            .integrations
                            .ssh_path
                            .insert(id.clone(), path.display().to_string());
                        v.rebuild(cx);
                    });
                });
            }
            REMOVE => self.start_remove(profile, false, cx),
            DELETE => self.ask_delete(profile, window, cx),
            _ => {}
        }
        self.rebuild(cx);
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
