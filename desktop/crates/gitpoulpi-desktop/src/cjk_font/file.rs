//! The font file of one language: where it comes from, its download, its check, its place on disk.
//!
//! The three files are the regional subset fonts of the Noto Sans CJK 2.004 release, named by commit (a
//! commit never moves, a tag can) and pinned by size and SHA-256: a byte that differs is refused before
//! anything is written. One file is one weight (Regular): the release's archives hold every weight and are
//! five to six times as big, and Linux draws a variable font at its default weight only.
//!
//! The folder also takes a file put there by hand (a machine without a network): the same file under the
//! same name, checked the same way when it is read.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use gitpoulpi_hosting::http::{HttpRequest, HttpTransport};
use gitpoulpi_update::fetch::sha256_hex;

use super::Script;

/// The only host the download touches.
pub const HOST: &str = "raw.githubusercontent.com";

/// The licence that goes with the fonts (SIL OFL 1.1), written beside them.
pub const LICENSE: &str = include_str!("../../assets/fonts/NotoSansCJK-OFL.txt");
pub const LICENSE_FILE: &str = "NotoSansCJK-OFL.txt";

/// A file of the `Sans2.004` release of `notofonts/noto-cjk`, by the release's commit.
macro_rules! upstream {
    ($path:literal) => {
        concat!(
            "https://raw.githubusercontent.com/notofonts/noto-cjk/",
            "523d033d6cb47f4a80c58a35753646f5c3608a78/Sans/SubsetOTF/",
            $path
        )
    };
}

/// One downloadable font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// The family name inside the file.
    pub family: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    /// Lower-case hex.
    pub sha256: String,
    /// The exact size in bytes: also the most a download may bring.
    pub size: u64,
}

impl Spec {
    /// The font of `script`.
    pub fn of(script: Script) -> Self {
        let (family, file, url, sha256, size) = match script {
            Script::Sc => (
                "Noto Sans SC",
                "NotoSansSC-Regular.otf",
                upstream!("SC/NotoSansSC-Regular.otf"),
                "faa6c9df652116dde789d351359f3d7e5d2285a2b2a1f04a2d7244df706d5ea9",
                8_331_336,
            ),
            Script::Jp => (
                "Noto Sans JP",
                "NotoSansJP-Regular.otf",
                upstream!("JP/NotoSansJP-Regular.otf"),
                "dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073",
                4_533_028,
            ),
            Script::Kr => (
                "Noto Sans KR",
                "NotoSansKR-Regular.otf",
                upstream!("KR/NotoSansKR-Regular.otf"),
                "69975a0ac8472717870aefeab0a4d52739308d90856b9955313b2ad5e0148d68",
                4_644_748,
            ),
        };
        Self {
            family,
            file,
            url,
            sha256: sha256.to_string(),
            size,
        }
    }

    /// The size in whole megabytes, as shown.
    pub fn megabytes(&self) -> u64 {
        (self.size + 500_000) / 1_000_000
    }

    pub fn path(&self, dir: &Path) -> PathBuf {
        dir.join(self.file)
    }
}

/// Why a font was not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontError {
    Canceled,
    /// The transport's own words (English, technical).
    Network(String),
    /// Not the pinned file: another size or another checksum.
    WrongFile,
    Disk(String),
}

/// Whether `bytes` are the pinned file.
pub fn verify(spec: &Spec, bytes: &[u8]) -> Result<(), FontError> {
    if bytes.len() as u64 != spec.size || sha256_hex(bytes) != spec.sha256 {
        return Err(FontError::WrongFile);
    }
    Ok(())
}

/// Downloads the font, checks it, then writes it with its licence into `dir`. `progress` gets the bytes
/// received; `cancel` set to `true` stops the download. Nothing is written unless the check passed.
pub async fn install(
    transport: &dyn HttpTransport,
    dir: &Path,
    spec: &Spec,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<Vec<u8>, FontError> {
    let too_big = AtomicBool::new(false);
    let step = |done: u64, total: Option<u64>| {
        if done > spec.size || total.is_some_and(|t| t > spec.size) {
            too_big.store(true, Ordering::SeqCst);
            return false;
        }
        progress(done);
        !cancel.load(Ordering::SeqCst)
    };
    let got = transport.download(HttpRequest::get(spec.url), &step).await;
    if cancel.load(Ordering::SeqCst) {
        return Err(FontError::Canceled);
    }
    if too_big.load(Ordering::SeqCst) {
        return Err(FontError::WrongFile);
    }
    let bytes = got.map_err(|e| FontError::Network(e.to_string()))?;
    verify(spec, &bytes)?;
    store(dir, spec, &bytes).map_err(|e| FontError::Disk(e.to_string()))?;
    Ok(bytes)
}

/// Writes the licence, then the font: a temporary file beside its place, moved over it.
fn store(dir: &Path, spec: &Spec, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(LICENSE_FILE), LICENSE)?;
    let part = dir.join(format!(".{}.{}.part", spec.file, std::process::id()));
    let done = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, spec.path(dir)));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// The font as it is in `dir`, when it is there and is the pinned file.
pub fn read(dir: &Path, spec: &Spec) -> Option<Vec<u8>> {
    let path = spec.path(dir);
    let len = std::fs::metadata(&path).ok()?.len();
    let bytes = (len == spec.size)
        .then(|| std::fs::read(&path).ok())
        .flatten()
        .filter(|b| verify(spec, b).is_ok());
    if bytes.is_none() {
        tracing::warn!(
            target: "desktop",
            "{} is not the expected font file (size or SHA-256); it is not used",
            path.display()
        );
    }
    bytes
}

/// Deletes the font, and the licence with the last one. A file already gone is no error.
pub fn remove(dir: &Path, spec: &Spec) -> std::io::Result<()> {
    let gone = |r: std::io::Result<()>| match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    };
    gone(std::fs::remove_file(spec.path(dir)))?;
    if !Script::ALL.iter().any(|s| Spec::of(*s).path(dir).exists()) {
        gone(std::fs::remove_file(dir.join(LICENSE_FILE)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::http::RecordedTransport;

    fn small(bytes: &[u8]) -> Spec {
        Spec {
            sha256: sha256_hex(bytes),
            size: bytes.len() as u64,
            ..Spec::of(Script::Jp)
        }
    }

    fn fetch(
        transport: &RecordedTransport,
        spec: &Spec,
        dir: &Path,
        cancel: bool,
    ) -> Result<Vec<u8>, FontError> {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(install(
                transport,
                dir,
                spec,
                &AtomicBool::new(cancel),
                &|_| {},
            ))
    }

    fn serving(bytes: &[u8]) -> RecordedTransport {
        RecordedTransport::new().on_file(HOST, bytes.to_vec())
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn a_checked_download_is_written_with_its_licence_and_read_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fonts");
        let spec = small(b"font bytes");
        let got = fetch(&serving(b"font bytes"), &spec, &dir, false).unwrap();
        assert_eq!(got, b"font bytes");
        assert_eq!(files(&dir), [LICENSE_FILE, spec.file]);
        assert!(LICENSE.contains("SIL OPEN FONT LICENSE Version 1.1"));
        assert!(LICENSE.contains("Copyright 2014-2021 Adobe"));
        assert_eq!(read(&dir, &spec).unwrap(), b"font bytes");
        remove(&dir, &spec).unwrap();
        assert!(files(&dir).is_empty(), "nothing is left behind");
        remove(&dir, &spec).unwrap();
    }

    /// Another content of the right size, a longer file and a shorter one: refused, nothing on disk.
    #[test]
    fn a_file_that_is_not_the_pinned_one_is_refused_and_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fonts");
        let spec = small(b"font bytes");
        for served in [&b"FONT bytes"[..], b"font bytes and more", b"font"] {
            assert_eq!(
                fetch(&serving(served), &spec, &dir, false),
                Err(FontError::WrongFile),
                "{served:?}"
            );
            assert!(files(&dir).is_empty(), "{served:?} left a file");
        }
    }

    #[test]
    fn a_canceled_or_offline_download_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fonts");
        let spec = small(b"font bytes");
        assert_eq!(
            fetch(&serving(b"font bytes"), &spec, &dir, true),
            Err(FontError::Canceled)
        );
        let offline = fetch(&RecordedTransport::new(), &spec, &dir, false);
        assert!(matches!(offline, Err(FontError::Network(_))), "{offline:?}");
        assert!(files(&dir).is_empty());
    }

    /// A file put in the folder by hand is used only when it is the pinned one.
    #[test]
    fn a_file_placed_by_hand_is_checked_too() {
        let tmp = tempfile::tempdir().unwrap();
        let spec = small(b"font bytes");
        assert_eq!(read(tmp.path(), &spec), None, "no file");
        std::fs::write(spec.path(tmp.path()), b"FONT bytes").unwrap();
        assert_eq!(read(tmp.path(), &spec), None, "another content");
        std::fs::write(spec.path(tmp.path()), b"font bytes").unwrap();
        assert_eq!(read(tmp.path(), &spec).unwrap(), b"font bytes");
    }

    #[test]
    fn every_font_is_pinned_on_the_one_host() {
        for script in Script::ALL {
            let spec = Spec::of(script);
            assert!(spec
                .url
                .starts_with(&format!("https://{HOST}/notofonts/noto-cjk/")));
            assert!(spec.url.ends_with(spec.file));
            assert_eq!(spec.sha256.len(), 64);
            assert!(spec.size < 10_000_000);
        }
    }
}
