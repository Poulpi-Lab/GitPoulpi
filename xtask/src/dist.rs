//! `cargo run -p xtask -- dist`: build the binaries with the `dist`
//! profile (thin LTO) and pack them into `target/dist/`.
//!
//! The archive is `gitpoulpi-<version>-<target>.zip` on Windows targets and
//! `.tar.gz` everywhere else, next to a `.sha256` file in the format
//! `sha256sum -c` reads. Everything here is plain Rust (no tar, zip or
//! sha256sum on PATH), so the same task runs on Windows and Linux. The
//! naming, the archive layout and the checksum line are pure functions with
//! tests; only `run` touches cargo and the disk layout.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// The file names the archive carries (the packages come from
/// `release::build_packages`: the shim stands in for tui and mcp).
const BINARIES: [&str; 5] = gitpoulpi_config::release::BINARIES;

const USAGE: &str = "\
Usage: cargo run -p xtask -- dist [--target <triple>] [--no-build] [--only terminal|desktop]

Builds gitpoulpi-cli, gitpoulpi-updater and gitpoulpi-shim with `--profile dist` (gitpoulpi-tui
and gitpoulpi-mcp are copies of the shim) and
writes target/dist/gitpoulpi-<version>-<target>.<zip|tar.gz> plus a .sha256
file. Windows targets get a .zip, everything else a .tar.gz.

Then builds GitPoulpi Desktop (gitpoulpi-desktop, the desktop/ workspace, same
profile) and writes target/dist/gitpoulpi-desktop-<version>-<target>.<zip|tar.gz>
plus its .sha256: the window and every terminal program. Its build directory is
$CARGO_TARGET_DIR/desktop when CARGO_TARGET_DIR is set, else desktop/target.
desktop/Cargo.toml must carry the same version as Cargo.toml. The desktop is not
built for aarch64 Linux.

  --target <triple>  cross-build for this target (default: the host).
  --no-build         pack what is already in the dist profile directories.
  --only <product>   build and pack one product: terminal or desktop.";

/// One file inside the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Path relative to the archive's top-level directory.
    pub name: String,
    pub data: Vec<u8>,
    pub executable: bool,
}

pub use gitpoulpi_config::release::{
    archive_name, archive_name_for, exe_name, installer_name, installer_name_for, is_windows,
    package_stem, package_stem_for, Product,
};

/// The `.gitpoulpi-dist` file: it tells a running build it came from a
/// release archive and may update itself (version and target are checked
/// against the archive it downloads). The archive's marker says
/// `channel=archive`; a package (Inno, Chocolatey, apt, ...) replaces it with
/// its own through `xtask package-marker`, one code path for all of them.
pub fn marker_entry(version: &str, target: &str) -> Entry {
    marker_entry_for(Product::Terminal, version, target)
}

/// [`marker_entry`] of `product`: the desktop's says `product=desktop` too.
pub fn marker_entry_for(product: Product, version: &str, target: &str) -> Entry {
    Entry {
        name: gitpoulpi_config::release::MARKER_FILE.into(),
        data: gitpoulpi_config::release::Marker {
            channel: Some(gitpoulpi_config::release::InstallChannel::Archive),
            product,
            ..gitpoulpi_config::release::Marker::new(version, target)
        }
        .render()
        .into_bytes(),
        executable: false,
    }
}

/// The `[workspace.package] version` of a workspace manifest's text.
pub fn workspace_version(manifest: &str) -> Option<String> {
    let table: toml::Table = toml::from_str(manifest).ok()?;
    table
        .get("workspace")?
        .get("package")?
        .get("version")?
        .as_str()
        .map(str::to_string)
}

/// The desktop workspace must carry the release's version: both products of
/// a release are published under one version, and the desktop's archive is
/// named after it.
pub fn check_desktop_version(release: &str, desktop_manifest: &str) -> Result<(), String> {
    match workspace_version(desktop_manifest) {
        Some(v) if v == release => Ok(()),
        Some(v) => Err(format!(
            "desktop/Cargo.toml says version {v} but Cargo.toml says {release}: give both workspaces the release version"
        )),
        None => Err("desktop/Cargo.toml has no [workspace.package] version".into()),
    }
}

/// The files of the desktop archive that are not programs or documents: the
/// icons and the Linux launcher entry, read from `assets/logo` and
/// `packaging/linux` by [`DesktopAssets::read`].
#[derive(Debug, Clone, Default)]
pub struct DesktopAssets {
    pub png_256: Vec<u8>,
    pub png_512: Vec<u8>,
    pub svg: Vec<u8>,
    pub ico: Vec<u8>,
    /// `packaging/linux/gitpoulpi-desktop.desktop`.
    pub desktop_entry: Vec<u8>,
}

/// The Linux launcher entry the desktop archive and its packages carry.
pub const DESKTOP_ENTRY_FILE: &str = "packaging/linux/gitpoulpi-desktop.desktop";

impl DesktopAssets {
    pub fn read(root: &Path) -> Result<Self, String> {
        let read =
            |rel: &str| fs::read(root.join(rel)).map_err(|e| format!("cannot read {rel}: {e}"));
        Ok(Self {
            png_256: read("assets/logo/gitpoulpi.png")?,
            png_512: read("assets/logo/gitpoulpi-512.png")?,
            svg: read("assets/logo/gitpoulpi.svg")?,
            ico: read("assets/logo/gitpoulpi.ico")?,
            desktop_entry: read(DESKTOP_ENTRY_FILE)?,
        })
    }
}

/// An Apple icon file holding `pngs` as `(type, PNG bytes)` entries (`ic08`
/// 256, `ic09` 512, `ic13` 256 for 128@2x, `ic14` 512 for 256@2x): macOS
/// reads PNG data in these slots, so no image work is needed.
pub fn icns(pngs: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let body: usize = pngs.iter().map(|(_, d)| 8 + d.len()).sum();
    let mut out = Vec::with_capacity(8 + body);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&((8 + body) as u32).to_be_bytes());
    for (kind, data) in pngs {
        out.extend_from_slice(kind);
        out.extend_from_slice(&((8 + data.len()) as u32).to_be_bytes());
        out.extend_from_slice(data);
    }
    out
}

/// The bundle's `Info.plist`: unsigned, the window program as the executable.
pub fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>GitPoulpi Desktop</string>
  <key>CFBundleDisplayName</key>
  <string>GitPoulpi Desktop</string>
  <key>CFBundleIdentifier</key>
  <string>io.github.poulpi-lab.gitpoulpi-desktop</string>
  <key>CFBundleExecutable</key>
  <string>{exe}</string>
  <key>CFBundleIconFile</key>
  <string>{exe}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
  <key>CFBundleVersion</key>
  <string>{version}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>LSMinimumSystemVersion</key>
  <string>10.15.7</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright (c) 2026 Poulpi-Lab, MIT License</string>
</dict>
</plist>
"#,
        exe = gitpoulpi_config::release::DESKTOP_BINARY
    )
}

/// The files of the GitPoulpi Desktop archive for `target`, in order:
/// `programs` (named by file name, the window and every terminal program) and
/// the marker in [`Product::payload_dir`], then the platform's extras (the
/// launcher entry and icons under `share/` on Linux, the icon on Windows, the
/// bundle's `Info.plist`, icon and notices on macOS), then `docs` at the top.
pub fn desktop_entries(
    version: &str,
    target: &str,
    programs: Vec<Entry>,
    docs: Vec<Entry>,
    assets: &DesktopAssets,
) -> Vec<Entry> {
    let payload = Product::Desktop.payload_dir(target);
    let at = |name: &str| {
        if payload.is_empty() {
            name.to_string()
        } else {
            format!("{payload}/{name}")
        }
    };
    let file = |name: String, data: Vec<u8>| Entry {
        name,
        data,
        executable: false,
    };
    let mut out: Vec<Entry> = programs
        .into_iter()
        .map(|p| Entry {
            name: at(&p.name),
            ..p
        })
        .collect();
    let marker = marker_entry_for(Product::Desktop, version, target);
    out.push(Entry {
        name: at(&marker.name),
        ..marker
    });
    let exe = gitpoulpi_config::release::DESKTOP_BINARY;
    if target.contains("linux") {
        out.push(file(
            format!("share/applications/{exe}.desktop"),
            assets.desktop_entry.clone(),
        ));
        for (size, data) in [("256x256", &assets.png_256), ("512x512", &assets.png_512)] {
            out.push(file(
                format!("share/icons/hicolor/{size}/apps/{exe}.png"),
                data.clone(),
            ));
        }
        out.push(file(
            format!("share/icons/hicolor/scalable/apps/{exe}.svg"),
            assets.svg.clone(),
        ));
    } else if is_windows(target) {
        out.push(file(format!("{exe}.ico"), assets.ico.clone()));
    } else if target.contains("apple-darwin") {
        let app = gitpoulpi_config::release::MACOS_APP;
        out.push(file(
            format!("{app}/Contents/Info.plist"),
            info_plist(version).into_bytes(),
        ));
        out.push(file(
            format!("{app}/Contents/PkgInfo"),
            b"APPL????".to_vec(),
        ));
        let icon = icns(&[
            (*b"ic08", &assets.png_256),
            (*b"ic09", &assets.png_512),
            (*b"ic13", &assets.png_256),
            (*b"ic14", &assets.png_512),
        ]);
        out.push(file(format!("{app}/Contents/Resources/{exe}.icns"), icon));
        // A bundle copied on its own (Homebrew's cask, a drag to
        // Applications) keeps its notices.
        for d in docs.iter().filter(|d| is_notice(&d.name)) {
            out.push(file(
                format!("{app}/Contents/Resources/{}", d.name),
                d.data.clone(),
            ));
        }
    }
    out.extend(docs);
    out
}

/// A licence file a package must carry with the programs.
fn is_notice(name: &str) -> bool {
    name == "LICENSE" || name.starts_with("THIRD-PARTY-")
}

/// The desktop's own notices in its archive: its crates (generated like the
/// terminal file, from desktop/Cargo.lock) and its bundled fonts.
pub const DESKTOP_LICENSES_IN_ARCHIVE: &str = "THIRD-PARTY-LICENSES-DESKTOP.txt";
pub const DESKTOP_NOTICES_IN_ARCHIVE: &str = "THIRD-PARTY-NOTICES-DESKTOP.md";

/// The desktop archive's `INSTALL.txt`.
pub fn desktop_install_text(version: &str, target: &str) -> String {
    let exe = |b| exe_name(b, target);
    let place = if is_windows(target) {
        "Copy the folder to a place of your choice, for example\n\
         %LOCALAPPDATA%\\Programs\\GitPoulpi Desktop, and start gitpoulpi-desktop.exe.\n\
         Settings > Launcher makes the Start menu and Desktop shortcuts. The\n\
         installer (gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc-setup.exe)\n\
         does all of this for you."
            .to_string()
    } else if target.contains("apple-darwin") {
        format!(
            "Move \"{}\" to /Applications (or ~/Applications) and open it. The app is\n\
             not signed: the first time, right-click it and choose Open, or run\n\
             `xattr -dr com.apple.quarantine \"/Applications/{}\"`.",
            gitpoulpi_config::release::MACOS_APP,
            gitpoulpi_config::release::MACOS_APP
        )
    } else {
        "Run `sh install.sh --product desktop` (from the release), or copy the folder\n\
         to ~/.local/opt/gitpoulpi-desktop and start gitpoulpi-desktop. The share/\n\
         folder holds the application menu entry and the icons a package installs;\n\
         Settings > Launcher makes the menu entry of a copied folder."
            .to_string()
    };
    format!(
        "GitPoulpi Desktop {version} ({target})\n\
         \n\
         GitPoulpi in a native window, for those who prefer a desktop environment. It\n\
         uses the same per-session daemon, settings and repositories as the terminal UI.\n\
         \n\
         Contents\n\
         \x20 {desktop}  the window\n\
         \x20 {cli}      the CLI and terminal UI (the window starts it for its daemon,\n\
         \x20            its launchers and updates)\n\
         \x20 {tui}, {mcp}, {launch}  the terminal product's stubs\n\
         \x20 {updater}  replaces GitPoulpi Desktop during an update\n\
         \n\
         Install\n\
         {place}\n\
         \n\
         Requirements\n\
         \x20 A system `git` on PATH (2.30 or newer is recommended).\n",
        desktop = exe(gitpoulpi_config::release::DESKTOP_BINARY),
        cli = exe("gitpoulpi"),
        tui = exe("gitpoulpi-tui"),
        mcp = exe("gitpoulpi-mcp"),
        launch = exe("gitpoulpi-launch"),
        updater = exe("gitpoulpi-updater"),
    )
}

const PACKAGE_MARKER_USAGE: &str = "\
Usage: cargo run -p xtask -- package-marker --channel <c> --version <v> --target <triple>
                                           [--feed <url>] [--product terminal|desktop]
                                           --out <file>

Writes the .gitpoulpi-dist marker a package installs next to the binaries
(--product desktop for a GitPoulpi Desktop package).
<c> is one of the install channels (archive, inno-user, inno-machine, choco,
choco-internal, winget, scoop, homebrew, apt, msi, aur, docker).";

/// The marker text for a package: `channel` must be a real install channel
/// (`cargo` is never a marker value).
pub fn package_marker_text(
    channel: &str,
    version: &str,
    target: &str,
    feed: Option<&str>,
) -> Result<String, String> {
    package_marker_text_for(Product::Terminal, channel, version, target, feed)
}

/// [`package_marker_text`] for a package of `product` (the desktop's marker
/// says `product=desktop`).
pub fn package_marker_text_for(
    product: Product,
    channel: &str,
    version: &str,
    target: &str,
    feed: Option<&str>,
) -> Result<String, String> {
    use gitpoulpi_config::release::{InstallChannel, Marker};
    let channel = InstallChannel::parse(channel).ok_or_else(|| {
        let all: Vec<&str> = InstallChannel::ALL.iter().map(|c| c.as_str()).collect();
        format!("unknown channel {channel:?} (one of: {})", all.join(", "))
    })?;
    if version.is_empty() || target.is_empty() {
        return Err("--version and --target must not be empty".into());
    }
    Ok(Marker {
        channel: Some(channel),
        feed: feed.filter(|f| !f.is_empty()).map(str::to_string),
        product,
        ..Marker::new(version, target)
    }
    .render())
}

/// `xtask package-marker`.
pub fn package_marker(args: &[String]) -> Result<i32, String> {
    let (mut channel, mut version, mut target, mut feed, mut out) = (None, None, None, None, None);
    let mut product = Product::Terminal;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--channel" => channel = Some(value("--channel")?),
            "--version" => version = Some(value("--version")?),
            "--target" => target = Some(value("--target")?),
            "--feed" => feed = Some(value("--feed")?),
            "--out" => out = Some(value("--out")?),
            "--product" => {
                let v = value("--product")?;
                product = Product::parse(&v)
                    .ok_or(format!("unknown product {v:?} (terminal or desktop)"))?;
            }
            "-h" | "--help" => {
                println!("{PACKAGE_MARKER_USAGE}");
                return Ok(0);
            }
            other => {
                return Err(format!(
                    "unknown option {other:?}\n\n{PACKAGE_MARKER_USAGE}"
                ))
            }
        }
    }
    let need = |v: Option<String>, name: &str| {
        v.ok_or(format!("{name} is required\n\n{PACKAGE_MARKER_USAGE}"))
    };
    let text = package_marker_text_for(
        product,
        &need(channel, "--channel")?,
        &need(version, "--version")?,
        &need(target, "--target")?,
        feed.as_deref(),
    )?;
    let out = need(out, "--out")?;
    fs::write(&out, text).map_err(|e| format!("cannot write {out}: {e}"))?;
    Ok(0)
}

const PACKAGE_MANIFESTS_USAGE: &str = "\
Usage: cargo run -p xtask -- package-manifests [--dir <dir>] [--version <v>]
                                               [--notes <file>] [--out <file>]

Writes latest.json from the .sha256 files in <dir> (default target/dist):
{\"version\", \"notes\", \"assets\": {file name: sha256}}. The release attaches
it so a mirror only has to copy files.";

/// One `.sha256` file's line (`<hex>  <name>`, as `sha256sum` writes it).
pub fn parse_checksum_line(line: &str) -> Option<(String, String)> {
    let (hex, name) = line.trim().split_once(char::is_whitespace)?;
    let name = name.trim().trim_start_matches('*');
    let valid = hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit());
    (valid && !name.is_empty()).then(|| (hex.to_ascii_lowercase(), name.to_string()))
}

/// The `latest.json` text: assets sorted by name so the file is stable.
pub fn latest_json(version: &str, notes: &str, checksums: &[(String, String)]) -> String {
    let assets: std::collections::BTreeMap<&str, &str> = checksums
        .iter()
        .map(|(hex, name)| (name.as_str(), hex.as_str()))
        .collect();
    let value = serde_json::json!({ "version": version, "notes": notes, "assets": assets });
    let mut text = serde_json::to_string_pretty(&value).expect("json serializes");
    text.push('\n');
    text
}

/// `xtask package-manifests`.
pub fn package_manifests(args: &[String]) -> Result<i32, String> {
    let (mut dir, mut version, mut notes, mut out) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--dir" => dir = Some(value("--dir")?),
            "--version" => version = Some(value("--version")?),
            "--notes" => notes = Some(value("--notes")?),
            "--out" => out = Some(value("--out")?),
            "-h" | "--help" => {
                println!("{PACKAGE_MANIFESTS_USAGE}");
                return Ok(0);
            }
            other => {
                return Err(format!(
                    "unknown option {other:?}\n\n{PACKAGE_MANIFESTS_USAGE}"
                ))
            }
        }
    }
    let dir = PathBuf::from(dir.unwrap_or_else(|| "target/dist".into()));
    let mut checksums = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sha256") {
            continue;
        }
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let (hex, name) = text
            .lines()
            .find_map(parse_checksum_line)
            .ok_or_else(|| format!("{} holds no checksum line", path.display()))?;
        checksums.push((hex, name));
    }
    if checksums.is_empty() {
        return Err(format!("no .sha256 files in {}", dir.display()));
    }
    let notes = match notes {
        Some(f) => fs::read_to_string(&f).map_err(|e| format!("cannot read {f}: {e}"))?,
        None => String::new(),
    };
    let version = version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let out = out
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("latest.json"));
    fs::write(&out, latest_json(&version, &notes, &checksums))
        .map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    println!("{}", out.display());
    Ok(0)
}

pub fn install_text(version: &str, target: &str) -> String {
    let exe = |b| exe_name(b, target);
    let (place, path_hint) = if is_windows(target) {
        (
            "Copy the .exe files to a folder of your choice, for example\n\
             %LOCALAPPDATA%\\Programs\\GitPoulpi, and add that folder to your PATH\n\
             (Settings > System > About > Advanced system settings > Environment Variables).",
            "gitpoulpi.exe --version",
        )
    } else {
        (
            "Copy the binaries to a folder on your PATH, for example\n\
             ~/.local/bin (`install -m 755 gitpoulpi gitpoulpi-tui gitpoulpi-mcp gitpoulpi-launch gitpoulpi-updater ~/.local/bin`)\n\
             or /usr/local/bin.",
            "gitpoulpi --version",
        )
    };
    format!(
        "GitPoulpi {version} ({target})\n\
         \n\
         Contents\n\
         \x20 {cli}      the CLI; with no subcommand it opens the terminal UI\n\
         \x20 {tui}  starts the terminal UI (a small stub that runs {cli})\n\
         \x20 {mcp}  starts the MCP server for AI agents (a small stub that runs {cli})\n\
         \x20 {launch}  what the shortcuts run: shows the open window, else starts one\n\
         \x20 {updater}  replaces GitPoulpi during an update; GitPoulpi runs it, not you\n\
         \n\
         Install\n\
         {place}\n\
         \n\
         Check\n\
         \x20 {path_hint}\n\
         \n\
         Requirements\n\
         \x20 A system `git` on PATH (2.30 or newer is recommended). `git-lfs` 3.0+ is\n\
         \x20 optional and only needed for repositories that use Git LFS.\n\
         \x20 A terminal with true color; the commit graph is drawn as an image when\n\
         \x20 the terminal supports the Kitty or iTerm2 graphics protocols (WezTerm,\n\
         \x20 Kitty, Ghostty) and falls back to characters otherwise.\n\
         \n\
         Updating: replace the binaries. A running background daemon from an older\n\
         version is reported by the TUI; `gitpoulpi daemon restart` swaps it.\n",
        cli = exe("gitpoulpi"),
        tui = exe("gitpoulpi-tui"),
        mcp = exe("gitpoulpi-mcp"),
        launch = exe("gitpoulpi-launch"),
        updater = exe("gitpoulpi-updater"),
    )
}

/// Lower-case hex SHA-256 of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// One line in the format `sha256sum -c` and `shasum -a 256 -c` accept.
pub fn checksum_line(hex: &str, file_name: &str) -> String {
    format!("{hex}  {file_name}\n")
}

pub fn write_tar_gz(stem: &str, entries: &[Entry]) -> std::io::Result<Vec<u8>> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let mut builder = tar::Builder::new(encoder);
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(entry.data.len() as u64);
        header.set_mode(if entry.executable { 0o755 } else { 0o644 });
        header.set_mtime(0);
        header.set_cksum();
        builder.append_data(
            &mut header,
            format!("{stem}/{}", entry.name),
            &entry.data[..],
        )?;
    }
    builder.into_inner()?.finish()
}

pub fn write_zip(stem: &str, entries: &[Entry]) -> std::io::Result<Vec<u8>> {
    let to_io = |e: zip::result::ZipError| std::io::Error::other(e.to_string());
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for entry in entries {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(if entry.executable { 0o755 } else { 0o644 });
        writer
            .start_file(format!("{stem}/{}", entry.name), options)
            .map_err(to_io)?;
        writer.write_all(&entry.data)?;
    }
    Ok(writer.finish().map_err(to_io)?.into_inner())
}

/// Which products a `dist` run builds and packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Products {
    pub terminal: bool,
    pub desktop: bool,
}

/// The products of `--only <value>` (none given: both).
pub fn parse_only(value: Option<&str>) -> Result<Products, String> {
    match value {
        None => Ok(Products {
            terminal: true,
            desktop: true,
        }),
        Some("terminal") => Ok(Products {
            terminal: true,
            desktop: false,
        }),
        Some("desktop") => Ok(Products {
            terminal: false,
            desktop: true,
        }),
        Some(other) => Err(format!("--only takes terminal or desktop, not {other:?}")),
    }
}

/// The desktop workspace's build directory: `$CARGO_TARGET_DIR/desktop` when
/// the variable is set (the two workspaces never share one directory), else
/// `desktop/target`, what `scripts/build-desktop-opti.sh` uses.
pub fn desktop_target_dir(root: &Path, cargo_target_dir: Option<&Path>) -> PathBuf {
    match cargo_target_dir {
        Some(dir) => dir.join("desktop"),
        None => root.join("desktop").join("target"),
    }
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let mut target: Option<String> = None;
    let mut build = true;
    let mut only: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--target" => {
                target = Some(it.next().ok_or("--target needs a triple")?.clone());
            }
            "--no-build" => build = false,
            "--only" => only = Some(it.next().ok_or("--only needs a product")?.clone()),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(0);
            }
            other => return Err(format!("unknown option {other:?}\n\n{USAGE}")),
        }
    }
    let mut products = parse_only(only.as_deref())?;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("cannot locate the workspace root")?
        .to_path_buf();
    let version = env!("CARGO_PKG_VERSION");
    let desktop_manifest = fs::read_to_string(root.join("desktop/Cargo.toml"))
        .map_err(|e| format!("cannot read desktop/Cargo.toml: {e}"))?;
    check_desktop_version(version, &desktop_manifest)?;
    let host = host_triple()?;
    let triple = target.clone().unwrap_or_else(|| host.clone());
    if products.desktop && !Product::Desktop.ships_for(&triple) {
        eprintln!("xtask dist: GitPoulpi Desktop is not built for {triple}");
        products.desktop = false;
    }
    let cargo_target_dir = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let target_dir = cargo_target_dir
        .clone()
        .unwrap_or_else(|| root.join("target"));
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());

    if build {
        // The desktop archive carries the terminal programs too.
        let mut cmd = Command::new(&cargo);
        // A release archive shows no commit hash next to the version.
        cmd.env("GITPOULPI_DIST", "1");
        cmd.current_dir(&root).args(["build", "--profile", "dist"]);
        for p in gitpoulpi_config::release::build_packages() {
            cmd.args(["-p", p]);
        }
        if let Some(t) = &target {
            cmd.args(["--target", t]);
        }
        eprintln!("xtask dist: building with --profile dist (thin LTO, this takes a while)");
        let status = cmd.status().map_err(|e| format!("cannot run cargo: {e}"))?;
        if !status.success() {
            return Err("cargo build --profile dist failed".into());
        }
    }
    let desktop_dir = desktop_target_dir(&root, cargo_target_dir.as_deref());
    if build && products.desktop {
        let mut cmd = Command::new(&cargo);
        cmd.env("GITPOULPI_DIST", "1")
            .env("CARGO_TARGET_DIR", &desktop_dir)
            .current_dir(root.join("desktop"))
            .args(["build", "--profile", "dist", "--locked", "-p"])
            .arg(gitpoulpi_config::release::DESKTOP_PACKAGE);
        if let Some(t) = &target {
            cmd.args(["--target", t]);
        }
        eprintln!(
            "xtask dist: building GitPoulpi Desktop in {} (its first build takes a long while)",
            desktop_dir.display()
        );
        let status = cmd.status().map_err(|e| format!("cannot run cargo: {e}"))?;
        if !status.success() {
            return Err("cargo build --profile dist of the desktop failed".into());
        }
    }

    let profile_dir = |base: &Path| match &target {
        Some(t) => base.join(t).join("dist"),
        None => base.join("dist"),
    };
    let bin_dir = profile_dir(&target_dir);
    let out_dir = target_dir.join("dist");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let mut sizes = Vec::new();
    let mut read_program = |product: Product, b: &str, dir: &Path| -> Result<Entry, String> {
        let file = exe_name(b, &triple);
        let built = exe_name(
            gitpoulpi_config::release::built_binary_for(product, b)
                .ok_or_else(|| format!("{b} has no built-from entry"))?,
            &triple,
        );
        let data = fs::read(dir.join(&built))
            .map_err(|e| format!("cannot read {}: {e}", dir.join(&built).display()))?;
        sizes.push((file.clone(), data.len()));
        Ok(Entry {
            name: file,
            data,
            executable: true,
        })
    };
    let mut terminal_programs = Vec::new();
    for b in BINARIES {
        terminal_programs.push(read_program(Product::Terminal, b, &bin_dir)?);
    }
    let mut written = Vec::new();

    if products.terminal {
        let mut entries = terminal_programs.clone();
        entries.push(marker_entry(version, &triple));
        entries.push(Entry {
            name: "INSTALL.txt".into(),
            data: install_text(version, &triple).into_bytes(),
            executable: false,
        });
        entries.extend(read_docs(&root, &[])?);
        written.push(write_archive(
            &out_dir,
            Product::Terminal,
            version,
            &triple,
            &entries,
        )?);
    }

    if products.desktop {
        let mut programs = terminal_programs;
        programs.push(read_program(
            Product::Desktop,
            gitpoulpi_config::release::DESKTOP_BINARY,
            &profile_dir(&desktop_dir),
        )?);
        let mut docs = vec![Entry {
            name: "INSTALL.txt".into(),
            data: desktop_install_text(version, &triple).into_bytes(),
            executable: false,
        }];
        docs.extend(read_docs(
            &root,
            &[
                (crate::licenses::DESKTOP_OUTPUT, DESKTOP_LICENSES_IN_ARCHIVE),
                ("desktop/THIRD-PARTY-NOTICES.md", DESKTOP_NOTICES_IN_ARCHIVE),
            ],
        )?);
        let entries = desktop_entries(
            version,
            &triple,
            programs,
            docs,
            &DesktopAssets::read(&root)?,
        );
        written.push(write_archive(
            &out_dir,
            Product::Desktop,
            version,
            &triple,
            &entries,
        )?);
    }

    for (file, size) in sizes {
        println!("  {file}: {:.1} MiB", size as f64 / 1048576.0);
    }
    for (archive_path, size, checksum_path) in written {
        println!(
            "{} ({:.1} MiB)\n{}",
            archive_path.display(),
            size as f64 / 1048576.0,
            checksum_path.display()
        );
    }
    Ok(0)
}

/// The documents every archive carries (README, LICENSE, the terminal
/// programs' notices, CHANGELOG), then `extra` as `(repository path, name in
/// the archive)`. Every notice is a licence obligation: no archive without it.
fn read_docs(root: &Path, extra: &[(&str, &str)]) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let base = [
        "README.md",
        "LICENSE",
        crate::licenses::OUTPUT,
        "CHANGELOG.md",
    ];
    for doc in base {
        match fs::read(root.join(doc)) {
            Ok(data) => out.push(Entry {
                name: doc.into(),
                data: if doc == "README.md" {
                    absolute_image_links(&String::from_utf8_lossy(&data)).into_bytes()
                } else {
                    data
                },
                executable: false,
            }),
            // The MIT notice and the third-party notices are license
            // obligations: no archive without them.
            Err(e) if doc == crate::licenses::OUTPUT => {
                return Err(format!(
                    "{doc} is missing ({e}): run `cargo run -p xtask -- licenses`"
                ))
            }
            Err(e) if doc == "LICENSE" => return Err(format!("{doc} is missing ({e})")),
            Err(_) => eprintln!("xtask dist: warning: {doc} is missing, not included"),
        }
    }
    for (path, name) in extra {
        let data = fs::read(root.join(path)).map_err(|e| {
            format!("{path} is missing ({e}): run `cargo run -p xtask -- licenses`")
        })?;
        out.push(Entry {
            name: (*name).into(),
            data,
            executable: false,
        });
    }
    Ok(out)
}

/// Packs `entries` as the archive of `product` into `out_dir`, with its
/// `.sha256`: `(archive path, size, checksum path)`.
fn write_archive(
    out_dir: &Path,
    product: Product,
    version: &str,
    triple: &str,
    entries: &[Entry],
) -> Result<(PathBuf, usize, PathBuf), String> {
    let stem = package_stem_for(product, version, triple);
    let bytes = if is_windows(triple) {
        write_zip(&stem, entries)
    } else {
        write_tar_gz(&stem, entries)
    }
    .map_err(|e| format!("cannot write the archive: {e}"))?;
    let name = archive_name_for(product, version, triple);
    let archive_path = out_dir.join(&name);
    fs::write(&archive_path, &bytes).map_err(|e| e.to_string())?;
    let checksum_path = out_dir.join(format!("{name}.sha256"));
    fs::write(&checksum_path, checksum_line(&sha256_hex(&bytes), &name))
        .map_err(|e| e.to_string())?;
    Ok((archive_path, bytes.len(), checksum_path))
}

/// The README's screenshots are repo-relative (`docs/user/images/x.png`),
/// which break once the README sits in a release archive. Point them at
/// GitHub's raw view instead of bundling the images.
fn absolute_image_links(readme: &str) -> String {
    const REL: &str = "](docs/user/images/";
    const ABS: &str = "](https://github.com/Poulpi-Lab/GitPoulpi/blob/main/docs/user/images/";
    let mut out = String::with_capacity(readme.len() + 512);
    let mut rest = readme;
    while let Some(i) = rest.find(REL) {
        out.push_str(&rest[..i]);
        out.push_str(ABS);
        rest = &rest[i + REL.len()..];
        match rest.find(')') {
            Some(j) => {
                out.push_str(&rest[..j]);
                out.push_str("?raw=true");
                rest = &rest[j..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

fn host_triple() -> Result<String, String> {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let out = Command::new(rustc)
        .arg("-vV")
        .output()
        .map_err(|e| format!("cannot run rustc: {e}"))?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "rustc -vV printed no host line".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn readme_images_become_absolute_urls() {
        let out = absolute_image_links("a ![x](docs/user/images/a.png) b [d](docs/user/x.md)");
        assert_eq!(
            out,
            "a ![x](https://github.com/Poulpi-Lab/GitPoulpi/blob/main/docs/user/images/a.png?raw=true) b [d](docs/user/x.md)"
        );
    }

    use super::*;
    use std::io::Read;

    fn sample() -> Vec<Entry> {
        vec![
            Entry {
                name: "gitpoulpi".into(),
                data: b"binary".to_vec(),
                executable: true,
            },
            Entry {
                name: "INSTALL.txt".into(),
                data: b"hello".to_vec(),
                executable: false,
            },
        ]
    }

    #[test]
    fn the_archive_marker_says_channel_archive() {
        let e = marker_entry("0.2.0", "x86_64-unknown-linux-gnu");
        let m = gitpoulpi_config::release::Marker::parse(&String::from_utf8(e.data).unwrap());
        assert_eq!(
            m.unwrap().channel,
            Some(gitpoulpi_config::release::InstallChannel::Archive)
        );
    }

    #[test]
    fn package_marker_writes_each_channel_and_refuses_others() {
        use gitpoulpi_config::release::{InstallChannel, Marker};
        for c in InstallChannel::ALL {
            let text = package_marker_text(c.as_str(), "1.2.3", "t", None).unwrap();
            let m = Marker::parse(&text).unwrap();
            assert_eq!(
                (m.version.as_str(), m.target.as_str(), m.channel, m.feed),
                ("1.2.3", "t", Some(c), None)
            );
        }
        let with_feed = package_marker_text("choco-internal", "1.2.3", "t", Some("https://f/"));
        assert_eq!(
            Marker::parse(&with_feed.unwrap()).unwrap().feed.as_deref(),
            Some("https://f/")
        );
        assert!(package_marker_text("cargo", "1", "t", None).is_err());
        assert!(package_marker_text("snap", "1", "t", None).is_err());
        assert!(package_marker_text("apt", "", "t", None).is_err());
    }

    #[test]
    fn a_desktop_package_marker_names_the_product_and_a_terminal_one_does_not() {
        use gitpoulpi_config::release::Marker;
        let text = package_marker_text_for(Product::Desktop, "msi", "1.2.3", "t", None).unwrap();
        assert!(text.contains("product=desktop\n"), "{text}");
        assert_eq!(Marker::parse(&text).unwrap().product, Product::Desktop);
        let terminal = package_marker_text("msi", "1.2.3", "t", None).unwrap();
        assert!(!terminal.contains("product="), "{terminal}");
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("marker");
        let args: Vec<String> = [
            "--channel",
            "apt",
            "--version",
            "0.3.0",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--product",
            "desktop",
            "--out",
        ]
        .into_iter()
        .map(String::from)
        .chain([out.to_string_lossy().into_owned()])
        .collect();
        assert_eq!(package_marker(&args), Ok(0));
        let m = Marker::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(m.product, Product::Desktop);
        let mut bad = args.clone();
        bad[7] = "tablet".into();
        assert!(package_marker(&bad).is_err());
    }

    #[test]
    fn package_marker_writes_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("marker");
        let args: Vec<String> = [
            "--channel",
            "apt",
            "--version",
            "0.3.0",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--out",
            out.to_str().unwrap(),
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(package_marker(&args), Ok(0));
        let m = gitpoulpi_config::release::Marker::parse(&fs::read_to_string(&out).unwrap());
        assert_eq!(
            m.unwrap().channel,
            Some(gitpoulpi_config::release::InstallChannel::Apt)
        );
        assert!(package_marker(&args[..6]).is_err(), "--out is required");
    }

    #[test]
    fn checksum_lines_parse_and_latest_json_is_sorted_and_complete() {
        let hex = "ab".repeat(32);
        let line = checksum_line(&hex, "gitpoulpi-1.0.0-x.tar.gz");
        assert_eq!(
            parse_checksum_line(&line),
            Some((hex.clone(), "gitpoulpi-1.0.0-x.tar.gz".into()))
        );
        assert_eq!(parse_checksum_line("short  name"), None);
        assert_eq!(parse_checksum_line(""), None);
        let json = latest_json(
            "1.0.0",
            "Notes",
            &[
                (hex.clone(), "b.zip".into()),
                ("cd".repeat(32), "a.tar.gz".into()),
            ],
        );
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["version"], "1.0.0");
        assert_eq!(v["notes"], "Notes");
        assert_eq!(v["assets"]["b.zip"], hex);
        let names: Vec<&String> = v["assets"].as_object().unwrap().keys().collect();
        assert_eq!(names, ["a.tar.gz", "b.zip"]);
    }

    #[test]
    fn package_manifests_reads_the_sha256_files_of_a_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let hex = "0f".repeat(32);
        fs::write(
            tmp.path().join("gitpoulpi-1.0.0-x.zip.sha256"),
            checksum_line(&hex, "gitpoulpi-1.0.0-x.zip"),
        )
        .unwrap();
        fs::write(tmp.path().join("other.txt"), "ignored").unwrap();
        let args: Vec<String> = ["--dir", tmp.path().to_str().unwrap(), "--version", "1.0.0"]
            .map(String::from)
            .to_vec();
        assert_eq!(package_manifests(&args), Ok(0));
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(tmp.path().join("latest.json")).unwrap())
                .unwrap();
        assert_eq!(v["assets"]["gitpoulpi-1.0.0-x.zip"], hex);
        let empty = tempfile::tempdir().unwrap();
        let bad: Vec<String> = ["--dir", empty.path().to_str().unwrap()]
            .map(String::from)
            .to_vec();
        assert!(package_manifests(&bad).is_err());
    }

    #[test]
    fn the_marker_names_the_version_and_target() {
        let e = marker_entry("0.2.0", "x86_64-pc-windows-msvc");
        assert_eq!(e.name, ".gitpoulpi-dist");
        let m = gitpoulpi_config::release::Marker::parse(&String::from_utf8(e.data).unwrap());
        assert_eq!(m.unwrap().target, "x86_64-pc-windows-msvc");
    }

    #[test]
    fn dist_files_are_the_archive_names_and_tui_and_mcp_come_from_the_shim() {
        use gitpoulpi_config::release::{build_packages, built_binary, BINARIES};
        assert_eq!(BINARIES, super::BINARIES);
        assert_eq!(built_binary("gitpoulpi-tui"), Some("gitpoulpi-shim"));
        assert_eq!(built_binary("gitpoulpi-mcp"), Some("gitpoulpi-shim"));
        assert_eq!(built_binary("gitpoulpi"), Some("gitpoulpi"));
        assert_eq!(built_binary("gitpoulpi-launch"), Some("gitpoulpi-launch"));
        let p = build_packages();
        assert!(!p.contains(&"gitpoulpi-tui") && !p.contains(&"gitpoulpi-mcp"));
        assert!(p.contains(&"gitpoulpi-shim"));
    }

    fn desktop_programs(target: &str) -> Vec<Entry> {
        Product::Desktop
            .binaries()
            .iter()
            .map(|b| Entry {
                name: exe_name(b, target),
                data: format!("bin {b}").into_bytes(),
                executable: true,
            })
            .collect()
    }

    fn desktop_docs() -> Vec<Entry> {
        [
            "INSTALL.txt",
            "README.md",
            "LICENSE",
            crate::licenses::OUTPUT,
            DESKTOP_LICENSES_IN_ARCHIVE,
            DESKTOP_NOTICES_IN_ARCHIVE,
        ]
        .iter()
        .map(|n| Entry {
            name: (*n).into(),
            data: n.as_bytes().to_vec(),
            executable: false,
        })
        .collect()
    }

    fn assets() -> DesktopAssets {
        DesktopAssets {
            png_256: b"png256".to_vec(),
            png_512: b"png512".to_vec(),
            svg: b"<svg/>".to_vec(),
            ico: b"ico".to_vec(),
            desktop_entry: b"[Desktop Entry]\n".to_vec(),
        }
    }

    /// The paths of a packed archive, read back from its bytes, with modes.
    fn tar_paths(bytes: &[u8]) -> Vec<(String, u32)> {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
        archive
            .entries()
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (
                    e.path().unwrap().to_string_lossy().into_owned(),
                    e.header().mode().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn the_linux_desktop_archive_has_every_program_the_marker_and_the_menu_entry() {
        let t = "x86_64-unknown-linux-gnu";
        let entries = desktop_entries("1.8.0", t, desktop_programs(t), desktop_docs(), &assets());
        let stem = package_stem_for(Product::Desktop, "1.8.0", t);
        assert_eq!(stem, "gitpoulpi-desktop-1.8.0-x86_64-unknown-linux-gnu");
        let paths = tar_paths(&write_tar_gz(&stem, &entries).unwrap());
        let has = |p: &str, mode: u32| {
            assert!(
                paths.contains(&(format!("{stem}/{p}"), mode)),
                "{p} {mode:o} missing from {paths:?}"
            )
        };
        for b in Product::Desktop.binaries() {
            has(b, 0o755);
        }
        has(".gitpoulpi-dist", 0o644);
        has("share/applications/gitpoulpi-desktop.desktop", 0o644);
        has(
            "share/icons/hicolor/256x256/apps/gitpoulpi-desktop.png",
            0o644,
        );
        has(
            "share/icons/hicolor/512x512/apps/gitpoulpi-desktop.png",
            0o644,
        );
        has(
            "share/icons/hicolor/scalable/apps/gitpoulpi-desktop.svg",
            0o644,
        );
        for d in desktop_docs() {
            has(&d.name, 0o644);
        }
        // The marker names the desktop product with the archive channel.
        let marker = entries
            .iter()
            .find(|e| e.name == ".gitpoulpi-dist")
            .unwrap();
        let m = gitpoulpi_config::release::Marker::parse(&String::from_utf8_lossy(&marker.data))
            .unwrap();
        assert_eq!(m.product, Product::Desktop);
        assert_eq!(
            m.channel,
            Some(gitpoulpi_config::release::InstallChannel::Archive)
        );
        assert_eq!((m.version.as_str(), m.target.as_str()), ("1.8.0", t));
        // Nothing Windows or macOS.
        assert!(paths
            .iter()
            .all(|(p, _)| !p.contains(".app/") && !p.ends_with(".ico")));
    }

    #[test]
    fn the_windows_desktop_archive_is_a_zip_of_exes_with_the_icon() {
        let t = "x86_64-pc-windows-msvc";
        let entries = desktop_entries("1.8.0", t, desktop_programs(t), desktop_docs(), &assets());
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        for b in Product::Desktop.binaries() {
            assert!(names.contains(&exe_name(b, t).as_str()), "{b}");
        }
        assert!(names.contains(&"gitpoulpi-desktop.exe"));
        assert!(names.contains(&"gitpoulpi-desktop.ico"));
        assert!(names.contains(&".gitpoulpi-dist"));
        assert!(!names.iter().any(|n| n.starts_with("share/")));
        let stem = package_stem_for(Product::Desktop, "1.8.0", t);
        let bytes = write_zip(&stem, &entries).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(zip
            .by_name(&format!("{stem}/gitpoulpi-desktop.exe"))
            .is_ok());
    }

    #[test]
    fn the_macos_desktop_archive_is_an_app_bundle() {
        let t = "aarch64-apple-darwin";
        let entries = desktop_entries("1.8.0", t, desktop_programs(t), desktop_docs(), &assets());
        let app = "GitPoulpi Desktop.app/Contents";
        let find = |n: &str| entries.iter().find(|e| e.name == n);
        for b in Product::Desktop.binaries() {
            let e = find(&format!("{app}/MacOS/{b}")).unwrap_or_else(|| panic!("{b}"));
            assert!(e.executable);
        }
        assert!(find(&format!("{app}/MacOS/.gitpoulpi-dist")).is_some());
        let plist =
            String::from_utf8(find(&format!("{app}/Info.plist")).unwrap().data.clone()).unwrap();
        assert!(
            plist.contains("<key>CFBundleExecutable</key>\n  <string>gitpoulpi-desktop</string>")
        );
        assert!(plist.contains("<string>1.8.0</string>"));
        assert!(plist.contains("GitPoulpi Desktop"));
        let icon = &find(&format!("{app}/Resources/gitpoulpi-desktop.icns"))
            .unwrap()
            .data;
        assert_eq!(&icon[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(icon[4..8].try_into().unwrap()) as usize,
            icon.len()
        );
        // The bundle carries the notices; the docs also sit at the top.
        assert!(find(&format!("{app}/Resources/LICENSE")).is_some());
        assert!(find(&format!("{app}/Resources/{DESKTOP_LICENSES_IN_ARCHIVE}")).is_some());
        assert!(find("LICENSE").is_some() && find("INSTALL.txt").is_some());
        assert!(!entries.iter().any(|e| e.name == "gitpoulpi-desktop"));
    }

    #[test]
    fn icns_entries_are_length_prefixed() {
        let bytes = icns(&[(*b"ic08", b"ab"), (*b"ic09", b"cde")]);
        assert_eq!(bytes.len(), 8 + 10 + 11);
        assert_eq!(&bytes[8..12], b"ic08");
        assert_eq!(u32::from_be_bytes(bytes[12..16].try_into().unwrap()), 10);
        assert_eq!(&bytes[18..22], b"ic09");
    }

    #[test]
    fn the_desktop_version_must_be_the_release_version() {
        let manifest = |v: &str| {
            format!("[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{v}\"\n")
        };
        assert_eq!(
            workspace_version(&manifest("1.7.0")).as_deref(),
            Some("1.7.0")
        );
        assert!(check_desktop_version("1.7.0", &manifest("1.7.0")).is_ok());
        let err = check_desktop_version("1.8.0", &manifest("1.7.0")).unwrap_err();
        assert!(err.contains("1.7.0") && err.contains("1.8.0"), "{err}");
        assert!(check_desktop_version("1.7.0", "[workspace]\n").is_err());
        // The real files agree.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let desktop = fs::read_to_string(root.join("desktop/Cargo.toml")).unwrap();
        assert!(check_desktop_version(env!("CARGO_PKG_VERSION"), &desktop).is_ok());
    }

    #[test]
    fn only_picks_one_product_and_the_desktop_builds_apart() {
        assert_eq!(
            parse_only(None),
            Ok(Products {
                terminal: true,
                desktop: true
            })
        );
        assert!(parse_only(Some("terminal")).is_ok_and(|p| p.terminal && !p.desktop));
        assert!(parse_only(Some("desktop")).is_ok_and(|p| !p.terminal && p.desktop));
        assert!(parse_only(Some("both")).is_err());
        let root = Path::new("/repo");
        assert_eq!(
            desktop_target_dir(root, None),
            Path::new("/repo/desktop/target")
        );
        assert_eq!(
            desktop_target_dir(root, Some(Path::new("/t"))),
            Path::new("/t/desktop")
        );
    }

    #[test]
    fn the_desktop_install_text_names_the_window_for_each_platform() {
        let w = desktop_install_text("1.8.0", "x86_64-pc-windows-msvc");
        assert!(w.contains("gitpoulpi-desktop.exe") && w.contains("setup.exe"));
        let m = desktop_install_text("1.8.0", "aarch64-apple-darwin");
        assert!(m.contains("GitPoulpi Desktop.app") && m.contains("quarantine"));
        let l = desktop_install_text("1.8.0", "x86_64-unknown-linux-gnu");
        assert!(l.contains("install.sh --product desktop") && !l.contains(".exe"));
        for text in [w, m, l] {
            assert!(!text.contains('\u{2014}'));
        }
    }

    #[test]
    fn install_text_names_the_files_of_that_platform() {
        let w = install_text("0.1.0", "x86_64-pc-windows-msvc");
        assert!(w.contains("gitpoulpi-mcp.exe") && w.contains("PATH"));
        let l = install_text("0.1.0", "x86_64-unknown-linux-gnu");
        assert!(l.contains("~/.local/bin") && !l.contains(".exe"));
    }

    #[test]
    fn sha256_matches_the_known_vector_and_the_line_is_sha256sum_shaped() {
        let hex = sha256_hex(b"abc");
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(checksum_line(&hex, "a.zip"), format!("{hex}  a.zip\n"));
    }

    #[test]
    fn tar_gz_has_a_top_level_dir_and_keeps_modes() {
        let bytes = write_tar_gz("gitpoulpi-0.1.0-x", &sample()).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(&bytes[..]));
        let mut seen = Vec::new();
        for entry in archive.entries().unwrap() {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().to_string_lossy().into_owned();
            let mode = entry.header().mode().unwrap();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            seen.push((path, mode, body));
        }
        assert_eq!(
            seen,
            vec![
                (
                    "gitpoulpi-0.1.0-x/gitpoulpi".into(),
                    0o755,
                    b"binary".to_vec()
                ),
                (
                    "gitpoulpi-0.1.0-x/INSTALL.txt".into(),
                    0o644,
                    b"hello".to_vec()
                ),
            ]
        );
    }

    #[test]
    fn zip_has_a_top_level_dir_and_the_contents() {
        let bytes = write_zip("gitpoulpi-0.1.0-x", &sample()).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        let mut body = String::new();
        archive
            .by_name("gitpoulpi-0.1.0-x/INSTALL.txt")
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        assert_eq!(body, "hello");
        assert!(archive.by_name("gitpoulpi-0.1.0-x/gitpoulpi").is_ok());
    }
}
