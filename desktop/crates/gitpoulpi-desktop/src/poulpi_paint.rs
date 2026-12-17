//! The smooth Poulpi on screen: a [`Scene`](crate::poulpi::Scene) rasterised anti-aliased (tiny-skia) at the
//! screen's own pixel size, live in the About window and once per size in the title bar and the shortcut
//! icons, from the same geometry so they cannot drift apart.
//!
//! Why not the toolkit's paths: its renderers draw paths with one sample per pixel (no multisampling on
//! any platform), so the octopus's dark outline came out as a staircase. And why the exact pixel size: an
//! image the toolkit scales down (the old 72 px title icon drawn in 18 px) is sampled without mipmaps,
//! which is jagged again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::poulpi::{Frame, Palette, Scene};
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::{Bounds, Corners, Hsla, Image, ImageFormat, Pixels, RenderImage, Rgba, Window};

/// The colour of a layer as the toolkit wants it.
pub fn hsla((r, g, b): (u8, u8, u8), alpha: f32) -> Hsla {
    Hsla::from(Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: alpha,
    })
}

/// `scene` rasterised anti-aliased into a `w` x `h` pixmap (premultiplied), its view fitted into it keeping
/// its shape and centred; `None` for an empty size.
pub fn raster(scene: &Scene, w: u32, h: u32) -> Option<tiny_skia::Pixmap> {
    let mut map = tiny_skia::Pixmap::new(w, h)?;
    let (vx, vy, vw, vh) = scene.view;
    let s = (w as f32 / vw).min(h as f32 / vh);
    let (ox, oy) = ((w as f32 - vw * s) / 2.0, (h as f32 - vh * s) / 2.0);
    for layer in &scene.layers {
        let mut pb = tiny_skia::PathBuilder::new();
        for poly in &layer.polys {
            for (i, (x, y)) in poly.iter().enumerate() {
                let (x, y) = (ox + (x - vx) * s, oy + (y - vy) * s);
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
    Some(map)
}

thread_local! {
    /// The About octopus's picture of the last frame, taken out of the sprite atlas when the next one
    /// replaces it (one picture per frame of the animation would otherwise pile up there).
    static LAST: RefCell<Option<Arc<RenderImage>>> = const { RefCell::new(None) };
}

/// The device-pixel size of `bounds` on `window`.
fn device_size(window: &Window, bounds: Bounds<Pixels>) -> (u32, u32) {
    let s = window.scale_factor();
    let px = |v: Pixels| (v.as_f32() * s).round().max(1.0) as u32;
    (px(bounds.size.width), px(bounds.size.height))
}

/// `pixmap` as the toolkit's picture: BGRA bytes, straight alpha.
fn render_image(pixmap: &tiny_skia::Pixmap) -> Option<Arc<RenderImage>> {
    let mut bytes = Vec::with_capacity(pixmap.data().len());
    for p in pixmap.pixels() {
        let c = p.demultiply();
        bytes.extend_from_slice(&[c.blue(), c.green(), c.red(), c.alpha()]);
    }
    let buffer = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), bytes)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

/// Paints `scene` into `bounds` (the scene's view is fitted into it, keeping its shape), rasterised
/// anti-aliased at the window's pixel size; returns the `(colour, opacity)` of each layer painted, in order.
pub fn paint(
    window: &mut Window,
    scene: &Scene,
    bounds: Bounds<Pixels>,
) -> Vec<crate::info::Painted> {
    let (w, h) = device_size(window, bounds);
    let Some(picture) = raster(scene, w, h).as_ref().and_then(render_image) else {
        return Vec::new();
    };
    if window
        .paint_image(
            bounds,
            bounds,
            Corners::default(),
            picture.clone(),
            0,
            false,
        )
        .is_err()
    {
        return Vec::new();
    }
    if let Some(old) = LAST.with(|l| l.borrow_mut().replace(picture)) {
        let _ = window.drop_image(old);
    }
    scene
        .layers
        .iter()
        .map(|layer| (layer.color, layer.alpha))
        .collect()
}

/// The static octopus of `palette` as a square PNG of `size` pixels, transparent around it.
pub fn icon_png(palette: Palette, size: u32) -> Vec<u8> {
    let scene = crate::poulpi::scene(&Frame::rest(palette));
    raster(&scene, size, size)
        .and_then(|map| map.encode_png().ok())
        .unwrap_or_default()
}

/// The title bar's pictures, by colourway slug and pixel size.
type IconCache = HashMap<(String, u32), Arc<Image>>;

/// The size of the title bar's picture, in logical pixels.
pub const TITLE_SIZE: f32 = 18.0;

/// The title bar's picture of colourway `slug` (an unknown one falls back to the build's default) drawn
/// at exactly `device_px` pixels (its logical size times the zoom and the screen's scale, so the toolkit
/// never resamples it), with the slug of the colourway actually drawn. Cached: one raster per colourway
/// and size.
pub fn title_icon(slug: &str, device_px: u32) -> (String, Arc<Image>) {
    static CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();
    let way = &colors::ways()[colors::index_of(slug)];
    let device_px = device_px.max(1);
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    let image = cache
        .entry((way.slug.clone(), device_px))
        .or_insert_with(|| {
            let png = icon_png(Palette::from_way(way), device_px);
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
        let (sa, a) = title_icon(&colors::ways()[0].slug, 18);
        let (_, b) = title_icon("", 18);
        let (sc, c) = title_icon(&colors::ways()[1].slug, 18);
        assert_eq!(sa, colors::ways()[0].slug);
        assert_eq!(sc, colors::ways()[1].slug);
        // An unknown slug is the build's default colourway.
        assert!(Arc::ptr_eq(&b, &title_icon(colors::default_slug(), 18).1));
        assert!(!Arc::ptr_eq(&a, &c));
    }

    /// The title picture is drawn at the pixel size it is shown at (18 logical pixels times the zoom and
    /// the screen scale), never scaled down by the toolkit: a 72 px picture drawn in 27 px came out jagged.
    #[test]
    fn the_title_icon_is_drawn_at_the_pixel_size_it_is_shown_at() {
        for px in [18, 27, 36] {
            let (_, image) = title_icon(&colors::ways()[0].slug, px);
            let (w, h, _) = decode(&image.bytes);
            assert_eq!((w, h), (px, px));
        }
    }

    /// The outline is anti-aliased: along the octopus's edge pixels are partly covered (alpha strictly
    /// between 0 and 255), where the toolkit's single-sample paths only ever lit a pixel fully or not.
    #[test]
    fn the_octopus_edge_is_anti_aliased() {
        let scene = crate::poulpi::scene(&Frame::rest(pal(0)));
        let map = raster(&scene, 120, 120).expect("a pixmap");
        let soft = map
            .pixels()
            .iter()
            .filter(|p| p.alpha() > 0 && p.alpha() < 255)
            .count();
        assert!(
            soft > 100,
            "only {soft} partly covered pixels: the edge is a staircase"
        );
    }
}
