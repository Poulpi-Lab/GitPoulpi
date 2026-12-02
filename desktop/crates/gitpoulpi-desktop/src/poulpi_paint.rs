//! The smooth Poulpi on screen: a [`Scene`](crate::poulpi::Scene) painted as GPUI paths (live, in the About
//! window), or rasterised once into PNG icons (the title bar and the shortcut icons), from the same
//! geometry so they cannot drift apart.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::poulpi::{Frame, Palette, Scene};
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::{
    point, px, Bounds, FillOptions, FillRule, Hsla, Image, ImageFormat, PathBuilder, PathStyle,
    Pixels, Rgba, Window,
};

/// The colour of a layer as the toolkit wants it.
pub fn hsla((r, g, b): (u8, u8, u8), alpha: f32) -> Hsla {
    Hsla::from(Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: alpha,
    })
}

/// Paints `scene` into `bounds` (the scene's view is fitted into it, keeping its shape); returns the
/// `(colour, opacity)` of each layer painted, in order.
pub fn paint(
    window: &mut Window,
    scene: &Scene,
    bounds: Bounds<Pixels>,
) -> Vec<crate::info::Painted> {
    let (vx, vy, vw, vh) = scene.view;
    let (bw, bh) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let s = (bw / vw).min(bh / vh);
    let (ox, oy) = (
        bounds.origin.x.as_f32() + (bw - vw * s) / 2.0,
        bounds.origin.y.as_f32() + (bh - vh * s) / 2.0,
    );
    let mut painted = Vec::new();
    for layer in &scene.layers {
        let mut b = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
            fill_rule: FillRule::NonZero,
        }));
        for poly in &layer.polys {
            for (i, (x, y)) in poly.iter().enumerate() {
                let at = point(px(ox + (x - vx) * s), px(oy + (y - vy) * s));
                if i == 0 {
                    b.move_to(at);
                } else {
                    b.line_to(at);
                }
            }
            b.close();
        }
        if let Ok(path) = b.build() {
            window.paint_path(path, hsla(layer.color, layer.alpha));
            painted.push((layer.color, layer.alpha));
        }
    }
    painted
}

/// The static octopus of `palette` as a square PNG of `size` pixels, transparent around it.
pub fn icon_png(palette: Palette, size: u32) -> Vec<u8> {
    let scene = crate::poulpi::scene(&Frame::rest(palette));
    let Some(mut map) = tiny_skia::Pixmap::new(size, size) else {
        return Vec::new();
    };
    let (vx, vy, vw, vh) = scene.view;
    let s = size as f32 / vw.max(vh);
    for layer in &scene.layers {
        let mut pb = tiny_skia::PathBuilder::new();
        for poly in &layer.polys {
            for (i, (x, y)) in poly.iter().enumerate() {
                let (x, y) = ((x - vx) * s, (y - vy) * s);
                if i == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            pb.close();
        }
        let Some(path) = pb.finish() else { continue };
        let mut paint = tiny_skia::Paint::default();
        let (r, g, b) = layer.color;
        paint.set_color_rgba8(r, g, b, (layer.alpha * 255.0).round() as u8);
        paint.anti_alias = true;
        map.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            None,
        );
    }
    map.encode_png().unwrap_or_default()
}

/// The size of the title bar's picture: four times its 18 logical pixels, for sharp high-density screens.
const TITLE_PX: u32 = 72;

/// The title bar's picture of colourway `slug` (an unknown one falls back to the build's default), with the
/// slug of the colourway actually drawn. Cached: one raster per colourway.
pub fn title_icon(slug: &str) -> (String, Arc<Image>) {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    let way = &colors::ways()[colors::index_of(slug)];
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let image = cache
        .entry(way.slug.clone())
        .or_insert_with(|| {
            let png = icon_png(Palette::from_way(way), TITLE_PX);
            Arc::new(Image::from_bytes(ImageFormat::Png, png))
        })
        .clone();
    (way.slug.clone(), image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut buf = vec![0; r.output_buffer_size()];
        let info = r.next_frame(&mut buf).unwrap();
        (info.width, info.height, buf)
    }

    fn pal(i: usize) -> Palette {
        Palette::from_way(&colors::ways()[i])
    }

    #[test]
    fn the_icon_is_a_square_png_with_a_transparent_corner_and_an_opaque_body() {
        let (w, h, px) = decode(&icon_png(pal(0), 64));
        assert_eq!((w, h), (64, 64));
        assert_eq!(px[3], 0, "the corner is transparent");
        let at = |x: usize, y: usize| px[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4].to_vec();
        // Between the eyes, on the body: the body colour, opaque.
        let body = pal(0).body;
        assert_eq!(at(32, 24), vec![body.0, body.1, body.2, 255]);
    }

    #[test]
    fn the_icon_follows_the_colourway() {
        assert!(colors::ways().len() > 1);
        assert_ne!(icon_png(pal(0), 32), icon_png(pal(1), 32));
        assert_eq!(icon_png(pal(0), 32), icon_png(pal(0), 32));
    }

    #[test]
    fn the_title_icon_is_cached_per_colourway() {
        let (sa, a) = title_icon(&colors::ways()[0].slug);
        let (_, b) = title_icon("");
        let (sc, c) = title_icon(&colors::ways()[1].slug);
        assert_eq!(sa, colors::ways()[0].slug);
        assert_eq!(sc, colors::ways()[1].slug);
        // An unknown slug is the build's default colourway.
        assert!(Arc::ptr_eq(&b, &title_icon(colors::default_slug()).1));
        assert!(!Arc::ptr_eq(&a, &c));
    }
}
