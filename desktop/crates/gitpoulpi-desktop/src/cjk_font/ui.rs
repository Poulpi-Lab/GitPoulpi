//! The download's faces: the rows under the Language in Settings and the palette's `Fonts:` rows, both
//! running the same two actions ([`Act`]). They exist only while the interface is in Chinese, Japanese or
//! Korean (chosen, or followed from the system); nothing is ever offered unasked.
//!
//! On a computer where no font at all draws the language, all of it is said in English ([`say`]): it would
//! else be made of the empty boxes it is there to end.

use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_core::fuzzy::{score, Anchor};
use gitpoulpi_hosting::http::HttpTransport;
use gitpoulpi_i18n::msg::{cjk_font as t, launcher};
use gitpoulpi_i18n::{with_lang, Lang};
use gitpoulpi_ipc::JobState;
use gpui_kit::{App, SharedString};

use super::file::{self, FontError, Spec, HOST};
use super::State;
use super::{
    apply, current, downloadable, draws_interface, register, spec, with, Os, Script, STAND,
};
use crate::commands::picker::PickRow;
use crate::commands::status;
use crate::daemon::local_jobs;

/// What a button or a palette row does with the font of the interface's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Download,
    Remove,
}

/// The buttons' names in the Settings rows.
const DOWNLOAD: &str = "cjk-font-download";
const REMOVE: &str = "cjk-font-remove";

/// The action of a Settings button, when it is one of these.
pub fn act_of_button(name: &str) -> Option<Act> {
    match name {
        DOWNLOAD => Some(Act::Download),
        REMOVE => Some(Act::Remove),
        _ => None,
    }
}

fn unreadable() -> bool {
    with(|s| s.unreadable && s.script.is_some())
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
pub fn run(act: Act, cx: &mut App) {
    match act {
        Act::Download => download(cx),
        Act::Remove => remove(cx),
    }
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
    // The Settings row says the download runs.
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

fn remove(cx: &mut App) {
    let Some(script) = current() else { return };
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
    apply(cx);
    tell(cx, || t::removed(spec.family));
}

// -- Settings and the palette --

/// The script of the interface's language, when there is something to show for it.
fn listed() -> Option<Script> {
    with(|s| {
        let now = s.script?;
        (s.files.contains(&now) || downloadable(s, now)).then_some(now)
    })
}

/// The rows under the Language setting: which font draws the language now, then the button that downloads
/// or removes its own, with what it is for. None in the other languages.
pub fn settings_rows() -> Vec<Row> {
    listed().map_or_else(Vec::new, |script| say(|| rows_of(script)))
}

fn rows_of(script: Script) -> Vec<Row> {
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
    let font = font.unwrap_or_else(|| t::NONE_FOUND.get().to_string());
    let button = if has_file {
        Btn::new(launcher::FOLDER_MENU_REMOVE.get(), Action::Host(REMOVE))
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
    vec![
        Row::plain(&t::in_use(language), Control::Info(font), Target::None),
        row,
    ]
}

/// The palette's rows matching `query`: download (dimmed with its reason once the font is there), and
/// removal while it is. None in the other languages.
pub fn palette_rows(query: &str) -> Vec<PickRow> {
    listed().map_or_else(Vec::new, |script| say(|| commands_of(script, query)))
}

fn commands_of(script: Script, query: &str) -> Vec<PickRow> {
    let q = query.trim().to_lowercase();
    let language = name(script);
    let mut rows = vec![(
        t::cmd_download(language),
        "Fonts: Download",
        Act::Download,
        why_not(script),
    )];
    if with(|s| s.files.contains(&script)) {
        rows.push((t::cmd_remove(language), "Fonts: Remove", Act::Remove, None));
    }
    rows.into_iter()
        .filter(|(label, english, ..)| {
            q.is_empty()
                || [label.as_str(), english]
                    .iter()
                    .any(|text| score(text, &q, Anchor::Whole).is_some())
        })
        .map(|(label, _, act, why)| PickRow {
            label: label.into(),
            shortcut: SharedString::default(),
            dim: why.is_some(),
            rule_above: false,
            reason: why.map(Into::into),
            run: Rc::new(move |_, cx| run(act, cx)),
        })
        .collect()
}
