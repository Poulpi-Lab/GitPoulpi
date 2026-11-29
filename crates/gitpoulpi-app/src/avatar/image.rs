//! A decoded avatar picture, as plain pixels any frontend can draw.

/// An 8-bit RGBA picture, straight (not premultiplied) alpha, row-major,
/// `width * height * 4` bytes. Decoded avatars are opaque; an identicon too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaImage {
    /// A picture of one flat, opaque colour.
    pub fn new(width: u32, height: u32, fill: (u8, u8, u8)) -> RgbaImage {
        let pixels = (width as usize) * (height as usize);
        let mut data = Vec::with_capacity(pixels * 4);
        for _ in 0..pixels {
            data.extend_from_slice(&[fill.0, fill.1, fill.2, 255]);
        }
        RgbaImage {
            width,
            height,
            data,
        }
    }

    /// An opaque picture from packed RGB bytes (`width * height * 3`).
    pub fn from_rgb(width: u32, height: u32, rgb: &[u8]) -> RgbaImage {
        let mut data = Vec::with_capacity(rgb.len() / 3 * 4);
        for p in rgb.as_chunks::<3>().0 {
            data.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
        RgbaImage {
            width,
            height,
            data,
        }
    }

    /// Paints one opaque pixel; outside the picture it does nothing.
    pub fn set_pixel(&mut self, x: u32, y: u32, color: (u8, u8, u8)) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        self.data[i..i + 4].copy_from_slice(&[color.0, color.1, color.2, 255]);
    }

    /// The colour at `(x, y)` ignoring alpha, `None` outside.
    pub fn pixel(&self, x: u32, y: u32) -> Option<(u8, u8, u8)> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        Some((self.data[i], self.data[i + 1], self.data[i + 2]))
    }
}
