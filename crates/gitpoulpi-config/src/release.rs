//! How a release archive is named, shared by `xtask dist` (which writes the
//! files) and the update check (which looks for the one matching the running
//! build). One function, so the two can never disagree about a name.

/// The binaries a release archive ships (without the platform suffix).
///
/// `gitpoulpi-launch` is the console-less program the Windows shortcuts run
/// (`gitpoulpi launch` without a console flash); it ships everywhere so an
/// install is the same set of files on every OS.
pub const BINARIES: [&str; 5] = [
    "gitpoulpi-tui",
    "gitpoulpi",
    "gitpoulpi-mcp",
    "gitpoulpi-launch",
    "gitpoulpi-updater",
];

/// Where an archive file comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltFrom {
    /// A binary of this cargo package, copied under its own name.
    Package(&'static str),
    /// A copy of the `gitpoulpi-shim` binary under the archive name: a
    /// stub that starts the `gitpoulpi` next to it as that persona.
    Shim,
}

/// The cargo package `xtask dist` builds the shim from.
pub const SHIM_PACKAGE: &str = "gitpoulpi-shim";
/// The shim's binary name (what cargo writes).
pub const SHIM_BINARY: &str = "gitpoulpi-shim";

/// How each name of [`BINARIES`] is produced. The archive file names stay
/// the old ones (an old updater relies on them); only the source changed.
pub const BUILT_FROM: [(&str, BuiltFrom); 5] = [
    ("gitpoulpi-tui", BuiltFrom::Shim),
    ("gitpoulpi", BuiltFrom::Package("gitpoulpi-cli")),
    ("gitpoulpi-mcp", BuiltFrom::Shim),
    ("gitpoulpi-launch", BuiltFrom::Package("gitpoulpi-cli")),
    ("gitpoulpi-updater", BuiltFrom::Package("gitpoulpi-updater")),
];

/// The package `-p` list a release build needs: every package of
/// [`BUILT_FROM`] once (the shim package for the shim copies).
pub fn build_packages() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for (_, from) in BUILT_FROM {
        let p = match from {
            BuiltFrom::Package(p) => p,
            BuiltFrom::Shim => SHIM_PACKAGE,
        };
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// The binary name cargo writes for archive file `name` (no suffix).
pub fn built_binary(name: &str) -> Option<&'static str> {
    BUILT_FROM
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(n, f)| match f {
            BuiltFrom::Shim => SHIM_BINARY,
            BuiltFrom::Package(_) => *n,
        })
}

/// The windowed program of GitPoulpi Desktop (the app of `desktop/`, its own
/// cargo workspace).
pub const DESKTOP_BINARY: &str = "gitpoulpi-desktop";
/// The cargo package of [`DESKTOP_BINARY`] in the `desktop/` workspace.
pub const DESKTOP_PACKAGE: &str = "gitpoulpi-desktop";

/// What a GitPoulpi Desktop archive ships: the terminal product's programs
/// (the window starts or joins the same per-session daemon, and its launcher,
/// update and uninstall steps run the `gitpoulpi` beside it), then the
/// windowed program.
pub const DESKTOP_BINARIES: [&str; 6] = [
    "gitpoulpi-tui",
    "gitpoulpi",
    "gitpoulpi-mcp",
    "gitpoulpi-launch",
    "gitpoulpi-updater",
    DESKTOP_BINARY,
];

/// The bundle a macOS GitPoulpi Desktop archive carries; the programs and
/// the marker live in its `Contents/MacOS`.
pub const MACOS_APP: &str = "GitPoulpi Desktop.app";

/// Which of the two products of a release an archive, a package or an
/// install is. A release ships both under one version; they differ in their
/// asset names, their programs and each channel's package name. The marker
/// records it (`product=desktop`); a marker without the line is the terminal
/// product, so every marker written before the desktop shipped reads as what
/// it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Product {
    /// GitPoulpi: the terminal UI, the CLI and the MCP server.
    #[default]
    Terminal,
    /// GitPoulpi Desktop: the windowed program plus the terminal programs.
    Desktop,
}

impl Product {
    pub const ALL: [Product; 2] = [Product::Terminal, Product::Desktop];

    /// The value of the marker's `product=` line.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::Desktop => "desktop",
        }
    }

    /// Exact spelling only; anything else is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == text)
    }

    /// The asset prefix and package name: `gitpoulpi` or `gitpoulpi-desktop`.
    pub fn package(self) -> &'static str {
        match self {
            Self::Terminal => "gitpoulpi",
            Self::Desktop => "gitpoulpi-desktop",
        }
    }

    /// The name people see: `GitPoulpi` or `GitPoulpi Desktop`.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Terminal => "GitPoulpi",
            Self::Desktop => "GitPoulpi Desktop",
        }
    }

    /// The program names (no suffix) an archive of this product carries.
    pub fn binaries(self) -> &'static [&'static str] {
        match self {
            Self::Terminal => &BINARIES,
            Self::Desktop => &DESKTOP_BINARIES,
        }
    }

    /// The folder, inside the archive's top-level directory, that holds the
    /// programs and the marker: the bundle's `Contents/MacOS` for the desktop
    /// on macOS, else the top-level directory itself (`""`).
    pub fn payload_dir(self, target: &str) -> String {
        if self == Self::Desktop && target.contains("apple-darwin") {
            format!("{MACOS_APP}/Contents/MacOS")
        } else {
            String::new()
        }
    }

    /// Whether a release builds this product for `target`: the desktop has no
    /// aarch64 Linux build.
    pub fn ships_for(self, target: &str) -> bool {
        match self {
            Self::Terminal => true,
            Self::Desktop => !(target.contains("linux") && target.starts_with("aarch64")),
        }
    }
}

/// The binary name cargo writes for archive file `name` of `product` (no
/// suffix): [`built_binary`], plus the windowed program for the desktop.
pub fn built_binary_for(product: Product, name: &str) -> Option<&'static str> {
    match (product, name) {
        (Product::Desktop, DESKTOP_BINARY) => Some(DESKTOP_BINARY),
        _ => built_binary(name),
    }
}

/// Program names a release no longer ships (without the platform suffix).
/// Empty for now: the archive still carries every name of [`BINARIES`].
/// When a name moves here, the updater deletes its file and its `.old` copy
/// after a successful swap, `gitpoulpi uninstall` removes it, and a restart
/// that was recorded against it (see the updater's relaunch mapping) starts
/// `gitpoulpi` instead. Never add a name here in the same release that
/// removes it from the archive: an old updater would leave a stale copy.
pub const RETIRED: [&str; 0] = [];

/// Whether `stem` (a program name without suffix, any case) is in `retired`.
pub fn is_retired_in(retired: &[&str], stem: &str) -> bool {
    retired.iter().any(|r| r.eq_ignore_ascii_case(stem))
}

/// The file names of `retired` for `target` (with the platform suffix).
pub fn retired_names_in(retired: &[&str], target: &str) -> Vec<String> {
    retired.iter().map(|b| exe_name(b, target)).collect()
}

/// The file names of [`RETIRED`] for `target`.
pub fn retired_names(target: &str) -> Vec<String> {
    retired_names_in(&RETIRED, target)
}

/// The file `xtask dist` writes next to the binaries inside a release
/// archive. A running build may replace itself (the self-updater of
/// the updates-and-install design, slice B) only when this
/// file sits next to its exe: a `cargo` build never has one.
pub const MARKER_FILE: &str = ".gitpoulpi-dist";

/// The Docker Hub repository of the container image. One constant: the update
/// panel, the docs and the release workflow all read this name, so a namespace
/// change is a one-line edit (GHCR mirrors it under `ghcr.io/poulpi-lab/`).
pub const DOCKER_IMAGE: &str = "poulpilab/gitpoulpi";

/// How an install got onto the machine: the marker's `channel=` line. It
/// decides what the app may do about an update (the install-channels design).
/// `cargo` is deliberately not a value: a cargo build has no marker, so it is
/// recognized by cargo's own install record instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallChannel {
    Archive,
    InnoUser,
    InnoMachine,
    Choco,
    ChocoInternal,
    Winget,
    Scoop,
    Homebrew,
    Apt,
    Msi,
    Aur,
    Docker,
}

impl InstallChannel {
    pub const ALL: [InstallChannel; 12] = [
        Self::Archive,
        Self::InnoUser,
        Self::InnoMachine,
        Self::Choco,
        Self::ChocoInternal,
        Self::Winget,
        Self::Scoop,
        Self::Homebrew,
        Self::Apt,
        Self::Msi,
        Self::Aur,
        Self::Docker,
    ];

    /// The value written after `channel=`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::InnoUser => "inno-user",
            Self::InnoMachine => "inno-machine",
            Self::Choco => "choco",
            Self::ChocoInternal => "choco-internal",
            Self::Winget => "winget",
            Self::Scoop => "scoop",
            Self::Homebrew => "homebrew",
            Self::Apt => "apt",
            Self::Msi => "msi",
            Self::Aur => "aur",
            Self::Docker => "docker",
        }
    }

    /// Exact spelling only; anything else is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

/// What the marker file says: the release the files belong to, and how they
/// were installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    pub version: String,
    pub target: String,
    /// `None` for a marker written before channels existed, and for a
    /// `channel=` value this build does not know (a newer marker read by an
    /// older build): both are "Legacy", never a guess.
    pub channel: Option<InstallChannel>,
    /// An internal Chocolatey feed URL written by an internalised package.
    pub feed: Option<String>,
    /// Which product the files are. Written as `product=desktop` for the
    /// desktop only, so a terminal marker stays what it always was.
    pub product: Product,
}

impl Marker {
    /// A marker with neither a channel nor a feed (what releases before the
    /// install-channels design wrote).
    pub fn new(version: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            version: version.into(),
            target: target.into(),
            channel: None,
            feed: None,
            product: Product::Terminal,
        }
    }

    /// `version=...` and `target=...`, then `channel=` / `feed=` only when
    /// set, one per line. Old builds ignore the extra lines.
    pub fn render(&self) -> String {
        let mut out = format!(
            "version={}
target={}
",
            self.version, self.target
        );
        if let Some(c) = self.channel {
            out.push_str(&format!(
                "channel={}
",
                c.as_str()
            ));
        }
        if let Some(f) = &self.feed {
            out.push_str(&format!(
                "feed={f}
"
            ));
        }
        if self.product != Product::Terminal {
            out.push_str(&format!("product={}\n", self.product.as_str()));
        }
        out
    }

    /// Reads [`Marker::render`]'s text; `None` when `version` or `target` is
    /// missing.
    pub fn parse(text: &str) -> Option<Self> {
        let field = |key: &str| {
            text.lines()
                .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(Self {
            version: field("version")?,
            target: field("target")?,
            channel: field("channel").and_then(|c| InstallChannel::parse(&c)),
            feed: field("feed"),
            // Only a missing line is the terminal product: a value this build
            // does not know is not an install it may fill with its programs.
            product: match field("product") {
                None => Product::Terminal,
                Some(p) => Product::parse(&p)?,
            },
        })
    }
}

/// Whether `target` (a Rust target triple) is a Windows one: it ships a
/// `.zip` of `.exe` files, everything else a `.tar.gz`.
pub fn is_windows(target: &str) -> bool {
    target.contains("windows")
}

/// `binary` with the platform's executable suffix.
pub fn exe_name(binary: &str, target: &str) -> String {
    if is_windows(target) {
        format!("{binary}.exe")
    } else {
        binary.to_string()
    }
}

/// `gitpoulpi-<version>-<target>`: the archive's stem and its top-level
/// directory, so extracting never spills files into the current directory.
pub fn package_stem(version: &str, target: &str) -> String {
    format!("gitpoulpi-{version}-{target}")
}

/// `gitpoulpi-<version>-<target>.zip` on Windows targets, `.tar.gz` elsewhere.
pub fn archive_name(version: &str, target: &str) -> String {
    archive_name_for(Product::Terminal, version, target)
}

/// [`package_stem`] of `product`: `gitpoulpi-desktop-<version>-<target>` for
/// the desktop.
pub fn package_stem_for(product: Product, version: &str, target: &str) -> String {
    format!("{}-{version}-{target}", product.package())
}

/// [`archive_name`] of `product`.
pub fn archive_name_for(product: Product, version: &str, target: &str) -> String {
    let ext = if is_windows(target) { "zip" } else { "tar.gz" };
    format!("{}.{ext}", package_stem_for(product, version, target))
}

/// [`installer_name`] of `product`.
pub fn installer_name_for(product: Product, version: &str, target: &str) -> String {
    format!("{}-setup.exe", package_stem_for(product, version, target))
}

/// `gitpoulpi-<version>-<target>-setup.exe`: the Windows installer
/// (`packaging/windows/gitpoulpi.iss`) the release workflow builds from the
/// zip, uploaded next to it. Kept here so the script, the workflow and the
/// tests that tie them together agree on one name.
pub fn installer_name(version: &str, target: &str) -> String {
    format!("{}-setup.exe", package_stem(version, target))
}

/// The target triple of the running build, as far as the release workflow
/// names them (`x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`,
/// `aarch64-apple-darwin`, ...). Other combinations still get a plausible
/// triple: no release asset will match it, and the update notice then points
/// at the release page instead of an archive.
pub fn host_target() -> String {
    let arch = std::env::consts::ARCH;
    match std::env::consts::OS {
        "windows" => format!("{arch}-pc-windows-msvc"),
        "macos" => format!("{arch}-apple-darwin"),
        "linux" => format!("{arch}-unknown-linux-gnu"),
        other => format!("{arch}-unknown-{other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_from_covers_exactly_the_archive_names() {
        let names: Vec<&str> = BUILT_FROM.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, BINARIES);
    }

    #[test]
    fn tui_and_mcp_are_shim_copies_and_the_rest_are_real_binaries() {
        for (name, from) in BUILT_FROM {
            let shim = name == "gitpoulpi-tui" || name == "gitpoulpi-mcp";
            assert_eq!(from == BuiltFrom::Shim, shim, "{name}");
            let expect = if shim { SHIM_BINARY } else { name };
            assert_eq!(built_binary(name), Some(expect));
        }
        assert_eq!(built_binary("nope"), None);
    }

    #[test]
    fn a_release_builds_only_cli_updater_and_shim() {
        assert_eq!(
            build_packages(),
            ["gitpoulpi-shim", "gitpoulpi-cli", "gitpoulpi-updater"]
        );
    }

    #[test]
    fn archive_is_zip_on_windows_and_tar_gz_elsewhere() {
        assert_eq!(
            archive_name("0.1.0", "x86_64-pc-windows-msvc"),
            "gitpoulpi-0.1.0-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(
            archive_name("0.1.0", "x86_64-unknown-linux-gnu"),
            "gitpoulpi-0.1.0-x86_64-unknown-linux-gnu.tar.gz"
        );
        assert_eq!(
            archive_name("0.2.0", "aarch64-apple-darwin"),
            "gitpoulpi-0.2.0-aarch64-apple-darwin.tar.gz"
        );
    }

    #[test]
    fn the_marker_round_trips_and_needs_both_fields() {
        let m = Marker::new("0.2.0", "x86_64-unknown-linux-gnu");
        assert_eq!(Marker::parse(&m.render()), Some(m));
        assert_eq!(Marker::parse("version=0.2.0\n"), None);
        assert_eq!(Marker::parse(""), None);
    }

    #[test]
    fn windows_binaries_get_exe() {
        assert_eq!(
            exe_name("gitpoulpi", "x86_64-pc-windows-msvc"),
            "gitpoulpi.exe"
        );
        assert_eq!(
            exe_name("gitpoulpi", "x86_64-unknown-linux-gnu"),
            "gitpoulpi"
        );
    }

    #[test]
    fn the_host_target_names_this_build() {
        let t = host_target();
        assert!(t.starts_with(std::env::consts::ARCH), "{t}");
        assert_eq!(is_windows(&t), cfg!(windows));
    }

    #[test]
    fn the_marker_round_trips_with_channel_and_feed() {
        let m = Marker {
            channel: Some(InstallChannel::ChocoInternal),
            feed: Some("https://nexus.example/repository/choco/".into()),
            ..Marker::new("0.2.0", "x86_64-pc-windows-msvc")
        };
        let text = m.render();
        assert!(text.contains("channel=choco-internal\n"), "{text}");
        assert_eq!(Marker::parse(&text), Some(m));
    }

    #[test]
    fn channel_and_feed_lines_are_written_only_when_set() {
        let text = Marker::new("0.2.0", "t").render();
        assert_eq!(text, "version=0.2.0\ntarget=t\n");
    }

    #[test]
    fn an_old_marker_parses_as_legacy_and_old_builds_read_a_new_one() {
        let old = Marker::parse("version=0.1.0\ntarget=t\n").unwrap();
        assert_eq!((old.channel, old.feed), (None, None));
        // The extra lines of a new marker must not break the old parse rule.
        let new = "version=0.3.0\ntarget=t\nchannel=apt\nfuture=1\n";
        assert_eq!(
            Marker::parse(new).unwrap().channel,
            Some(InstallChannel::Apt)
        );
    }

    #[test]
    fn every_channel_spelling_round_trips_and_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in InstallChannel::ALL {
            assert_eq!(InstallChannel::parse(c.as_str()), Some(c));
            assert!(seen.insert(c.as_str()), "{c:?} repeats a spelling");
            let m = Marker {
                channel: Some(c),
                ..Marker::new("1.0.0", "t")
            };
            assert_eq!(Marker::parse(&m.render()).unwrap().channel, Some(c));
        }
    }

    #[test]
    fn an_unknown_channel_is_legacy_not_a_parse_failure() {
        assert_eq!(InstallChannel::parse("snap"), None);
        assert_eq!(InstallChannel::parse("Archive"), None);
        assert_eq!(InstallChannel::parse("cargo"), None, "never a marker value");
        let m = Marker::parse("version=1.0.0\ntarget=t\nchannel=snap\n").unwrap();
        assert_eq!(m.channel, None);
    }

    #[test]
    fn the_desktop_ships_every_terminal_program_and_its_window_last() {
        assert_eq!(Product::Terminal.binaries(), BINARIES);
        let desktop = Product::Desktop.binaries();
        assert_eq!(&desktop[..BINARIES.len()], BINARIES);
        assert_eq!(desktop.last(), Some(&DESKTOP_BINARY));
        assert_eq!(desktop.len(), BINARIES.len() + 1);
        assert_eq!(
            built_binary_for(Product::Desktop, DESKTOP_BINARY),
            Some(DESKTOP_BINARY)
        );
        assert_eq!(built_binary_for(Product::Terminal, DESKTOP_BINARY), None);
        for name in BINARIES {
            assert_eq!(built_binary_for(Product::Desktop, name), built_binary(name));
        }
        // The desktop is built in its own workspace, never by the terminal build.
        assert!(!build_packages().contains(&DESKTOP_PACKAGE));
    }

    #[test]
    fn the_terminal_asset_names_are_unchanged_and_the_desktop_has_its_own() {
        for t in [
            "x86_64-pc-windows-msvc",
            "x86_64-unknown-linux-gnu",
            "aarch64-apple-darwin",
        ] {
            assert_eq!(
                archive_name_for(Product::Terminal, "1.8.0", t),
                archive_name("1.8.0", t)
            );
            assert_eq!(
                installer_name_for(Product::Terminal, "1.8.0", t),
                installer_name("1.8.0", t)
            );
            assert_eq!(
                package_stem_for(Product::Terminal, "1.8.0", t),
                package_stem("1.8.0", t)
            );
        }
        assert_eq!(
            archive_name_for(Product::Desktop, "1.8.0", "x86_64-pc-windows-msvc"),
            "gitpoulpi-desktop-1.8.0-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(
            archive_name_for(Product::Desktop, "1.8.0", "x86_64-unknown-linux-gnu"),
            "gitpoulpi-desktop-1.8.0-x86_64-unknown-linux-gnu.tar.gz"
        );
        assert_eq!(
            installer_name_for(Product::Desktop, "1.8.0", "x86_64-pc-windows-msvc"),
            "gitpoulpi-desktop-1.8.0-x86_64-pc-windows-msvc-setup.exe"
        );
    }

    #[test]
    fn the_desktop_payload_is_the_bundle_on_macos_only() {
        assert_eq!(
            Product::Desktop.payload_dir("aarch64-apple-darwin"),
            "GitPoulpi Desktop.app/Contents/MacOS"
        );
        assert_eq!(
            Product::Desktop.payload_dir("x86_64-apple-darwin"),
            "GitPoulpi Desktop.app/Contents/MacOS"
        );
        assert_eq!(Product::Desktop.payload_dir("x86_64-unknown-linux-gnu"), "");
        assert_eq!(Product::Terminal.payload_dir("aarch64-apple-darwin"), "");
        assert!(Product::Desktop.ships_for("x86_64-unknown-linux-gnu"));
        assert!(Product::Desktop.ships_for("x86_64-pc-windows-msvc"));
        assert!(Product::Desktop.ships_for("aarch64-apple-darwin"));
        assert!(!Product::Desktop.ships_for("aarch64-unknown-linux-gnu"));
        assert!(Product::Terminal.ships_for("aarch64-unknown-linux-gnu"));
    }

    #[test]
    fn the_product_line_is_written_for_the_desktop_only() {
        let terminal = Marker {
            channel: Some(InstallChannel::Apt),
            ..Marker::new("1.8.0", "t")
        };
        // Byte for byte what a terminal install always had.
        assert_eq!(terminal.render(), "version=1.8.0\ntarget=t\nchannel=apt\n");
        let desktop = Marker {
            product: Product::Desktop,
            ..terminal.clone()
        };
        let text = desktop.render();
        assert!(text.ends_with("product=desktop\n"), "{text}");
        assert_eq!(Marker::parse(&text), Some(desktop));
        assert_eq!(Marker::parse(&terminal.render()), Some(terminal));
        // A marker from before the desktop is the terminal product; a product
        // this build does not know is not a marker it understands.
        let old = Marker::parse("version=1.7.0\ntarget=t\nchannel=archive\n").unwrap();
        assert_eq!(old.product, Product::Terminal);
        assert_eq!(
            Marker::parse("version=1.9.0\ntarget=t\nproduct=phone\n"),
            None
        );
        for p in Product::ALL {
            assert_eq!(Product::parse(p.as_str()), Some(p));
        }
    }

    #[test]
    fn the_docker_image_is_the_hub_name() {
        assert_eq!(DOCKER_IMAGE, "poulpilab/gitpoulpi");
    }
}
