//! What a picture is, in words and numbers, and which files are pictures: the
//! facts a frontend shows next to the image (format, size, frames) and the test
//! it uses to decide a file view is worth previewing as an image.

use std::path::Path;

use gitpoulpi_core::domain::{Blob, BlobContent, ImageFormat};
use gitpoulpi_i18n::msg::image_view as msg;

/// What the preview of one picture says about it.
pub struct Info {
    pub format: Option<ImageFormat>,
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub lfs: bool,
    pub frames: Option<u32>,
}

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "cur", "tif", "tiff", "avif", "heic",
];

/// Whether `path` names a picture, by its extension (case does not matter).
pub fn has_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// The format's short name (`PNG`, `WebP`).
pub fn format_name(f: ImageFormat) -> &'static str {
    match f {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Gif => "GIF",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Webp => "WebP",
        ImageFormat::Ico => "ICO",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Avif => "AVIF",
        ImageFormat::Heic => "HEIC",
    }
}

/// What a File View's content is, as far as an image preview cares:
/// `Some(info)` for a picture to preview (a binary blob the daemon recognised
/// as an image, or an LFS pointer to a file with a picture's extension).
pub fn preview_info(blob: &Blob, path: &Path) -> Option<Info> {
    match &blob.content {
        BlobContent::Binary | BlobContent::TooLarge => blob.image.as_ref().map(|i| Info {
            format: Some(i.format),
            width: i.width,
            height: i.height,
            size: blob.size,
            lfs: false,
            frames: i.frames,
        }),
        BlobContent::LfsPointer(p) if has_image_extension(path) => Some(Info {
            format: None,
            width: 0,
            height: 0,
            size: p.size,
            lfs: true,
            frames: None,
        }),
        _ => None,
    }
}

/// "PNG 512x512 . 34.2 KiB . LFS . first frame of 12".
pub fn describe(i: &Info) -> String {
    let mut parts = Vec::new();
    let mut head = i.format.map(format_name).unwrap_or("").to_string();
    if i.width > 0 {
        if !head.is_empty() {
            head.push(' ');
        }
        head.push_str(&format!("{}\u{d7}{}", i.width, i.height));
    }
    if !head.is_empty() {
        parts.push(head);
    }
    parts.push(gitpoulpi_core::domain::human_size(i.size));
    if i.lfs {
        parts.push("LFS".to_string()); // i18n-english
    }
    if let Some(n) = i.frames.filter(|n| *n > 1) {
        parts.push(msg::first_frame_of(n));
    }
    parts.join(" \u{b7} ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_extensions_are_matched_without_regard_to_case() {
        assert!(has_image_extension(Path::new("a/B.PNG")));
        assert!(has_image_extension(Path::new("x.webp")));
        assert!(!has_image_extension(Path::new("x.rs")));
        assert!(!has_image_extension(Path::new("png")));
    }

    #[test]
    fn the_info_line_lists_what_is_known() {
        let info = Info {
            format: Some(ImageFormat::Png),
            width: 512,
            height: 256,
            size: 2048,
            lfs: true,
            frames: None,
        };
        let line = describe(&info);
        assert!(line.starts_with("PNG 512\u{d7}256"), "{line}");
        assert!(line.contains("LFS"), "{line}");
        let bare = Info {
            format: None,
            width: 0,
            height: 0,
            size: 10,
            lfs: false,
            frames: None,
        };
        assert!(!describe(&bare).contains("LFS"));
    }
}
