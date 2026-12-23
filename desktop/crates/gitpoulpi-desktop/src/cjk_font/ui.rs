//! The download's faces: the offer over the Log, the row in Settings > Appearance > Fonts and the palette's
//! `Fonts:` rows, all running the same three actions ([`Act`]).
//!
//! The offer shows only while the interface is in Chinese, Japanese or Korean, until it is answered: it says
//! the font is optional where the computer has one for the language, recommended where it has none, and is
//! not made when the Interface font set in Settings draws the language. `No thanks` is kept per language in
//! `fonts-offer.json` of the data folder, and so is a removal: the offer never comes back by itself, the row
//! and the palette keep the download.
//!
//! On a computer where no font at all draws the language, all of it is said in English ([`say`]): the offer
//! would else be made of the empty boxes it is there to end.

use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_core::fuzzy::{score, Anchor};
use gitpoulpi_hosting::http::HttpTransport;
use gitpoulpi_i18n::msg::{cjk_font as t, launcher, settings_screen, settings_ui, updates};
use gitpoulpi_i18n::{with_lang, Lang};
use gitpoulpi_ipc::JobState;
use gpui_kit::{App, SharedString, Window};

use super::file::{self, FontError, Spec, HOST};
use super::State;
use super::{
    apply, current, downloadable, draws_interface, register, spec, with, Os, Script, STAND,
};
use crate::commands::picker::PickRow;
use crate::commands::status;
use crate::daemon::local_jobs;

/// What a button, a palette row or a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Download,
    /// Opens Settings on the font's row, which explains it in full.
    Details,
    Decline,
    Remove(Script),
}

/// The buttons' names in the Settings rows.
const DOWNLOAD: &str = "cjk-font-download";
const REMOVE: [&str; 3] = [
    "cjk-font-remove-sc",
    "cjk-font-remove-jp",
    "cjk-font-remove-kr",
];

/// The action of a Settings button, when it is one of these.
pub fn act_of_button(name: &str) -> Option<Act> {
    if name == DOWNLOAD {
        return Some(Act::Download);
    }
    let i = REMOVE.iter().position(|r| *r == name)?;
    Some(Act::Remove(Script::ALL[i]))
}

/// The offer in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What the font is for, then its size.
    pub text: String,
    /// The whole of it: the font in use, the one offered, where it comes from.
    pub tip: String,
    pub download: String,
    pub details: String,
    pub decline: String,
}

/// The offer of the font of `script`, whether or not there is one to make.
pub(super) fn words(script: Script) -> Offer {
    let f = spec(script);
    let (n, mb) = (f.family, f.megabytes());
    let installed = with(|s| in_use(s, script));
    say(|| {
        let (language, download) = (name(script), updates::BTN_DOWNLOAD.get().to_string());
        let (text, tip) = match installed {
            Some(font) => (
                t::offer_optional(language, mb),
                t::offer_optional_tip(language, font, n, mb, HOST),
            ),
            None => (t::offer(language, mb), t::offer_tip(language, n, mb, HOST)),
        };
        Offer {
            text,
            tip,
            download,
            details: t::BTN_DETAILS.get().to_string(),
            decline: t::BTN_DECLINE.get().to_string(),
        }
    })
}

/// The offer, while there is one to make.
pub fn offer() -> Option<Offer> {
    let script = current()?;
    with(|s| s.offer.clone().filter(|_| offered(s, script)))
}

fn offered(s: &State, script: Script) -> bool {
    downloadable(s, script)
        && s.user_font.is_none()
        && s.busy.is_none()
        && !s.declined.contains(&script)
}

fn unreadable() -> bool {
    with(|s| s.unreadable) && current().is_some()
}

/// Runs `f` in the interface's language, or in English while that one is empty boxes.
fn say<R>(f: impl FnOnce() -> R) -> R {
    if unreadable() {
        with_lang(Lang::En, f)
    } else {
        f()
    }
}

/// The language of `script` as it can be read now.
fn name(script: Script) -> &'static str {
    // Within `say` the language in force is English: the state tells, not the language.
    if with(|s| s.unreadable) {
        script.english_name()
    } else {
        script.lang().native_name()
    }
}

/// Runs `act` and says what came of it on the status line.
pub fn run(act: Act, window: &mut Window, cx: &mut App) {
    match act {
        Act::Download => download(cx),
        Act::Details => details(window, cx),
        Act::Decline => decline(cx),
        Act::Remove(script) => remove(script, cx),
    }
}

/// Opens Settings on the row that explains the current language's font.
fn details(window: &mut Window, cx: &mut App) {
    let Some(key) = settings_rows()
        .iter()
        .find(|r| matches!(r.control, Control::Buttons(_)))
        .map(crate::settings::model::own_key)
    else {
        return;
    };
    let view = crate::settings::open(None, window, cx);
    window.defer(cx, move |window, cx| {
        view.update(cx, |v, cx| v.select_key(&key, window, cx));
    });
}

/// Shows `text` on the status line, in the language that can be read.
fn tell(cx: &mut App, text: impl FnOnce() -> String) {
    let text = say(text);
    status::set(cx, text);
}

/// Why the font cannot be downloaded now: it is there, or on its way.
fn why_not(script: Script) -> Option<String> {
    let family = spec(script).family;
    with(|s| {
        if s.busy.is_some() {
            return Some(t::busy(family));
        }
        s.files.contains(&script).then(|| {
            if s.refused.contains(&script) {
                t::WRONG_FILE.get().to_string()
            } else {
                t::done(family)
            }
        })
    })
}

/// The font that draws `script` now: the one set in Settings, the downloaded one, the system's.
fn in_use(s: &State, script: Script) -> Option<String> {
    let system = || s.present.get(&script)?.as_ref()?.first().copied();
    s.user_font.clone().or_else(|| {
        let own = s.loaded.contains(&script) && draws_interface(Os::HERE, s.ui_set);
        let own = own.then(|| spec(script).family);
        own.or_else(system).map(str::to_string)
    })
}

fn download(cx: &mut App) {
    let Some(script) = current() else { return };
    let dir = with(|s| {
        (downloadable(s, script) && s.busy.is_none())
            .then(|| s.dir.clone())
            .flatten()
    });
    let Some(dir) = dir else {
        if let Some(why) = say(|| why_not(script)) {
            status::set(cx, why);
        }
        return;
    };
    let spec = spec(script);
    let family = spec.family;
    with(|s| s.busy = Some(script));
    let cancel = Arc::new(AtomicBool::new(false));
    let job = {
        let cancel = cancel.clone();
        local_jobs::start(
            say(|| t::downloading(family, 0)),
            Arc::new(move || cancel.store(true, Ordering::SeqCst)),
        )
    };
    tell(cx, || t::busy(family));
    let stand = STAND.with_borrow(|s| s.transport.clone());
    let english = unreadable();
    let (tx, rx) = tokio::sync::oneshot::channel();
    // A thread of its own: the client needs a runtime, and a slow download holds no shared worker.
    std::thread::spawn(move || {
        let shown = AtomicU64::new(0);
        let progress = |done: u64| {
            let percent = done * 100 / spec.size.max(1);
            if shown.swap(percent, Ordering::SeqCst) != percent {
                let label = || t::downloading(family, percent);
                let label = if english {
                    with_lang(Lang::En, label)
                } else {
                    label()
                };
                local_jobs::relabel(job, label);
            }
        };
        let _ = tx.send(fetch(stand, &dir, &spec, &cancel, &progress));
    });
    cx.spawn(async move |cx| {
        let got = rx
            .await
            .unwrap_or_else(|_| Err(FontError::Network(String::new())));
        cx.update(|cx| finished(script, job, got, cx));
    })
    .detach();
    // The offer goes away and the Settings row says the download runs.
    crate::prefs::PrefsStore::touch(cx);
}

fn fetch(
    stand: Option<Arc<dyn HttpTransport>>,
    dir: &Path,
    spec: &Spec,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<Vec<u8>, FontError> {
    let net = |e: String| FontError::Network(e);
    let transport = match stand {
        Some(t) => t,
        None => Arc::new(
            gitpoulpi_hosting::ReqwestTransport::new()
                .map_err(|e| net(e.to_string()))?
                .with_download_hosts(vec![HOST.to_string()]),
        ),
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| net(e.to_string()))?
        .block_on(file::install(
            transport.as_ref(),
            dir,
            spec,
            cancel,
            progress,
        ))
}

fn finished(script: Script, job: u64, got: Result<Vec<u8>, FontError>, cx: &mut App) {
    let family = spec(script).family;
    with(|s| s.busy = None);
    let got = got.and_then(|bytes| {
        with(|s| {
            s.files.insert(script);
            s.looked.insert(script);
        });
        register(script, bytes, cx)
            .then_some(())
            .ok_or(FontError::WrongFile)
    });
    // First: a font that came makes the language readable.
    apply(cx);
    match got {
        Ok(()) => {
            local_jobs::finish(job, JobState::Done, None);
            tell(cx, || t::done(family));
        }
        Err(FontError::Canceled) => local_jobs::finish(job, JobState::Canceled, None),
        Err(e) => {
            let line = say(|| match e {
                FontError::WrongFile | FontError::Canceled => {
                    t::failed(family, t::WRONG_FILE.get())
                }
                FontError::Network(why) | FontError::Disk(why) => t::failed(family, why),
            });
            local_jobs::finish(job, JobState::Failed, Some(line.clone()));
            status::set_error(cx, line);
        }
    }
}

fn decline(cx: &mut App) {
    let Some(script) = current() else { return };
    refuse(script);
    tell(cx, || {
        t::declined(format!(
            "{} > {} > {}",
            settings_screen::PREFERENCES.get(),
            settings_screen::SECTION_UI.get(),
            settings_ui::FONTS.get()
        ))
    });
    crate::prefs::PrefsStore::touch(cx);
}

fn remove(script: Script, cx: &mut App) {
    let spec = spec(script);
    let Some(dir) = with(|s| s.dir.clone()) else {
        return;
    };
    if let Err(e) = file::remove(&dir, &spec) {
        let line = say(|| t::not_removed(spec.family, e));
        status::set_error(cx, line);
        return;
    }
    with(|s| {
        s.files.remove(&script);
        s.loaded.remove(&script);
        s.refused.remove(&script);
    });
    refuse(script);
    apply(cx);
    tell(cx, || t::removed(spec.family));
}

// -- the refusals --

/// The refusals' file, beside the fonts' folder `dir`.
fn declined_file(dir: &Path) -> std::path::PathBuf {
    dir.with_file_name("fonts-offer.json")
}

/// The languages the offer was refused for (none when the file is missing or cannot be read).
pub(super) fn read_declined(dir: &Path) -> BTreeSet<Script> {
    let Ok(text) = std::fs::read_to_string(declined_file(dir)) else {
        return BTreeSet::new();
    };
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    Script::ALL
        .into_iter()
        .filter(|s| {
            value["declined"]
                .as_array()
                .is_some_and(|l| l.iter().any(|v| v == s.lang().code()))
        })
        .collect()
}

/// Remembers that `script` is not to be offered again.
fn refuse(script: Script) {
    let (dir, all) = with(|s| {
        s.declined.insert(script);
        (s.dir.clone(), s.declined.clone())
    });
    let Some(dir) = dir else { return };
    let codes: Vec<&str> = all.iter().map(|s| s.lang().code()).collect();
    let path = declined_file(&dir);
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            let text = serde_json::json!({ "declined": codes }).to_string();
            std::fs::write(&path, text)
        });
    if let Err(e) = written {
        tracing::warn!(target: "desktop", "{}: {e}", path.display());
    }
}

// -- Settings and the palette --

/// The scripts that have a row: the language's own, and any whose file is in the folder.
fn listed() -> Vec<Script> {
    let now = current();
    with(|s| {
        Script::ALL
            .into_iter()
            .filter(|x| s.files.contains(x) || (now == Some(*x) && downloadable(s, *x)))
            .collect()
    })
}

/// The rows at the end of Settings > Appearance > Fonts: which font draws the language now, then the button
/// that downloads or removes its own, with what it is for.
pub fn settings_rows() -> Vec<Row> {
    let (scripts, now) = (listed(), current());
    say(|| {
        scripts
            .into_iter()
            .flat_map(|script| rows_of(script, now))
            .collect()
    })
}

fn rows_of(script: Script, now: Option<Script>) -> Vec<Row> {
    let f = spec(script);
    let language = name(script);
    let (has_file, refused, busy, font, dir) = with(|s| {
        (
            s.files.contains(&script),
            s.refused.contains(&script),
            s.busy.is_some(),
            in_use(s, script),
            s.dir.clone(),
        )
    });
    let mut rows = Vec::new();
    // A file kept for another language than the interface's is not in use: it can only be removed.
    if now == Some(script) {
        let font = font.unwrap_or_else(|| t::NONE_FOUND.get().to_string());
        rows.push(Row::plain(
            &t::in_use(language),
            Control::Info(font),
            Target::None,
        ));
    }
    let button = if has_file {
        let i = Script::ALL.iter().position(|s| *s == script).unwrap_or(0);
        Btn::new(launcher::FOLDER_MENU_REMOVE.get(), Action::Host(REMOVE[i]))
    } else {
        Btn::new(&t::btn_download_size(f.megabytes()), Action::Host(DOWNLOAD))
    };
    let folder = dir.map(|d| d.display().to_string()).unwrap_or_default();
    let mut row = Row::buttons(&t::row(language), vec![button]).with_help(&t::row_help(
        language,
        f.family,
        f.megabytes(),
        HOST,
        folder,
    ));
    if refused {
        row = row.with_warning(t::WRONG_FILE.get());
    } else if busy && !has_file {
        row = row.coming(&t::busy(f.family));
    }
    rows.push(row);
    rows
}

/// The palette's rows matching `query`: download (dimmed with its reason once the font is there), the
/// row in Settings, the offer's `No thanks`, and one removal per file.
pub fn palette_rows(query: &str) -> Vec<PickRow> {
    let scripts = listed();
    if scripts.is_empty() {
        return Vec::new();
    }
    let now = current();
    say(|| commands_of(scripts, now, query))
}

/// `now`: the script of the interface's language.
fn commands_of(scripts: Vec<Script>, now: Option<Script>, query: &str) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    let offered = with(|s| now.is_some_and(|x| offered(s, x)));
    let mut rows: Vec<(String, String, Act, Option<String>)> = Vec::new();
    for script in scripts {
        let mut push = |m: fn(&'static str) -> String, english: &str, act, why| {
            rows.push((m(name(script)), english.to_string(), act, why));
        };
        if now == Some(script) {
            let why = why_not(script);
            push(t::cmd_download, "Fonts: Download", Act::Download, why);
            push(t::cmd_details, "Fonts: Details", Act::Details, None);
            if offered {
                push(t::cmd_decline, "Fonts: Hide", Act::Decline, None);
            }
        }
        if with(|s| s.files.contains(&script)) {
            push(t::cmd_remove, "Fonts: Remove", Act::Remove(script), None);
        }
    }
    rows.into_iter()
        .filter(|(label, english, ..)| {
            q.is_empty()
                || [label, english]
                    .iter()
                    .any(|text| score(text, &q, Anchor::Whole).is_some())
        })
        .map(|(label, _, act, why)| PickRow {
            label: label.into(),
            shortcut: SharedString::default(),
            dim: why.is_some(),
            rule_above: false,
            reason: why.map(Into::into),
            run: Rc::new(move |window, cx| run(act, window, cx)),
        })
        .collect()
}
