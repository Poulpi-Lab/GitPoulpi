//! Chinese, Japanese and Korean text: which font draws it, and the one that can be downloaded for it.
//!
//! The bundled fonts have no CJK glyph. Left to itself each platform picks a font per run of text, so the
//! punctuation and the characters of one label could come from two fonts, or from the wrong region (Han
//! characters are drawn differently in China, Japan and Korea). In those three languages the window names
//! the fonts to try, in order ([`families`]), as the text's fallbacks: they only draw what the chosen font
//! does not have, so a font set in Settings always comes first. In the other languages nothing changes.
//!
//! How the names reach the text: the root element of the window carries them ([`WindowFallbacks`]) and
//! every element inherits them. A tooltip and a carried copy are drawn outside the root: they set them
//! themselves ([`with_fallbacks`]).
//!
//! One font per language can be downloaded ([`file`] says what is fetched and how it is checked), whatever the
//! computer has: it is known to draw the language well. Once there it comes before the system's names, still
//! behind a font set in Settings. The window offers it once, over the Log ([`ui`]). What the pinned toolkit
//! allows for that file:
//! - Linux looks fallbacks up among the fonts added at run time too: the font is the first fallback.
//! - Windows and macOS look them up among the system's fonts only: there the file becomes the window's
//!   family in place of the built-in one (it has Latin letters too), never in place of a family set in
//!   Settings, and never for code, where the system's names still draw the language.
//! - No platform can take a font back: a removed one is no longer named, and is gone from memory at the
//!   next start.

pub mod file;
pub mod ui;

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_hosting::http::HttpTransport;
use gitpoulpi_i18n::Lang;
use gpui_kit::{App, FontFallbacks, IntoElement, Styled, Window};

use file::Spec;

/// The regional form of the characters a language wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Script {
    Sc,
    Jp,
    Kr,
}

impl Script {
    pub const ALL: [Script; 3] = [Script::Sc, Script::Jp, Script::Kr];

    /// What `lang` needs beyond the bundled fonts.
    pub fn of(lang: Lang) -> Option<Self> {
        match lang {
            Lang::ZhCn => Some(Script::Sc),
            Lang::Ja => Some(Script::Jp),
            Lang::Ko => Some(Script::Kr),
            _ => None,
        }
    }

    pub fn lang(self) -> Lang {
        match self {
            Script::Sc => Lang::ZhCn,
            Script::Jp => Lang::Ja,
            Script::Kr => Lang::Ko,
        }
    }

    /// The language's name while its own ([`Lang::native_name`]) cannot be read.
    fn english_name(self) -> &'static str {
        match self {
            Script::Sc => "Simplified Chinese",
            Script::Jp => "Japanese",
            Script::Kr => "Korean",
        }
    }

    /// A character every font of the script has, and no other font.
    fn sample(self) -> char {
        match self {
            Script::Sc => '简',
            Script::Jp => 'あ',
            Script::Kr => '한',
        }
    }
}

/// The system the names are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

impl Os {
    pub const HERE: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    };
}

/// The families that draw `script` on `os`, best first: the system's own interface font, then the usual
/// ones. Sources of the names: Microsoft's font list of Windows 11, Apple's system font list, fontconfig's
/// `65-nonlatin.conf` and the name tables of the distributions' packages. A font without Latin letters
/// (Droid Sans Fallback) is left out: the Linux text system refuses it as a named fallback.
pub fn families(script: Script, os: Os) -> &'static [&'static str] {
    match (os, script) {
        (Os::Windows, Script::Sc) => &[
            "Microsoft YaHei UI",
            "Microsoft YaHei",
            "Noto Sans SC",
            "DengXian",
            "SimHei",
            "SimSun",
        ],
        (Os::Windows, Script::Jp) => &[
            "Yu Gothic UI",
            "Meiryo UI",
            "Yu Gothic",
            "Meiryo",
            "Noto Sans JP",
            "MS UI Gothic",
        ],
        (Os::Windows, Script::Kr) => &["Malgun Gothic", "Noto Sans KR", "Gulim", "Dotum"],
        (Os::Macos, Script::Sc) => &["PingFang SC", "Hiragino Sans GB", "Heiti SC"],
        (Os::Macos, Script::Jp) => &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
        (Os::Macos, Script::Kr) => &["Apple SD Gothic Neo"],
        (Os::Linux, Script::Sc) => &[
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "Source Han Sans CN",
            "WenQuanYi Micro Hei",
            "WenQuanYi Zen Hei",
        ],
        (Os::Linux, Script::Jp) => &[
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Source Han Sans",
            "Source Han Sans JP",
            "IPAexGothic",
            "IPAGothic",
            "VL Gothic",
        ],
        (Os::Linux, Script::Kr) => &[
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "Source Han Sans K",
            "Source Han Sans KR",
            "NanumGothic",
            "Baekmuk Dotum",
        ],
    }
}

/// The names given as fallbacks: the downloaded font, then the installed ones in order (`None`: the text
/// system lists nothing, every name is given).
fn chain(
    script: Script,
    os: Os,
    present: Option<&[&'static str]>,
    downloaded: Option<&'static str>,
) -> Vec<String> {
    let system = present.unwrap_or(families(script, os)).iter().copied();
    downloaded
        .into_iter()
        .chain(system.filter(|n| Some(*n) != downloaded))
        .map(str::to_string)
        .collect()
}

#[derive(Default)]
struct State {
    /// Where the fonts are kept; `None` (no data folder): nothing is offered.
    dir: Option<PathBuf>,
    /// Per script, which of its families the system has. Read before a font of ours is added; `None` when
    /// the text system lists no font at all (the tests'): nothing is known, so nothing is offered.
    present: BTreeMap<Script, Option<Vec<&'static str>>>,
    /// The Interface font set in Settings, when it draws the current script itself.
    user_font: Option<String>,
    /// The Interface font is one set in Settings, whatever it draws.
    ui_set: bool,
    /// The files in the folder, as this process knows them.
    files: BTreeSet<Script>,
    /// The scripts whose file was looked at.
    looked: BTreeSet<Script>,
    /// Files that are not the pinned ones: not used, only to be removed.
    refused: BTreeSet<Script>,
    /// Files checked, added to the text system and in use.
    loaded: BTreeSet<Script>,
    /// Files the text system holds (it cannot give one back).
    registered: BTreeSet<Script>,
    declined: BTreeSet<Script>,
    busy: Option<Script>,
    /// Nothing on this computer draws the current script, not even what the platform picks by itself: every
    /// text in it is empty boxes, so what is said about the font is said in English.
    unreadable: bool,
    /// The offer in words, made when the fonts or the language changed (a frame only copies it).
    offer: Option<ui::Offer>,
    /// The first look at the settings is over: reading a font no longer holds the window.
    started: bool,
    fallbacks: BTreeMap<Script, Option<FontFallbacks>>,
}

/// What a test puts in place of the machine and the network.
#[derive(Default)]
struct Stand {
    transport: Option<Arc<dyn HttpTransport>>,
    specs: BTreeMap<Script, Spec>,
    /// The font list is a test's: the text system is not asked about single names.
    listed: bool,
    /// The test's machine draws no CJK character at all.
    unreadable: bool,
}

// The window's thread owns all of it, as it owns the areas' fonts (`fonts`).
thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    static STAND: RefCell<Stand> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with_borrow_mut(f)
}

/// The script of the language in force.
pub fn current() -> Option<Script> {
    Script::of(gitpoulpi_i18n::current())
}

fn spec(script: Script) -> Spec {
    STAND
        .with_borrow(|s| s.specs.get(&script).cloned())
        .unwrap_or_else(|| Spec::of(script))
}

/// At start, before the settings are published: the folder, what is in it, what was refused.
pub fn open(cx: &App) {
    let dir = crate::prefs::PrefsStore::get(cx)
        .paths()
        .map(|p| p.data_dir().join("fonts"));
    let files = dir
        .as_deref()
        .map(|d| {
            Script::ALL
                .into_iter()
                .filter(|s| spec(*s).path(d).is_file())
                .collect()
        })
        .unwrap_or_default();
    let declined = dir.as_deref().map(ui::read_declined).unwrap_or_default();
    with(|s| {
        *s = State {
            dir,
            files,
            declined,
            ..State::default()
        }
    });
}

/// Follows the language, the installed fonts and the Interface font. Called with the theme's fonts
/// (`zoom::sync_theme`), so after every change of one of them.
pub fn sync(cx: &mut App) {
    crate::fonts::read_installed(cx);
    let first = with(|s| !std::mem::replace(&mut s.started, true));
    let Some(script) = current() else { return };
    if !with(|s| s.present.contains_key(&script)) {
        let present = present(script, cx);
        with(|s| {
            s.present.insert(script, present);
            s.fallbacks.remove(&script);
        });
    }
    let user_font = user_font(script, cx);
    let ui_set = ui_family(cx).is_some();
    let dir = with(|s| {
        s.user_font = user_font;
        s.ui_set = ui_set;
        (s.files.contains(&script) && s.looked.insert(script))
            .then(|| s.dir.clone())
            .flatten()
    });
    if let (true, Some(dir)) = (first, &dir) {
        // Before the first window: the first frame is drawn in the right font.
        adopt(script, file::read(dir, &spec(script)), cx);
    }
    let unreadable = !drawable(script, cx);
    with(|s| s.unreadable = unreadable);
    let offer = ui::words(script);
    with(|s| s.offer = Some(offer));
    let Some(dir) = dir.filter(|_| !first) else {
        return;
    };
    let spec = spec(script);
    cx.spawn(async move |cx| {
        let bytes = cx
            .background_executor()
            .spawn(async move { file::read(&dir, &spec) })
            .await;
        cx.update(|cx| {
            if adopt(script, bytes, cx) {
                apply(cx);
            }
        });
    })
    .detach();
}

/// Puts what was read from the folder in use; nothing read (not the pinned file) is noted as such.
fn adopt(script: Script, bytes: Option<Vec<u8>>, cx: &App) -> bool {
    let used = bytes.is_some_and(|bytes| register(script, bytes, cx));
    if !used {
        with(|s| s.refused.insert(script));
    }
    used
}

/// Whether a character of `script` gets a glyph, from the fonts named or from any other the platform finds.
fn drawable(script: Script, cx: &App) -> bool {
    if STAND.with_borrow(|s| s.unreadable) {
        return with(|s| s.loaded.contains(&script) || s.user_font.is_some());
    }
    let text = script.sample().to_string();
    let run = gpui_kit::TextRun {
        len: text.len(),
        font: gpui_kit::Font {
            fallbacks: fallbacks(),
            ..gpui_kit::font(stand_in().unwrap_or(crate::fonts::UI_FAMILY))
        },
        color: gpui_kit::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    gpui_kit::WindowTextSystem::new(cx.text_system().clone())
        .layout_line(text, gpui_kit::px(16.0), &[run], None)
        .runs
        .iter()
        .flat_map(|r| &r.glyphs)
        .all(|g| g.id.0 != 0)
}

/// The families of `script` the system has.
fn present(script: Script, cx: &App) -> Option<Vec<&'static str>> {
    let installed = crate::fonts::installed();
    if installed.is_empty() {
        return None;
    }
    // Windows lists a family under its name in the user's language ("맑은 고딕"), and finds it by its
    // English one: a name that is not listed is asked for.
    let ask = cfg!(windows) && !STAND.with_borrow(|s| s.listed);
    let found = |name: &str| {
        let system = cx.text_system();
        system
            .get_font_for_id(system.resolve_font(&gpui_kit::font(name.to_string())))
            .is_some_and(|f| f.family.as_ref() == name)
    };
    Some(
        families(script, Os::HERE)
            .iter()
            .copied()
            .filter(|f| installed.iter().any(|i| i == f) || (ask && found(f)))
            .collect(),
    )
}

/// The Interface font set in Settings, when it can be drawn.
fn ui_family(cx: &App) -> Option<String> {
    let family = crate::prefs::PrefsStore::get(cx)
        .ui()
        .area_font(gitpoulpi_config::FontArea::Ui)
        .family;
    (!family.is_empty() && crate::fonts::is_known(&family)).then_some(family)
}

/// The Interface font set in Settings, when it has the script's characters.
fn user_font(script: Script, cx: &App) -> Option<String> {
    let family = ui_family(cx).filter(|f| !crate::fonts::is_bundled(f))?;
    let system = cx.text_system();
    let id = system.resolve_font(&gpui_kit::font(family.clone()));
    let size = gpui_kit::px(16.0);
    let look = |c: char| {
        let shape = system.typographic_bounds(id, size, c).ok()?;
        Some((shape, system.advance(id, size, c).ok()?))
    };
    // Windows gives a character the font does not have the font's "missing" glyph, not an error: it then
    // looks like one no font has.
    let sample = look(script.sample());
    (sample.is_some() && sample != look('\u{10FFFF}')).then_some(family)
}

/// Gives a checked font to the text system and puts it in use.
fn register(script: Script, bytes: Vec<u8>, cx: &App) -> bool {
    if with(|s| s.registered.insert(script)) {
        if let Err(e) = cx.text_system().add_fonts(vec![Cow::Owned(bytes)]) {
            tracing::warn!(target: "desktop", "font not loaded: {e}");
            with(|s| s.registered.remove(&script));
            return false;
        }
    }
    with(|s| {
        s.loaded.insert(script);
        s.fallbacks.clear();
    });
    true
}

/// Draws everything again in the fonts as they are now.
fn apply(cx: &mut App) {
    with(|s| s.fallbacks.clear());
    crate::zoom::sync_theme(cx);
    crate::prefs::PrefsStore::touch(cx);
}

/// The fallback fonts of the text, in the language in force; `None` leaves it to the platform.
pub fn fallbacks() -> Option<FontFallbacks> {
    let script = current()?;
    with(|s| {
        let State {
            fallbacks,
            present,
            loaded,
            ..
        } = s;
        fallbacks
            .entry(script)
            .or_insert_with(|| {
                let names = chain(
                    script,
                    Os::HERE,
                    present.get(&script).and_then(|p| p.as_deref()),
                    loaded.contains(&script).then(|| spec(script).family),
                );
                (!names.is_empty()).then(|| FontFallbacks::from_fonts(names))
            })
            .clone()
    })
}

/// The downloaded family that stands in for the built-in one, where the platform cannot use it as a
/// fallback.
pub fn stand_in() -> Option<&'static str> {
    let script = current()?;
    with(|s| stands_in(Os::HERE, s.loaded.contains(&script))).then(|| spec(script).family)
}

fn stands_in(os: Os, loaded: bool) -> bool {
    os != Os::Linux && loaded
}

/// Whether the downloaded font draws the interface's text: as a fallback behind any font, or, where it can
/// only stand in for the built-in family, while no other one is set (`ui_set`).
fn draws_interface(os: Os, ui_set: bool) -> bool {
    os == Os::Linux || !ui_set
}

/// The downloaded families in use, for the Settings list of families.
pub fn loaded_families() -> Vec<String> {
    let loaded = with(|s| s.loaded.clone());
    loaded
        .into_iter()
        .map(|s| spec(s).family.to_string())
        .collect()
}

/// Whether the font of `script` can be downloaded: a folder for it, no file yet, and the machine's fonts known.
fn downloadable(s: &State, script: Script) -> bool {
    s.dir.is_some() && !s.files.contains(&script) && matches!(s.present.get(&script), Some(Some(_)))
}

/// `el` with the fallback fonts: for what is drawn outside the window's root element.
pub fn with_fallbacks<E: Styled>(mut el: E) -> E {
    if let Some(f) = fallbacks() {
        el.style().text.font_fallbacks = Some(f);
    }
    el
}

/// Puts the fallback fonts on the root element of every window.
pub struct WindowFallbacks;

impl gpui_kit::Render for WindowFallbacks {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        gpui_kit::Empty.into_any_element()
    }
}

impl gpui_kit::base::RootPlugin for WindowFallbacks {
    fn style(&self, surface: &mut gpui_kit::Stateful<gpui_kit::Div>, _: &mut Window, _: &mut App) {
        surface.style().text.font_fallbacks = fallbacks();
    }
}

/// Once, before the first window.
pub fn init(cx: &mut App) {
    gpui_kit::base::Root::register_plugin::<WindowFallbacks>(cx, |_, _| WindowFallbacks);
}

/// For the tests: the fonts the machine has, in place of the text system's list. Before `app::init`.
#[doc(hidden)]
pub fn stand_for_installed(names: &[&str]) {
    STAND.with_borrow_mut(|s| s.listed = true);
    crate::fonts::set_installed(names.iter().map(|n| n.to_string()).collect());
}

/// For the tests: no font of the machine has a CJK character.
#[doc(hidden)]
pub fn stand_for_unreadable() {
    STAND.with_borrow_mut(|s| s.unreadable = true);
}

/// For the tests: the network, and what the pinned file of `script` is.
#[doc(hidden)]
pub fn stand_for_download(script: Script, spec: Spec, transport: Arc<dyn HttpTransport>) {
    STAND.with_borrow_mut(|s| {
        s.specs.insert(script, spec);
        s.transport = Some(transport);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_languages_have_a_chain() {
        let with_script: Vec<Lang> = gitpoulpi_i18n::SHIPPED
            .iter()
            .copied()
            .filter(|l| Script::of(*l).is_some())
            .collect();
        assert_eq!(with_script.len(), 3, "{with_script:?}");
        for script in Script::ALL {
            assert_eq!(Script::of(script.lang()), Some(script));
        }
        for lang in gitpoulpi_i18n::SHIPPED.iter().copied() {
            let _lang = gitpoulpi_i18n::override_lang(lang);
            assert_eq!(
                fallbacks().is_some(),
                Script::of(lang).is_some(),
                "{lang:?}"
            );
        }
    }

    /// A chain never names a font of another region: no Japanese font in Chinese text.
    #[test]
    fn each_language_gets_its_own_regional_fonts_on_every_system() {
        for os in [Os::Windows, Os::Macos, Os::Linux] {
            for script in Script::ALL {
                let names = families(script, os);
                assert!(!names.is_empty());
                for other in Script::ALL.into_iter().filter(|o| *o != script) {
                    assert!(
                        names.iter().all(|n| !families(other, os).contains(n)),
                        "{os:?} {script:?} shares a font with {other:?}"
                    );
                }
            }
        }
        assert_eq!(families(Script::Sc, Os::Windows)[0], "Microsoft YaHei UI");
        assert_eq!(families(Script::Jp, Os::Windows)[0], "Yu Gothic UI");
        assert_eq!(families(Script::Kr, Os::Windows)[0], "Malgun Gothic");
        assert_eq!(families(Script::Sc, Os::Macos)[0], "PingFang SC");
        assert_eq!(families(Script::Jp, Os::Macos)[0], "Hiragino Sans");
        assert_eq!(families(Script::Kr, Os::Macos)[0], "Apple SD Gothic Neo");
        assert_eq!(families(Script::Sc, Os::Linux)[0], "Noto Sans CJK SC");
        assert_eq!(families(Script::Jp, Os::Linux)[0], "Noto Sans CJK JP");
        assert_eq!(families(Script::Kr, Os::Linux)[0], "Noto Sans CJK KR");
    }

    #[test]
    fn the_chain_is_the_downloaded_font_then_the_installed_ones() {
        let installed = ["Source Han Sans CN", "WenQuanYi Zen Hei"];
        assert_eq!(
            chain(Script::Sc, Os::Linux, Some(&installed), None),
            installed
        );
        assert_eq!(
            chain(
                Script::Sc,
                Os::Linux,
                Some(&installed),
                Some("Noto Sans SC")
            ),
            ["Noto Sans SC", "Source Han Sans CN", "WenQuanYi Zen Hei"],
            "the downloaded font comes first"
        );
        assert_eq!(
            chain(
                Script::Sc,
                Os::Linux,
                Some(&["Noto Sans CJK SC", "Noto Sans SC"]),
                Some("Noto Sans SC")
            ),
            ["Noto Sans SC", "Noto Sans CJK SC"]
        );
        assert!(chain(Script::Sc, Os::Linux, Some(&[]), None).is_empty());
        assert_eq!(
            chain(Script::Kr, Os::Macos, None, None),
            ["Apple SD Gothic Neo"],
            "a text system that lists nothing gets every name"
        );
    }

    #[test]
    fn the_downloaded_font_replaces_the_built_in_one_only_where_it_cannot_be_a_fallback() {
        assert!(stands_in(Os::Windows, true));
        assert!(stands_in(Os::Macos, true));
        assert!(!stands_in(Os::Linux, true));
        assert!(!stands_in(Os::Windows, false));
        // Behind a Latin font set in Settings it draws nothing there: the system's font does.
        assert!(!draws_interface(Os::Windows, true));
        assert!(draws_interface(Os::Windows, false));
        assert!(draws_interface(Os::Linux, true));
    }
}
