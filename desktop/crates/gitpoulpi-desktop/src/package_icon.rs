//! The icon files GitPoulpi Desktop's packages carry (`assets/logo/gitpoulpi-desktop*`): the octopus the
//! app draws itself ([`crate::poulpi_paint::icon_png`]), at rest, in the build's default colourway. The
//! files are committed (the packaging runs from the root workspace, which never builds this crate); the
//! test `the_committed_desktop_icons_match_the_drawing` fails when they drift from the drawing, and
//! regenerates them when run with `GITPOULPI_WRITE_DESKTOP_ICONS=1`:
//!
//! ```text
//! cd desktop && GITPOULPI_WRITE_DESKTOP_ICONS=1 cargo test -p gitpoulpi-desktop --lib package_icon
//! ```

use crate::poulpi::{Frame, Palette, Scene};
use gitpoulpi_link::logo_colors as colors;

/// The sides of the Windows `.ico` entries, as the terminal program's icon.
pub const ICO_SIDES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// The palette of the build's default colourway.
pub fn default_palette() -> Palette {
    Palette::from_way(&colors::ways()[colors::index_of(colors::default_slug())])
}

/// `scene` as an SVG document: one `<path>` per layer, filled with the non-zero rule, in the scene's view
/// (the same geometry [`crate::poulpi_paint::raster`] fills).
pub fn scene_svg(scene: &Scene) -> String {
    let n = |v: f32| {
        let s = format!("{v:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" {
            "0".to_string()
        } else {
            s.to_string()
        }
    };
    let (vx, vy, vw, vh) = scene.view;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"512\" height=\"512\">\n",
        n(vx),
        n(vy),
        n(vw),
        n(vh)
    );
    for layer in &scene.layers {
        if layer.polys.is_empty() {
            continue;
        }
        let mut d = String::new();
        for poly in &layer.polys {
            for (i, (x, y)) in poly.iter().enumerate() {
                d.push_str(if i == 0 { "M" } else { "L" });
                d.push_str(&format!("{} {}", n(*x), n(*y)));
            }
            d.push('Z');
        }
        let (r, g, b) = layer.color;
        let opacity = if layer.alpha < 1.0 {
            format!(" fill-opacity=\"{}\"", n(layer.alpha))
        } else {
            String::new()
        };
        out.push_str(&format!(
            "<path fill=\"#{r:02x}{g:02x}{b:02x}\"{opacity} fill-rule=\"nonzero\" d=\"{d}\"/>\n"
        ));
    }
    out.push_str("</svg>\n");
    out
}

/// The packaged files, `(name under assets/logo, bytes)`.
pub fn files() -> Vec<(&'static str, Vec<u8>)> {
    let palette = default_palette();
    let set = gitpoulpi_config::desktop::IconSet {
        pngs: ICO_SIDES
            .iter()
            .map(|&side| (side, crate::poulpi_paint::icon_png(palette, side)))
            .collect(),
    };
    let svg = scene_svg(&crate::poulpi::scene(&Frame::rest(palette)));
    vec![
        (
            "gitpoulpi-desktop-256.png",
            crate::poulpi_paint::icon_png(palette, 256),
        ),
        (
            "gitpoulpi-desktop-512.png",
            crate::poulpi_paint::icon_png(palette, 512),
        ),
        ("gitpoulpi-desktop.ico", set.ico()),
        ("gitpoulpi-desktop.svg", svg.into_bytes()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn logo_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../assets/logo")
    }

    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .expect("a PNG");
        let mut buf = vec![0; r.output_buffer_size()];
        let info = r.next_frame(&mut buf).expect("a PNG frame");
        buf.truncate(info.buffer_size());
        (info.width, info.height, buf)
    }

    /// Two PNGs draw the same picture, give or take the last bits of the float maths of another platform.
    fn same_png(a: &[u8], b: &[u8]) -> Result<(), String> {
        let ((aw, ah, ap), (bw, bh, bp)) = (decode(a), decode(b));
        if (aw, ah) != (bw, bh) || ap.len() != bp.len() {
            return Err(format!("size {aw}x{ah} against {bw}x{bh}"));
        }
        let worst = ap
            .iter()
            .zip(&bp)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        if worst > 3 {
            return Err(format!("a channel differs by {worst}"));
        }
        Ok(())
    }

    /// The PNG entries of an `.ico`, `(side, bytes)`.
    fn ico_entries(ico: &[u8]) -> Vec<(u32, Vec<u8>)> {
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        (0..count)
            .map(|i| {
                let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
                let side = if e[0] == 0 { 256 } else { u32::from(e[0]) };
                let len = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
                let at = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
                (side, ico[at..at + len].to_vec())
            })
            .collect()
    }

    /// The numbers of an SVG, the rest of its text with each number replaced by `#`.
    fn svg_parts(svg: &str) -> (String, Vec<f32>) {
        let (mut shape, mut nums, mut cur) = (String::new(), Vec::new(), String::new());
        let flush = |cur: &mut String, shape: &mut String, nums: &mut Vec<f32>| {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(f32::NAN));
                shape.push('#');
                cur.clear();
            }
        };
        let mut in_colour = false;
        for c in svg.chars() {
            if c == '#' {
                in_colour = true;
            } else if !c.is_ascii_hexdigit() {
                in_colour = false;
            }
            if !in_colour && (c.is_ascii_digit() || c == '.' || (c == '-' && cur.is_empty())) {
                cur.push(c);
            } else {
                flush(&mut cur, &mut shape, &mut nums);
                shape.push(c);
            }
        }
        flush(&mut cur, &mut shape, &mut nums);
        (shape, nums)
    }

    fn same_svg(a: &[u8], b: &[u8]) -> Result<(), String> {
        let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
        let ((sa, na), (sb, nb)) = (svg_parts(&a), svg_parts(&b));
        if sa != sb || na.len() != nb.len() {
            return Err("the SVG's shape differs".into());
        }
        match na.iter().zip(&nb).find(|(x, y)| (*x - *y).abs() > 0.011) {
            Some((x, y)) => Err(format!("a coordinate differs: {x} against {y}")),
            None => Ok(()),
        }
    }

    fn same(name: &str, a: &[u8], b: &[u8]) -> Result<(), String> {
        if a == b {
            return Ok(());
        }
        if name.ends_with(".png") {
            same_png(a, b)
        } else if name.ends_with(".svg") {
            same_svg(a, b)
        } else {
            let (ea, eb) = (ico_entries(a), ico_entries(b));
            if ea.iter().map(|e| e.0).ne(eb.iter().map(|e| e.0)) {
                return Err("the .ico's sizes differ".into());
            }
            ea.iter()
                .zip(&eb)
                .try_for_each(|((_, x), (_, y))| same_png(x, y))
        }
    }

    /// A custom build's logo environment changes the default colourway: the packaged files are the
    /// stock build's.
    fn custom_logo_build() -> bool {
        option_env!("GITPOULPI_LOGO_DEFAULT").is_some_and(|d| !d.is_empty())
            || option_env!("GITPOULPI_LOGO_COLORS").is_some_and(|l| !l.is_empty() && l != "all")
    }

    #[test]
    fn the_committed_desktop_icons_match_the_drawing() {
        if custom_logo_build() {
            return;
        }
        let write = std::env::var_os("GITPOULPI_WRITE_DESKTOP_ICONS").is_some();
        let mut stale = Vec::new();
        for (name, bytes) in files() {
            let path = logo_dir().join(name);
            if write {
                std::fs::write(&path, &bytes).expect("write the icon");
                continue;
            }
            let committed = std::fs::read(&path).unwrap_or_default();
            if let Err(why) = same(name, &committed, &bytes) {
                stale.push(format!("{name}: {why}"));
            }
        }
        assert!(
            stale.is_empty(),
            "assets/logo differs from the drawing (regenerate: cd desktop && \
             GITPOULPI_WRITE_DESKTOP_ICONS=1 cargo test -p gitpoulpi-desktop --lib package_icon): {stale:?}"
        );
    }

    #[test]
    fn the_ico_holds_every_size_and_the_pngs_their_side() {
        let files = files();
        let get = |n: &str| &files.iter().find(|(f, _)| *f == n).unwrap().1;
        let sides: Vec<u32> = ico_entries(get("gitpoulpi-desktop.ico"))
            .iter()
            .map(|(side, png)| {
                let (w, h, _) = decode(png);
                assert_eq!((w, h), (*side, *side));
                *side
            })
            .collect();
        assert_eq!(sides, ICO_SIDES);
        assert_eq!(decode(get("gitpoulpi-desktop-256.png")).0, 256);
        assert_eq!(decode(get("gitpoulpi-desktop-512.png")).0, 512);
    }

    /// The SVG is the same drawing as the PNGs: its paths, one per layer, in the layers' colours.
    #[test]
    fn the_svg_carries_every_layer_of_the_scene() {
        let scene = crate::poulpi::scene(&Frame::rest(default_palette()));
        let svg = scene_svg(&scene);
        let painted = scene.layers.iter().filter(|l| !l.polys.is_empty()).count();
        assert_eq!(svg.matches("<path ").count(), painted);
        let (r, g, b) = default_palette().body;
        assert!(svg.contains(&format!("fill=\"#{r:02x}{g:02x}{b:02x}\"")));
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox="));
    }

    /// The comparison really looks at the pictures: another colourway is told apart.
    #[test]
    fn the_check_tells_another_drawing_apart() {
        let other = Palette::from_way(
            &colors::ways()[(colors::index_of(colors::default_slug()) + 1) % colors::ways().len()],
        );
        let a = crate::poulpi_paint::icon_png(default_palette(), 64);
        let b = crate::poulpi_paint::icon_png(other, 64);
        assert!(same("x.png", &a, &a).is_ok());
        assert!(same("x.png", &a, &b).is_err());
        let sa = scene_svg(&crate::poulpi::scene(&Frame::rest(default_palette())));
        let sb = scene_svg(&crate::poulpi::scene(&Frame::rest(other)));
        assert!(same("x.svg", sa.as_bytes(), sa.as_bytes()).is_ok());
        assert!(same("x.svg", sa.as_bytes(), sb.as_bytes()).is_err());
    }
}
