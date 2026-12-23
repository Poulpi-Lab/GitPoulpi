//! The fonts the window ships with. They are compiled into the binary and registered at startup, so
//! the look never depends on what the machine has installed. Licences: `desktop/THIRD-PARTY-NOTICES.md`.
//!
//! The text system draws a variable font at its default weight only, so every face is a static one of its
//! weight. None carries a `STAT` table: Windows then finds a face under another family than ours, and drew
//! the interface with the SemiBold face at every weight up to it. `scripts/adwaita-sans-static.py` makes
//! the four faces whose upstream has one.

use std::borrow::Cow;

use gpui_kit::App;

/// Family name of the UI font (Adwaita Sans, SIL OFL 1.1).
pub const UI_FAMILY: &str = "Adwaita Sans";
/// Family name of the monospace font (JetBrains Mono, SIL OFL 1.1).
pub const MONO_FAMILY: &str = "JetBrains Mono";

const FILES: &[&[u8]] = &[
    include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Italic.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Light.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Medium.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Bold.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Light.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-BoldItalic.ttf"),
];

/// Registers every bundled font with the text system. Call once, before the first window.
pub fn register(cx: &App) -> anyhow::Result<()> {
    let fonts: Vec<Cow<'static, [u8]>> = FILES.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    cx.text_system().add_fonts(fonts)?;
    Ok(())
}

pub use areas::{
    area, builtin_family, family_choices, installed, is_bundled, is_known, read_installed, scope,
    set_installed, sync, AreaFont,
};

/// The fonts of the window's parts (`desktop.ui.font_<area>_*`, [`FontArea`]): read from the settings
/// into the one UI thread's state whenever they are read again ([`sync`], beside the zoom), so every
/// painter reads its area's font without the settings at hand, as it reads the zoom.
///
/// How each area is applied:
/// - **Ui**: the theme's family (the window's root text), the root's weight, and the window's rem,
///   which every relative text size follows (`zoom::sync_window`).
/// - **Sidebar** and **Details**: a [`scope`] around the pane (the Details one around the details
///   block of the right pane, inside the Sidebar one): its family and weight, and a rem of its own, so
///   the pane's relative text sizes follow its size and not the window's.
/// - **Log**: explicit on the rows' cells and the headers (`panels::log::cell_text`).
/// - **Code**: the code views' text and row sizes ([`code_scale`]), family and weight.
///
/// [`FontArea`]: gitpoulpi_config::FontArea
mod areas {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use gitpoulpi_config::{FontArea, FontWeightPref};
    use gpui_kit::{
        AnyElement, App, Element, ElementId, FontWeight, GlobalElementId, InspectorElementId,
        IntoElement, LayoutId, Pixels, SharedString, TextStyleRefinement, Window,
    };

    /// One area's font as the window draws it: the family resolved (the built-in one for an empty
    /// family or one that is not installed), the size in logical pixels at 100 % zoom, the weight.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AreaFont {
        pub family: SharedString,
        pub size: f32,
        pub weight: FontWeight,
    }

    impl AreaFont {
        /// The size at the window's zoom.
        pub fn px(&self) -> Pixels {
            crate::zoom::zpx(self.size)
        }

        /// The area's size as a share of its built-in size (1.0 by default): what the area's fixed
        /// sizes (a code row's height) scale by.
        pub fn ratio(&self, area: FontArea) -> f32 {
            self.size / area.default_size() as f32
        }
    }

    thread_local! {
        static AREAS: RefCell<HashMap<FontArea, AreaFont>> = RefCell::default();
        /// The families installed, as the text system lists them (read once).
        static INSTALLED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    /// The family `area` draws in when its setting names none.
    pub fn builtin_family(area: FontArea) -> &'static str {
        match area {
            FontArea::Code => super::MONO_FAMILY,
            _ => super::UI_FAMILY,
        }
    }

    fn weight_of(w: FontWeightPref) -> FontWeight {
        FontWeight(f32::from(w.number()))
    }

    /// Whether `family` is one of the bundled fonts.
    pub fn is_bundled(family: &str) -> bool {
        [super::UI_FAMILY, super::MONO_FAMILY].contains(&family)
    }

    /// Whether `family` can be drawn: bundled, installed (or nothing is listed), or downloaded.
    pub fn is_known(family: &str) -> bool {
        is_bundled(family)
            || INSTALLED.with_borrow(|i| {
                i.as_ref()
                    .is_none_or(|i| i.is_empty() || i.iter().any(|n| n == family))
            })
            || crate::cjk_font::loaded_families()
                .iter()
                .any(|f| f == family)
    }

    /// The families installed, bundled ones included, as the text system listed them at start.
    pub fn installed() -> Vec<String> {
        INSTALLED.with_borrow(|i| i.clone().unwrap_or_default())
    }

    /// Takes `names` for the installed families.
    pub fn set_installed(names: Vec<String>) {
        INSTALLED.with_borrow_mut(|i| *i = Some(names));
    }

    /// Reads the installed families, once.
    pub fn read_installed(cx: &App) {
        if INSTALLED.with_borrow(|i| i.is_none()) {
            set_installed(cx.text_system().all_font_names());
        }
    }

    fn resolve(area: FontArea, ui: &gitpoulpi_config::DesktopUiConfig) -> AreaFont {
        let pref = ui.area_font(area);
        // A family the text system does not list draws in the built-in one (the text system would
        // fall back to some system font instead). A text system that lists nothing (the tests') is
        // trusted with any name.
        let known = pref.family.is_empty() || is_known(&pref.family);
        // Where a downloaded CJK font cannot be a fallback it stands in for the built-in family.
        let builtin = || match area {
            FontArea::Code => builtin_family(area),
            _ => crate::cjk_font::stand_in().unwrap_or(builtin_family(area)),
        };
        AreaFont {
            family: if known && !pref.family.is_empty() {
                pref.family.into()
            } else {
                builtin().into()
            },
            size: pref.size as f32,
            weight: weight_of(pref.weight),
        }
    }

    /// The font of `area` now.
    pub fn area(area: FontArea) -> AreaFont {
        AREAS
            .with_borrow(|m| m.get(&area).cloned())
            .unwrap_or_else(|| resolve(area, &gitpoulpi_config::DesktopUiConfig::default()))
    }

    /// Reads the areas' fonts from the settings (called with the zoom's [`crate::zoom::sync_theme`]).
    pub fn sync(cx: &App) {
        read_installed(cx);
        let ui = cx
            .try_global::<crate::prefs::PrefsStore>()
            .map(|s| s.ui().clone())
            .unwrap_or_default();
        AREAS.with_borrow_mut(|m| {
            for a in FontArea::ALL {
                m.insert(a, resolve(a, &ui));
            }
        });
        crate::graph::set_log_look(ui.log_row_spacing.extra_px(), ui.log_node_size.factor());
    }

    /// The families the Settings list offers: the ones installed (as read by the last [`sync`]), the
    /// bundled ones included.
    pub fn family_choices() -> Vec<String> {
        let mut names = installed();
        names.extend(crate::cjk_font::loaded_families());
        for own in [super::UI_FAMILY, super::MONO_FAMILY] {
            if !names.iter().any(|n| n == own) {
                names.push(own.to_string());
            }
        }
        // The platform's private families (`.SystemUIFont`, `.AppleSystemUIFont`) are not choices.
        names.retain(|n| !n.starts_with('.') && !n.trim().is_empty());
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    }

    /// `child` drawn in `area`'s font: its family and weight, and a rem of its own so its relative
    /// text sizes follow the area's size. Takes no room of its own (the child's layout is the
    /// scope's), so wrapping a pane changes nothing else.
    pub fn scope(area: FontArea, child: impl IntoElement) -> Scope {
        Scope {
            area,
            child: child.into_any_element(),
        }
    }

    /// See [`scope`].
    pub struct Scope {
        area: FontArea,
        child: AnyElement,
    }

    impl Scope {
        fn style(&self) -> (Pixels, TextStyleRefinement) {
            let font = area(self.area);
            // The base text of an area at its built-in size is the window's 16 px rem.
            let rem = crate::zoom::zpx(16.0 * font.ratio(self.area));
            let style = TextStyleRefinement {
                font_family: Some(font.family),
                font_weight: Some(font.weight),
                font_size: Some(gpui_kit::rems(1.0).into()),
                ..Default::default()
            };
            (rem, style)
        }
    }

    impl Element for Scope {
        type RequestLayoutState = ();
        type PrepaintState = ();

        fn id(&self) -> Option<ElementId> {
            None
        }

        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }

        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            let (rem, style) = self.style();
            let area = self.area;
            let child = &mut self.child;
            let id = window.with_rem_size(Some(rem), |w| {
                w.with_text_style(Some(style), |w| {
                    note(area, w);
                    child.request_layout(w, cx)
                })
            });
            (id, ())
        }

        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: gpui_kit::Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            let (rem, style) = self.style();
            let child = &mut self.child;
            window.with_rem_size(Some(rem), |w| {
                w.with_text_style(Some(style), |w| {
                    child.prepaint(w, cx);
                })
            });
        }

        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: gpui_kit::Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            let (rem, style) = self.style();
            let child = &mut self.child;
            window.with_rem_size(Some(rem), |w| {
                w.with_text_style(Some(style), |w| child.paint(w, cx))
            });
        }
    }

    /// In a debug build, remembers the text style a scope lays its child out in, under
    /// `font-area-<area>` (`weight::drawn_text`).
    fn note(area: FontArea, window: &Window) {
        #[cfg(debug_assertions)]
        crate::weight::note_text(&format!("font-area-{}", area.word()), window);
        #[cfg(not(debug_assertions))]
        let _ = (area, window);
    }
}

/// The code views' scale: the Code area's size over its built-in 12 px (the diff's text). Every code
/// view's text and row sizes are its built-in ones times this.
pub fn code_scale() -> f32 {
    let a = gitpoulpi_config::FontArea::Code;
    area(a).ratio(a)
}

/// The code views' family.
pub fn code_family() -> gpui_kit::SharedString {
    area(gitpoulpi_config::FontArea::Code).family
}

/// The code views' weight.
pub fn code_weight() -> gpui_kit::FontWeight {
    area(gitpoulpi_config::FontArea::Code).weight
}

#[cfg(test)]
mod tests {
    use gpui_kit::FontWeight;

    /// One bundled face as the text system sees it: family (typographic family first), weight class,
    /// italic.
    struct Face {
        family: String,
        weight: u16,
        italic: bool,
    }

    fn faces() -> Vec<Face> {
        super::FILES.iter().map(|bytes| face_of(bytes)).collect()
    }

    fn face_of(bytes: &[u8]) -> Face {
        let face = ttf_parser::Face::parse(bytes, 0).expect("a font file");
        let name = |id| {
            face.names()
                .into_iter()
                .find(|n| n.name_id == id && n.is_unicode())
                .and_then(|n| n.to_string())
        };
        Face {
            family: name(ttf_parser::name_id::TYPOGRAPHIC_FAMILY)
                .or_else(|| name(ttf_parser::name_id::FAMILY))
                .unwrap_or_default(),
            weight: face.weight().to_number(),
            italic: face.is_italic(),
        }
    }

    /// The face the text system picks for a request: same rule as the toolkit's matcher (italic
    /// mismatch costs 1000, then the closest weight class).
    fn pick<'a>(faces: &'a [Face], family: &str, weight: f32, italic: bool) -> &'a Face {
        faces
            .iter()
            .filter(|f| f.family == family)
            .min_by_key(|f| {
                (if f.italic == italic { 0 } else { 1000 })
                    + (f.weight as i32 - weight as i32).unsigned_abs()
            })
            .expect("the family is bundled")
    }

    /// Every weight the Settings offer, in both families (upright and italic for bold), lands on a
    /// face of that weight.
    #[test]
    fn bold_and_semibold_text_gets_a_static_face_of_that_weight() {
        let faces = faces();
        let mut wanted = vec![];
        for family in [super::UI_FAMILY, super::MONO_FAMILY] {
            for italic in [false, true] {
                wanted.push((family, FontWeight::BOLD, italic, 700));
                wanted.push((family, FontWeight::NORMAL, italic, 400));
            }
        }
        // The weights the Settings offer for every area (`desktop.ui.font_*_weight`).
        for family in [super::UI_FAMILY, super::MONO_FAMILY] {
            wanted.push((family, FontWeight::LIGHT, false, 300));
            wanted.push((family, FontWeight::MEDIUM, false, 500));
            wanted.push((family, FontWeight::SEMIBOLD, false, 600));
        }
        for (family, weight, italic, expect) in wanted {
            let face = pick(&faces, family, weight.0, italic);
            assert_eq!(
                (face.weight, face.italic),
                (expect, italic),
                "{family} weight {} italic {italic}",
                weight.0
            );
        }
    }

    /// The bundled files: name without its extension, bytes.
    fn files() -> Vec<(String, Vec<u8>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
        let files: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "ttf"))
            .map(|p| {
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read(p).unwrap())
            })
            .collect();
        assert_eq!(files.len(), super::FILES.len(), "every file is bundled");
        files
    }

    /// Windows files a face with a `STAT` table (or the variations' name 25) by its axes, not under the
    /// family asked for: Light to SemiBold were all drawn SemiBold there.
    #[test]
    fn no_bundled_face_describes_itself_by_axes() {
        for (name, bytes) in files() {
            let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
            for tag in [b"STAT", b"fvar"] {
                assert!(
                    face.raw_face()
                        .table(ttf_parser::Tag::from_bytes(tag))
                        .is_none(),
                    "{name} has a {} table: rebuild it with scripts/adwaita-sans-static.py",
                    String::from_utf8_lossy(tag)
                );
            }
            assert!(
                face.names().into_iter().all(|n| n.name_id != 25),
                "{name} has the variations' name"
            );
        }
    }

    /// Each file declares the weight and slant it is named after, in the family it belongs to.
    #[test]
    fn each_file_declares_the_weight_of_its_name() {
        for (name, bytes) in files() {
            let (family, style) = name.split_once('-').unwrap();
            let family = match family {
                "AdwaitaSans" => super::UI_FAMILY,
                "JetBrainsMono" => super::MONO_FAMILY,
                other => panic!("an unknown family: {other}"),
            };
            let (weight, italic) = match style {
                "Light" => (300, false),
                "Regular" => (400, false),
                "Italic" => (400, true),
                "Medium" => (500, false),
                "SemiBold" => (600, false),
                "Bold" => (700, false),
                "BoldItalic" => (700, true),
                other => panic!("an unknown style: {other}"),
            };
            let face = face_of(&bytes);
            assert_eq!(
                (face.family.as_str(), face.weight, face.italic),
                (family, weight, italic),
                "{name}"
            );
        }
    }
}
