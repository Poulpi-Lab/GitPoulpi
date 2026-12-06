//! The fonts the window ships with. They are compiled into the binary and registered at startup, so
//! the look never depends on what the machine has installed. Licences: `desktop/THIRD-PARTY-NOTICES.md`.
//!
//! The text system draws a variable font at its default weight only, so the UI family also ships static
//! SemiBold, Bold and Bold Italic faces: without them every bold or semibold label (where the terminal
//! UI is bold) came out regular.

use std::borrow::Cow;

use gpui_kit::App;

/// Family name of the UI font (Adwaita Sans, SIL OFL 1.1).
pub const UI_FAMILY: &str = "Adwaita Sans";
/// Family name of the monospace font (JetBrains Mono, SIL OFL 1.1).
pub const MONO_FAMILY: &str = "JetBrains Mono";

const FILES: &[&[u8]] = &[
    include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Italic.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-Bold.ttf"),
    include_bytes!("../assets/fonts/AdwaitaSans-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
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

#[cfg(test)]
mod tests {
    use gpui_kit::FontWeight;

    /// One bundled face as the text system sees it: family (typographic family first), weight class,
    /// italic, and whether it is a variable font (drawn at its default weight only).
    struct Face {
        family: String,
        weight: u16,
        italic: bool,
        variable: bool,
    }

    fn faces() -> Vec<Face> {
        super::FILES
            .iter()
            .map(|bytes| {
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
                    variable: face.is_variable(),
                }
            })
            .collect()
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

    /// Bold and semibold text in both families (upright and italic for bold) lands on a static face of
    /// that weight. With only the variable UI font, every weight landed on its regular default.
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
        wanted.push((super::UI_FAMILY, FontWeight::SEMIBOLD, false, 600));
        for (family, weight, italic, expect) in wanted {
            let face = pick(&faces, family, weight.0, italic);
            assert_eq!(
                (face.weight, face.italic),
                (expect, italic),
                "{family} weight {} italic {italic}",
                weight.0
            );
            assert!(
                !face.variable || expect == 400,
                "{family} weight {expect} comes from a static face, not a variable one"
            );
        }
    }
}
