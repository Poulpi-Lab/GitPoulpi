//! Test helpers a frontend's own avatar tests share (feature `test-support`):
//! a canned network and a tiny PNG. Nothing here opens a socket.

use std::sync::Mutex;
use std::time::SystemTime;

use gitpoulpi_app::avatar::RgbaImage;

use super::fetch::{Fetch, FetchFuture, Fetched, Target};

pub fn png_of(fill: (u8, u8, u8)) -> Vec<u8> {
    let image = RgbaImage::new(8, 8, fill);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&image.data).unwrap();
    drop(writer);
    out
}

/// A canned network: the first rule whose fragment the URL contains
/// answers; anything else is a transport failure. Records every call
/// with whether it carried a token.
#[derive(Default)]
pub struct Canned {
    rules: Vec<(String, Fetched)>,
    pub calls: Mutex<Vec<(String, Option<String>)>>,
}

impl Canned {
    pub fn on(mut self, fragment: &str, status: u16, body: &[u8]) -> Canned {
        self.rules.push((
            fragment.to_string(),
            Fetched {
                status,
                body: body.to_vec(),
                rate_limited_until: None,
            },
        ));
        self
    }

    #[cfg_attr(not(feature = "github"), allow(dead_code))]
    pub fn rate_limited(mut self, fragment: &str, until: SystemTime) -> Canned {
        self.rules.push((
            fragment.to_string(),
            Fetched {
                status: 403,
                body: Vec::new(),
                rate_limited_until: Some(until),
            },
        ));
        self
    }

    pub fn calls_to(&self, fragment: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(url, _)| url.contains(fragment))
            .count()
    }
}

impl Fetch for Canned {
    fn get<'a>(&'a self, url: &'a str, target: Target<'a>) -> FetchFuture<'a> {
        let token = match target {
            Target::GitHubApi { token } | Target::GitLabApi { token } => token.map(str::to_string),
            Target::BitbucketApi { auth } => auth.map(|a| format!("{a:?}")),
            Target::Image => None,
        };
        self.calls.lock().unwrap().push((url.to_string(), token));
        let answer = self
            .rules
            .iter()
            .find(|(fragment, _)| url.contains(fragment.as_str()))
            .map(|(_, fetched)| fetched.clone());
        Box::pin(async move { answer })
    }
}
