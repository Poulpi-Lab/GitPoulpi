//! The installers (`packaging/`) and the release workflow name the same
//! files. Inno Setup and the workflow cannot run here, so these tests pin what
//! can drift: file names, the version placeholder, and the CLI commands the
//! scripts call.

use std::path::{Path, PathBuf};

use xtask::dist::{archive_name, exe_name, installer_name};

const WINDOWS: &str = "x86_64-pc-windows-msvc";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn the_inno_script_installs_the_archives_files_under_the_expected_name() {
    let iss = read("packaging/windows/gitpoulpi.iss");
    for bin in gitpoulpi_config::release::BINARIES {
        let exe = exe_name(bin, WINDOWS);
        assert!(
            iss.contains(&format!("{{#SourceDir}}\\{exe}")),
            "{exe} is not installed by the script"
        );
    }
    // The marker is not copied from the archive: the script writes it.
    assert!(!iss.contains(&format!(
        "{{#SourceDir}}\\{}",
        gitpoulpi_config::release::MARKER_FILE
    )));
    // The output name is the shared installer name with the version as a
    // placeholder: `installer_name` minus the extension.
    let expected = installer_name("{#AppVersion}", WINDOWS);
    let base = expected.strip_suffix(".exe").unwrap();
    assert!(
        iss.contains(&format!("OutputBaseFilename={base}")),
        "OutputBaseFilename must be {base}"
    );
    assert!(iss.contains("AppVersion={#AppVersion}"));
    assert!(iss.contains("#ifndef AppVersion"));
}

#[test]
fn the_inno_script_installs_per_user_and_shares_the_cli_with_settings() {
    let iss = read("packaging/windows/gitpoulpi.iss");
    assert!(iss.contains("PrivilegesRequired=lowest"));
    // `commandline` lets winget (/CURRENTUSER, /ALLUSERS) pick the scope, `dialog` lets the user.
    assert!(iss.contains("PrivilegesRequiredOverridesAllowed=commandline dialog"));
    assert!(iss.contains("UsePreviousPrivileges=yes"));
    for text in [
        "PrivilegesRequiredOverrideText1=",
        "PrivilegesRequiredOverrideText2=",
        "Only for me (no administrator rights; updates in place)",
        "For all users, in Program Files (updates ask for administrator approval)",
    ] {
        assert!(iss.contains(text), "override text `{text}`");
    }
    assert!(iss.contains("DefaultDirName={autopf}\\GitPoulpi"));
    for task in ["startmenu", "desktopicon", "addtopath"] {
        assert!(iss.contains(&format!("Name: \"{task}\"")), "task {task}");
    }
    for command in [
        "desktop shortcut install --where startmenu",
        "desktop shortcut install --where desktop",
        "path add",
        "alias create {code:GetAliasName}",
        "uninstall --keep-files",
    ] {
        assert!(iss.contains(command), "the script never runs `{command}`");
    }
    assert!(iss.contains("{param:ALIAS|gp}"), "default alias");
}

/// The channel the package or installer records, spelled as the marker's `channel=` value.
fn assert_channel(channel: &str) {
    assert!(
        gitpoulpi_config::release::InstallChannel::parse(channel).is_some(),
        "unknown channel {channel}"
    );
}

/// Every program a package ships. `gitpoulpi-updater` is listed ahead of `BINARIES` gaining it
/// (slice D of the install-channels design), so the templates are ready before the first release
/// that has it.
fn shipped_binaries() -> Vec<&'static str> {
    let mut all: Vec<&str> = gitpoulpi_config::release::BINARIES.to_vec();
    if !all.contains(&"gitpoulpi-updater") {
        all.push("gitpoulpi-updater");
    }
    all
}

use gitpoulpi_config::release::DOCKER_IMAGE;

#[test]
fn the_inno_script_writes_the_channel_marker_after_the_copy() {
    let iss = read("packaging/windows/gitpoulpi.iss");
    // The channel comes from /CHANNEL=, else from the privileges the user chose.
    assert!(iss.contains("{param:CHANNEL|}"));
    assert!(iss.contains("{param:FEED|}"));
    assert!(iss.contains("CurStep = ssInstall"));
    assert!(iss.contains("IsAdminInstallMode"));
    for channel in ["inno-user", "inno-machine"] {
        assert_channel(channel);
        assert!(iss.contains(&format!("'{channel}'")), "{channel}");
    }
    assert!(iss.contains("'channel=' + GetChannel"));
    assert!(iss.contains("'feed=' + Feed"));
    assert!(iss.contains(gitpoulpi_config::release::MARKER_FILE));
    // The old switch is gone: the channel, not a missing marker, decides what the app may do.
    for file in [
        "packaging/windows/gitpoulpi.iss",
        "packaging/chocolatey/tools/chocolateyinstall.ps1",
        "packaging/winget/GitPoulpi.GitPoulpi.installer.yaml",
    ] {
        assert!(!read(file).contains("NOSELFUPDATE"), "{file}");
    }
    assert!(iss.contains("gitpoulpi-updater.exe"));
}

/// The launcher names come from the channel in the marker (`GitPoulpi
/// (Chocolatey)`), so every command that names an installation (`desktop`,
/// `alias`, `path`) must run after the marker holds the final channel. Inno
/// runs its `[Run]` entries after the `ssInstall` step has copied the files and
/// before `ssPostInstall`, so the marker has to be written at the start of
/// `ssInstall`, and the archive's own marker (channel=archive) never copied.
#[test]
fn the_inno_marker_holds_its_final_channel_before_any_command_names_an_installation() {
    let iss = read("packaging/windows/gitpoulpi.iss");
    let (head, code) = iss.split_once("\n[Code]").expect("a [Code] section");
    // The marker is not a [Files] entry: a copy would bring channel=archive.
    let files = head
        .split("\n[Files]")
        .nth(1)
        .and_then(|s| s.split("\n[").next())
        .expect("a [Files] section");
    assert!(
        !files.contains(".gitpoulpi-dist"),
        "the archive's marker is copied, then rewritten after the commands ran"
    );
    // Written when the install step starts, never after it (ssPostInstall
    // comes after the [Run] entries).
    assert!(!code.contains("ssPostInstall"), "marker written too late");
    let step = code
        .split("procedure CurStepChanged")
        .nth(1)
        .expect("CurStepChanged");
    let at_install = step
        .find("CurStep = ssInstall")
        .expect("the ssInstall step");
    assert!(
        step[at_install..].contains("WriteMarker"),
        "WriteMarker runs at ssInstall"
    );
    // No command of the installer names an installation from [Code].
    for cmd in ["desktop shortcut", "alias create", "path add"] {
        assert!(!code.contains(cmd), "`{cmd}` runs from [Code]");
    }
    // The commands that do are [Run] entries, which Inno starts after the
    // install step: none may be a `postinstall` checkbox run or `before*`.
    let run = head.split("\n[Run]").nth(1).expect("a [Run] section");
    let run = run.split("\n[").next().unwrap();
    for line in run.lines().filter(|l| {
        ["desktop ", "alias ", "path "]
            .iter()
            .any(|c| l.contains(&format!("Parameters: \"{c}")))
    }) {
        assert!(!line.contains("postinstall"), "{line}");
    }
}

/// The MSI carries its marker (channel msi) as a file and runs no command that
/// names an installation at install time, only the uninstall one: there is no
/// order to get wrong, and this keeps it that way.
#[test]
fn the_msi_runs_no_installation_naming_command_at_install_time() {
    let wxs = read("packaging/msi/gitpoulpi.wxs");
    for cmd in ["desktop shortcut", "alias create", "path add", "desktop "] {
        assert!(!wxs.contains(cmd), "the MSI runs `{cmd}`");
    }
    assert!(wxs.contains("uninstall --keep-files"));
    assert!(wxs.contains("Name=\".gitpoulpi-dist\" Source=\"$(MarkerFile)\""));
}

/// XML forbids `--` inside a comment (WiX refuses the file with WIX0104), and only the Windows release job builds
/// the MSI, so a CLI flag quoted in a comment would first fail there.
#[test]
fn the_msi_comments_hold_no_double_hyphen() {
    let wxs = read("packaging/msi/gitpoulpi.wxs");
    for part in wxs.split("<!--").skip(1) {
        let body = part.split("-->").next().unwrap_or_default();
        assert!(
            !body.contains("--") && !body.ends_with('-'),
            "XML comment with '--': {body}"
        );
    }
}

#[test]
fn the_msi_ships_every_program_and_the_policy_properties() {
    let wxs = read("packaging/msi/gitpoulpi.wxs");
    for bin in shipped_binaries() {
        assert!(wxs.contains(&exe_name(bin, WINDOWS)), "{bin}");
    }
    assert!(wxs.contains(gitpoulpi_config::release::MARKER_FILE));
    assert!(wxs.contains("MajorUpgrade"));
    assert!(wxs.contains("UpgradeCode=\""));
    assert!(wxs.contains("HKLM"));
    for property in [
        "INSTALLFOLDER",
        "ADDTOPATH",
        "UPDATES_MODE",
        "UPDATES_PIN",
        "UPDATES_CHECK",
        "UPDATES_CHECK_URL",
        "UPDATES_MESSAGE",
    ] {
        assert!(wxs.contains(property), "{property}");
    }
    assert!(wxs.contains("SOFTWARE\\Policies\\GitPoulpi\\Updates"));
    // Removal runs `uninstall --keep-files` as the user and never fails the removal.
    assert!(wxs.contains("uninstall --keep-files"));
    assert!(wxs.contains("Impersonate=\"yes\"") && wxs.contains("Return=\"ignore\""));
    assert!(wxs.contains("REMOVE=&quot;ALL&quot;"));
    assert_channel("msi");
}

#[test]
fn the_release_workflow_builds_and_uploads_what_the_installers_are_named() {
    let yml = read(".github/workflows/release.yml");
    assert!(yml.contains("packaging/windows/gitpoulpi.iss"));
    assert!(yml.contains("choco install innosetup"));
    assert!(yml.contains("/DAppVersion=$version"));
    // The workflow builds the setup name from the same stem as the zip.
    let stem = "gitpoulpi-$version-${{ matrix.target }}";
    assert!(yml.contains(&format!("$stem = \"{stem}\"")));
    assert!(yml.contains("\"$stem-setup.exe\""));
    assert_eq!(
        installer_name("1", WINDOWS),
        format!(
            "{}-setup.exe",
            archive_name("1", WINDOWS).trim_end_matches(".zip")
        )
    );
    // The setup and its checksum are written into target/dist, which is what
    // the build job uploads; install.sh joins them in the publish job.
    assert!(yml.contains("/DOutputDir=$PWD\\target\\dist"));
    assert!(yml.contains("target/dist/gitpoulpi*.*"));
    assert!(yml.contains("cp packaging/install.sh dist/install.sh"));
    assert!(yml.contains("files: dist/*"));
}

#[test]
fn install_sh_calls_the_cli_commands_that_exist_and_knows_the_marker() {
    let sh = read("packaging/install.sh");
    for command in [
        "alias create",
        "path add",
        "desktop shortcut install",
        "uninstall",
    ] {
        assert!(sh.contains(command), "install.sh never runs `{command}`");
    }
    assert!(sh.contains(gitpoulpi_config::release::MARKER_FILE));
    for bin in gitpoulpi_config::release::BINARIES {
        assert!(sh.contains(bin), "{bin} is not mentioned");
    }
    // The archive name it downloads is the one `xtask dist` writes.
    assert!(sh.contains("gitpoulpi-$VERSION-$target.tar.gz"));
    assert_eq!(
        archive_name("1.2.3", "x86_64-unknown-linux-gnu"),
        "gitpoulpi-1.2.3-x86_64-unknown-linux-gnu.tar.gz"
    );
    for flag in [
        "--prefix",
        "--archive",
        "--alias",
        "--no-alias",
        "--no-path",
        "--desktop",
        "--yes",
        "--uninstall",
    ] {
        assert!(sh.contains(flag), "{flag}");
    }
}

#[test]
fn every_installer_ships_the_third_party_notices() {
    let notices = xtask::licenses::OUTPUT;
    assert!(read("packaging/install.sh").contains(notices));
    assert!(read("packaging/windows/gitpoulpi.iss").contains(notices));
    assert!(read("xtask/src/dist.rs").contains("licenses::OUTPUT"));
}

/// The package-manager templates (`packaging/{aur,scoop,winget,chocolatey,homebrew}`, plan
/// the release-and-packaging design) download release assets by name: a rename in
/// `gitpoulpi_config::release` must show up here, not in a broken package after a release.
#[test]
fn the_package_templates_name_the_release_assets_and_ship_every_binary() {
    const LINUX: &str = "x86_64-unknown-linux-gnu";
    const MAC_ARM: &str = "aarch64-apple-darwin";
    const MAC_INTEL: &str = "x86_64-apple-darwin";
    const DOWNLOAD: &str = "https://github.com/Poulpi-Lab/GitPoulpi/releases/download/releases/v";
    let marker = gitpoulpi_config::release::MARKER_FILE;
    let binaries = gitpoulpi_config::release::BINARIES;

    // (template, how it spells the version, the archives it downloads)
    let cases: [(&str, &str, &[&str]); 7] = [
        (
            "packaging/aur/gitpoulpi-bin/PKGBUILD",
            "${pkgver}",
            &[LINUX],
        ),
        ("packaging/scoop/gitpoulpi.json", "@VERSION@", &[WINDOWS]),
        ("packaging/scoop/gitpoulpi.json", "$version", &[WINDOWS]),
        (
            "packaging/homebrew/gitpoulpi.rb",
            "#{version}",
            &[MAC_ARM, MAC_INTEL, LINUX],
        ),
        (
            "packaging/winget/GitPoulpi.GitPoulpi.installer.yaml",
            "@VERSION@",
            &[],
        ),
        (
            "packaging/chocolatey/tools/chocolateyinstall.ps1",
            "@VERSION@",
            &[],
        ),
        ("packaging/aur/gitpoulpi/PKGBUILD", "${pkgver}", &[]),
    ];
    for (file, v, targets) in cases {
        let text = read(file);
        assert!(text.contains("TEMPLATE, NOT PUBLISHED"), "{file}");
        for target in targets {
            let asset = archive_name(v, target);
            assert!(
                text.contains(&format!("{DOWNLOAD}{v}/{asset}")),
                "{file}: {asset}"
            );
        }
    }
    let setup = installer_name("@VERSION@", WINDOWS);
    for file in [
        "packaging/winget/GitPoulpi.GitPoulpi.installer.yaml",
        "packaging/chocolatey/tools/chocolateyinstall.ps1",
    ] {
        assert!(
            read(file).contains(&format!("{DOWNLOAD}@VERSION@/{setup}")),
            "{file}"
        );
    }

    // Every package installs the marker with its own channel, and ships every program.
    // (file, the channel it records, a fragment that proves it)
    let recorded: [(&str, &str, &str); 5] = [
        ("packaging/aur/gitpoulpi-bin/PKGBUILD", "aur", "channel=aur"),
        ("packaging/aur/gitpoulpi/PKGBUILD", "aur", "channel=aur"),
        (
            "packaging/homebrew/gitpoulpi.rb",
            "homebrew",
            "channel=homebrew",
        ),
        ("packaging/scoop/gitpoulpi.json", "scoop", "channel=scoop"),
        ("packaging/docker/Dockerfile", "docker", "channel=docker"),
    ];
    for (file, channel, fragment) in recorded {
        assert_channel(channel);
        let text = read(file);
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(code.contains(fragment), "{file} never writes {fragment}");
        assert!(code.contains(marker), "{file} never installs {marker}");
    }
    for file in [
        "packaging/aur/gitpoulpi-bin/PKGBUILD",
        "packaging/aur/gitpoulpi/PKGBUILD",
        "packaging/homebrew/gitpoulpi.rb",
        "packaging/docker/Dockerfile",
    ] {
        let text = read(file);
        for bin in shipped_binaries() {
            assert!(text.contains(bin), "{file}: {bin}");
        }
    }
    // Scoop unpacks the whole zip (the updater with it) and rewrites the marker after install.
    let scoop = read("packaging/scoop/gitpoulpi.json");
    for bin in binaries {
        assert!(scoop.contains(&exe_name(bin, WINDOWS)), "scoop: {bin}");
    }
    assert!(
        !scoop.contains("Remove-Item"),
        "scoop must not delete the marker"
    );
    // Removal undoes this installation's launchers, aliases and folder entries (never an update's old version).
    assert!(
        scoop.contains("\"pre_uninstall\"") && scoop.contains("uninstall --keep-files"),
        "scoop pre_uninstall"
    );
    assert!(scoop.contains("$cmd -eq 'uninstall'"));
    // Chocolatey and winget run the Inno installer with /CHANNEL=, which the script writes into the marker.
    for (file, channel) in [
        (
            "packaging/winget/GitPoulpi.GitPoulpi.installer.yaml",
            "winget",
        ),
        ("packaging/chocolatey/tools/chocolateyinstall.ps1", "choco"),
    ] {
        assert_channel(channel);
        let text = read(file);
        assert!(text.contains("/CHANNEL="), "{file}");
        assert!(text.contains(channel), "{file}: {channel}");
    }
    assert!(read("packaging/winget/GitPoulpi.GitPoulpi.installer.yaml").contains("/CHANNEL=winget"));
    let choco = read("packaging/chocolatey/tools/chocolateyinstall.ps1");
    assert!(choco.contains("$channel = 'choco'"));
    assert!(
        choco.contains("Channel") && choco.contains("Feed"),
        "choco-internal parameters"
    );
    assert_channel("choco-internal");
    // The CLI package and install.sh.
    assert_channel("archive");
    assert!(read("packaging/install.sh").contains("channel=archive"));
    assert_channel("apt");
    let cli = read("crates/gitpoulpi-cli/Cargo.toml");
    for bin in shipped_binaries() {
        assert!(cli.contains(&format!("deb-stage/{bin}\"")), "deb: {bin}");
    }
    assert!(cli.contains("deb-stage/.gitpoulpi-dist"));
    assert!(cli.contains("[package.metadata.binstall]"));
    assert!(cli.contains("bin-dir = \"gitpoulpi-{ version }-{ target }/{ bin }{ binary-ext }\""));
    // winget and Chocolatey run the Inno installer, whose AppId is the
    // uninstall key winget calls ProductCode.
    let iss = read("packaging/windows/gitpoulpi.iss");
    let winget = read("packaging/winget/GitPoulpi.GitPoulpi.installer.yaml");
    let app_id = "8C1D3E5A-6B7F-4A29-9E0C-47A1B2C3D4E5";
    assert!(iss.contains(&format!("AppId={{{{{app_id}}}")));
    assert!(winget.contains(&format!("ProductCode: \"{{{app_id}}}_is1\"")));
}

/// The text of one job of `release.yml`: from `  <name>:` to the next job.
fn job(yml: &str, name: &str) -> String {
    let start = yml
        .find(&format!("\n  {name}:\n"))
        .unwrap_or_else(|| panic!("release.yml has no job {name}"))
        + 1;
    let mut end = yml.len();
    let mut offset = start;
    for (n, line) in yml[start..].split_inclusive('\n').enumerate() {
        // The next job (two spaces, a name and a colon) or a comment block between jobs.
        let next_job = line.starts_with("  ")
            && !line.starts_with("   ")
            && !line.starts_with("  #")
            && line.trim_end().ends_with(':');
        if n > 0 && (next_job || line.starts_with("  # ")) {
            end = offset;
            break;
        }
        offset += line.len();
    }
    yml[start..end].to_string()
}

/// The steps of a job: the text from each `      - ` list entry to the next.
fn steps(job_text: &str) -> Vec<String> {
    job_text
        .split("\n      - ")
        .skip(1)
        .map(|s| s.to_string())
        .collect()
}

#[test]
fn the_release_workflow_names_every_asset_and_runs_only_on_a_version_tag() {
    let yml = read(".github/workflows/release.yml");
    // Nothing runs without a pushed releases/v* tag (or a manual dispatch naming a tag).
    assert!(yml.contains("tags: ['releases/v*']"));
    assert!(!yml.contains("branches:"));
    assert!(!yml.contains("pull_request"));
    assert!(!yml.contains("schedule:"));
    // The matrix builds both Linux CPUs.
    assert!(yml.contains("target: aarch64-unknown-linux-gnu"));
    assert!(yml.contains("ubuntu-22.04-arm"));
    // The installers and packages of the build job, each with a checksum.
    assert!(yml.contains("packaging/msi/gitpoulpi.wxs"));
    assert!(yml.contains("wix build"));
    assert!(yml.contains("$stem.msi"));
    assert!(yml.contains("$msi.sha256"));
    assert!(yml.contains("cargo deb -p gitpoulpi-cli --no-build"));
    assert!(yml.contains("$deb.sha256"));
    assert!(yml.contains("--channel apt"));
    assert!(yml.contains("--channel msi"));
    assert!(yml.contains("package-marker"));
    // The publish job attaches latest.json next to install.sh, and the release uploads dist/*.
    assert!(yml.contains("latest.json"));
    assert!(yml.contains("files: dist/*"));
}

#[test]
fn every_channel_job_is_gated_and_skips_a_missing_secret() {
    let yml = read(".github/workflows/release.yml");
    for name in [
        "chocolatey",
        "winget",
        "scoop",
        "homebrew",
        "aur",
        "apt",
        "docker",
        "crates",
    ] {
        let text = job(&yml, name);
        assert!(text.contains("needs: publish"), "{name}");
        assert!(
            text.contains("vars.PUBLISH_PACKAGES == 'true'"),
            "{name}: no PUBLISH_PACKAGES gate"
        );
        assert!(
            text.contains("needs.publish.outputs.prerelease == 'false'"),
            "{name}: no pre-release gate"
        );
        assert!(text.contains("HAS"), "{name}: no secret flag");
        assert!(
            text.contains("::notice::"),
            "{name}: no notice for a missing secret"
        );
        // The docker job builds without a login (the gate is on its registry steps, tested below); in the
        // others every step is behind the flag, except the notice that says it is not set.
        if name == "docker" {
            continue;
        }
        for step in steps(&text) {
            let gated = step.contains("if: env.HAS") || step.contains("if: inputs.dry_run");
            assert!(gated, "{name}: ungated step\n{step}");
        }
    }
    // Pushes to other repositories go out as the App bot, never as a personal account.
    assert!(yml.contains("actions/create-github-app-token@"));
    assert!(yml.contains("vars.POULPI_BOT_APP_ID"));
    assert!(yml.contains("secrets.POULPI_BOT_PRIVATE_KEY"));
    for forbidden in ["PERSONAL", "GH_PAT", "secrets.PAT"] {
        assert!(!yml.contains(forbidden), "{forbidden}");
    }
    // Third-party actions are pinned by commit SHA (workflow_pins.rs checks every `uses:` of every workflow).
    for line in yml.lines().filter(|l| l.contains("uses: ")) {
        let reference = line
            .split("uses: ")
            .nth(1)
            .unwrap()
            .split('#')
            .next()
            .unwrap()
            .trim();
        let version = reference.split_once('@').map_or("", |(_, v)| v);
        assert!(version.len() == 40, "unpinned action: {line}");
    }
}

const CHANNEL_JOBS: [&str; 8] = [
    "chocolatey",
    "winget",
    "scoop",
    "homebrew",
    "aur",
    "apt",
    "docker",
    "crates",
];

/// The `if:` line of a step (empty when it has none).
fn step_if(step: &str) -> String {
    step.lines()
        .find(|l| l.trim_start().starts_with("if: ") || l.trim_start().starts_with("- if: "))
        .unwrap_or("")
        .to_string()
}

/// The step whose text contains `needle`.
fn step_with(job_text: &str, needle: &str) -> String {
    steps(job_text)
        .into_iter()
        .find(|s| s.contains(needle))
        .unwrap_or_else(|| panic!("no step contains {needle}"))
}

#[test]
fn a_dry_run_runs_publish_and_every_channel_job() {
    let yml = read(".github/workflows/release.yml");
    let publish = job(&yml, "publish");
    // `inputs` is empty on a tag push, so a job-level `!inputs.dry_run` would skip the rehearsal.
    assert!(!publish.contains("\n    if:"), "publish has a job-level if");
    for name in CHANNEL_JOBS {
        let text = job(&yml, name);
        let job_if = text
            .lines()
            .find(|l| l.starts_with("    if: "))
            .unwrap_or_else(|| panic!("{name}: no job-level if"));
        assert!(
            job_if.contains("${{ inputs.dry_run || ("),
            "{name}: a dry run must pass the job gate: {job_if}"
        );
        assert!(!job_if.contains("!inputs.dry_run"), "{name}: {job_if}");
    }
}

#[test]
fn every_side_effect_of_publish_is_off_in_a_dry_run() {
    let yml = read(".github/workflows/release.yml");
    let publish = job(&yml, "publish");
    for needle in [
        "uses: actions/attest-build-provenance@",
        "uses: softprops/action-gh-release@",
        "name: Upload the SBOM to Dependency-Track",
        "name: Sign the assets\n",
    ] {
        let step = step_with(&publish, needle);
        assert!(
            step_if(&step).contains("!inputs.dry_run"),
            "publish: `{needle}` must be guarded by not-dry-run\n{step}"
        );
    }
    // The rehearsal replaces them: a throwaway key, a subject count, a list of the would-be upload.
    let sign = step_with(&publish, "name: Sign the assets with a throwaway key");
    assert!(step_if(&sign).contains("inputs.dry_run") && !step_if(&sign).contains("!inputs"));
    assert!(sign.contains("--throwaway-key"));
    let check = step_with(&publish, "name: Check the attestation subjects");
    assert!(step_if(&check).contains("inputs.dry_run"));
    assert!(check.contains("-le 1024") && check.contains("-type f"));
    let list = step_with(&publish, "name: List what the release would upload");
    assert!(step_if(&list).contains("inputs.dry_run"));
    // The outputs the channels need are set by an unguarded step.
    let meta = step_with(&publish, "id: meta");
    assert!(step_if(&meta).is_empty());
    assert!(meta.contains("prerelease="));
}

#[test]
fn every_push_and_upload_step_of_the_channels_is_off_in_a_dry_run() {
    let yml = read(".github/workflows/release.yml");
    // (job, a marker of the outward step)
    for (name, marker) in [
        ("chocolatey", "choco push"),
        ("winget", "komac update"),
        ("scoop", "git push"),
        ("homebrew", "git push"),
        ("aur", "git push"),
        ("apt", "git push"),
        ("crates", "scripts/publish-crates.sh"),
        ("docker", "uses: docker/login-action@"),
        ("docker", "uses: peter-evans/dockerhub-description@"),
    ] {
        let text = job(&yml, name);
        for step in steps(&text).into_iter().filter(|s| s.contains(marker)) {
            let cond = step_if(&step);
            // Either the HAS flag (false in a dry run, pinned below) or an explicit guard.
            assert!(
                cond.contains("env.HAS") || cond.contains("!inputs.dry_run"),
                "{name}: `{marker}` step has no flag\n{step}"
            );
        }
    }
    // The flags are false in a dry run, so a step behind only the flag cannot run there.
    for name in CHANNEL_JOBS {
        let text = job(&yml, name);
        for line in text.lines().filter(|l| {
            let t = l.trim_start();
            t.starts_with("HAS") && t.contains(": ${{") && t.contains("secrets.")
                || t.starts_with("HAS_GHCR:")
                || t.starts_with("HAS_TRUSTED:")
        }) {
            assert!(
                line.contains("${{ !inputs.dry_run && "),
                "{name}: the flag is not false in a dry run: {line}"
            );
        }
    }
    // Docker still builds (both platforms) but never pushes in a dry run.
    let docker = job(&yml, "docker");
    assert!(docker.contains("push: ${{ env.HAS_DOCKERHUB == 'true' || env.HAS_GHCR == 'true' }}"));
    // The rehearsal builds what would be pushed.
    assert!(step_with(&job(&yml, "chocolatey"), "name: Pack\n").contains("choco pack"));
    assert!(step_with(&job(&yml, "homebrew"), "name: Fill the formula\n").contains("ruby -c"));
    assert!(step_with(&job(&yml, "scoop"), "name: Fill the manifest\n").contains("jq ."));
    assert!(job(&yml, "crates").contains("cargo publish --workspace --dry-run"));
    assert!(job(&yml, "apt").contains("quick-gen-key"));
}

#[test]
fn a_dry_run_never_reads_the_release_environment_secrets() {
    let yml = read(".github/workflows/release.yml");
    let env_line = "environment: ${{ inputs.dry_run && 'dryrun' || 'release' }}";
    for name in std::iter::once("publish").chain(CHANNEL_JOBS) {
        let text = job(&yml, name);
        // The `release` environment (and its secrets) is for a real tag only.
        assert!(text.contains(env_line), "{name}: environment line");
        assert!(!text.contains("environment: release"), "{name}");
        for step in steps(&text) {
            let uses_secret = step
                .lines()
                .any(|l| l.contains("secrets.") && !l.contains("secrets.GITHUB_TOKEN"));
            if !uses_secret {
                continue;
            }
            let cond = step_if(&step);
            assert!(
                cond.contains("env.HAS") || cond.contains("!inputs.dry_run"),
                "{name}: a step reads a secret without a flag that is false in a dry run\n{step}"
            );
        }
    }
}

#[test]
fn the_docker_image_goes_to_docker_hub_and_optionally_ghcr() {
    let yml = read(".github/workflows/release.yml");
    let docker = job(&yml, "docker");
    // Docker Hub is primary: the image name is in the tags, the overview and the README.
    assert!(docker.contains(DOCKER_IMAGE), "tags");
    assert!(
        docker.contains(&format!("repository: {DOCKER_IMAGE}")),
        "overview"
    );
    assert!(docker.contains("readme-filepath: packaging/docker/README.md"));
    assert!(read("packaging/docker/README.md").contains(DOCKER_IMAGE));
    // GHCR is the optional second registry, behind a variable and the job's GITHUB_TOKEN.
    assert!(docker.contains("ghcr.io/poulpi-lab/gitpoulpi"));
    assert!(docker.contains("vars.PUBLISH_GHCR == 'true'"));
    assert!(docker.contains("packages: write"));
    assert!(
        !docker.contains("PUBLISH_DOCKER"),
        "PUBLISH_DOCKER is replaced by the secrets"
    );
    assert!(docker.contains("secrets.DOCKERHUB_USERNAME != '' && secrets.DOCKERHUB_TOKEN != ''"));
    assert!(docker.contains("linux/amd64,linux/arm64"));
    // latest and major.minor only on a stable tag.
    assert!(docker.contains("type=semver,pattern={{major}}.{{minor}}"));
    assert!(docker.contains("type=raw,value=latest,enable=${{ !contains(env.VERSION, '-') }}"));
    // Every login, push or overview step has a secret or variable gate.
    let mut seen = 0;
    for step in steps(&docker) {
        let touches_a_registry = step.contains("docker/login-action")
            || step.contains("docker/build-push-action")
            || step.contains("dockerhub-description");
        if touches_a_registry {
            seen += 1;
            assert!(
                step.contains("env.HAS_DOCKERHUB") || step.contains("env.HAS_GHCR"),
                "ungated registry step\n{step}"
            );
        }
    }
    assert_eq!(
        seen, 4,
        "Docker Hub login, GHCR login, build and push, overview"
    );
}

#[test]
fn the_dockerfile_copies_the_binaries_writes_the_channel_and_declares_the_volumes() {
    let docker = read("packaging/docker/Dockerfile");
    for bin in shipped_binaries() {
        assert!(
            docker.contains(&format!("dist/${{TARGETARCH}}/{bin}")),
            "{bin}"
        );
    }
    assert!(docker.contains("channel=docker"));
    assert_channel("docker");
    assert!(docker.contains("VOLUME /config /data /cache"));
    assert!(docker.contains("GITPOULPI_CONFIG_DIR=/config"));
    assert!(docker.contains("ENTRYPOINT"));
    assert!(docker.contains("tini"));
    for label in ["source", "version", "licenses", "description"] {
        assert!(
            docker.contains(&format!("org.opencontainers.image.{label}")),
            "{label}"
        );
    }
    let entrypoint = read("packaging/docker/entrypoint.sh");
    assert!(entrypoint.contains("GITPOULPI_SAFE_DIRECTORY"));
    assert!(entrypoint.contains("exec tini -- gitpoulpi \"$@\""));
    assert!(!entrypoint.contains("gitpoulpi-tui"));
    // The context the workflow builds is the one the Dockerfile expects.
    let yml = read(".github/workflows/release.yml");
    assert!(yml.contains("docker-ctx/dist/$1"));
    assert!(yml.contains("packaging/docker/entrypoint.sh"));
}

#[test]
fn the_docker_hub_overview_fits_the_limits() {
    let readme = read("packaging/docker/README.md");
    assert!(
        readme.len() < 25_000,
        "Docker Hub's overview limit is 25,000 bytes, this is {}",
        readme.len()
    );
    // Relative links and images break on Docker Hub: every target is absolute.
    for (at, _) in readme.match_indices("](") {
        let target = &readme[at + 2..];
        assert!(
            target.starts_with("https://") || target.starts_with("http://"),
            "relative link: {}",
            target.lines().next().unwrap_or("")
        );
    }
    assert!(!readme.contains("src=\"") || readme.contains("src=\"https://"));
    // The short description is the Dockerfile's, at most 100 characters, and the workflow sends the same text.
    let docker = read("packaging/docker/Dockerfile");
    let description = docker
        .lines()
        .find_map(|l| l.strip_prefix("ARG DESCRIPTION=\""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("ARG DESCRIPTION");
    assert!(description.len() <= 100, "{} characters", description.len());
    let yml = read(".github/workflows/release.yml");
    assert!(yml.contains(&format!("short-description: {description}")));
}

#[test]
fn the_apt_repository_script_signs_and_keeps_five_versions() {
    let script = read("packaging/apt/build-repo.sh");
    for needle in [
        "apt-ftparchive",
        "InRelease",
        "Release.gpg",
        "--clearsign",
        "KEEP:-5",
        "APT_GPG_KEY_ID",
    ] {
        assert!(script.contains(needle), "{needle}");
    }
    let sources = read("packaging/apt/gitpoulpi.sources");
    assert!(sources.contains("Signed-By:"));
    assert!(sources.contains("Types: deb"));
}

/// The commit the Chocolatey icon URLs are pinned to: jsDelivr answers 403 for
/// some commits of this repository, so the pin is a commit whose URLs were
/// checked to answer 200 image/png, never the release commit. Move it only
/// when an icon file changes (docs/developer/releasing.md).
const ICON_COMMIT: &str = "5fa568b6ae69cbc1c87fd0fdeb1ffa4aa83ab64f";

fn icon_url_of(nuspec: &str) -> &str {
    nuspec
        .split("<iconUrl>")
        .nth(1)
        .and_then(|s| s.split("</iconUrl>").next())
        .unwrap()
}

#[test]
fn the_chocolatey_nuspec_never_uses_raw_hosts_and_pins_the_icon_to_a_fixed_commit() {
    let nuspec = read("packaging/chocolatey/gitpoulpi.nuspec");
    // Only the XML after the header comment counts (the comment names the forbidden host).
    let body = &nuspec[nuspec.find("<package").unwrap()..];
    assert!(
        !body.contains("githubusercontent"),
        "moderation rejects raw hosts"
    );
    assert!(
        !body.contains("@COMMIT@"),
        "the icon never follows the release commit"
    );
    assert_eq!(
        icon_url_of(body),
        format!("https://cdn.jsdelivr.net/gh/Poulpi-Lab/GitPoulpi@{ICON_COMMIT}/assets/logo/gitpoulpi-512.png")
    );
    let desktop = read("packaging/chocolatey/gitpoulpi-desktop/gitpoulpi-desktop.nuspec");
    let desktop_body = &desktop[desktop.find("<package").unwrap()..];
    assert!(!desktop_body.contains("githubusercontent"));
    assert!(!desktop_body.contains("@COMMIT@"));
    assert_eq!(
        icon_url_of(desktop_body),
        format!("https://cdn.jsdelivr.net/gh/Poulpi-Lab/GitPoulpi@{ICON_COMMIT}/assets/logo/gitpoulpi-desktop-512.png")
    );
    // The release checks both icon URLs before packing; the repush rewrites
    // old tags' icon URLs to the same pin and checks each packed one too.
    let release = read(".github/workflows/release.yml");
    assert!(release.contains("name: Check the icon URLs"));
    assert!(release.contains(
        "filled/chocolatey/gitpoulpi.nuspec filled/chocolatey-desktop/gitpoulpi-desktop.nuspec"
    ));
    assert!(release.contains("\"200 image/png\""));
    let repush = read(".github/workflows/chocolatey-repush.yml");
    assert!(repush.contains(&format!("ICON_COMMIT: {ICON_COMMIT}")));
    assert!(repush.contains("name: Check the icon URLs"));
    assert!(repush.contains("for nuspec in $NUSPECS; do"));
    assert!(repush.contains("\"200 image/png\""));
    for tag in [
        "packageSourceUrl",
        "projectSourceUrl",
        "projectUrl",
        "docsUrl",
        "licenseUrl",
    ] {
        assert!(
            body.contains(&format!("<{tag}>https://github.com/Poulpi-Lab/GitPoulpi")),
            "{tag}"
        );
    }
}

#[test]
fn the_chocolatey_repush_handles_the_terminal_and_the_desktop_package() {
    let repush = read(".github/workflows/chocolatey-repush.yml");
    // `package` picks the package(s); the default keeps the terminal-only repush.
    let input =
        &repush[repush.find("      package:").unwrap()..repush.find("      dry_run:").unwrap()];
    assert!(input.contains("type: choice"));
    for option in ["- gitpoulpi\n", "- gitpoulpi-desktop\n", "- both\n"] {
        assert!(input.contains(option), "{option}");
    }
    assert!(input.contains("default: gitpoulpi\n"));
    // Tags older than the desktop package fail before anything is filled.
    assert!(repush.contains("first shipped in releases/v1.8.0"));
    assert!(
        repush.find("name: Check the inputs").unwrap()
            < repush.find("uses: actions/checkout@").unwrap()
    );
    // Each package is packed and pushed only when chosen, the push never in a dry run.
    for (step, skip_when) in [
        ("name: Pack\n", "gitpoulpi-desktop"),
        ("name: Pack the desktop package\n", "gitpoulpi"),
        ("name: Push\n", "gitpoulpi-desktop"),
        ("name: Push the desktop package\n", "gitpoulpi"),
    ] {
        let at = repush.find(step).unwrap_or_else(|| panic!("{step}"));
        let condition = repush[at..].lines().nth(1).unwrap();
        assert!(
            condition.contains(&format!("inputs.package != '{skip_when}'")),
            "{step}: {condition}"
        );
        assert_eq!(
            step.starts_with("name: Push"),
            condition.contains("!inputs.dry_run"),
            "{step}: {condition}"
        );
    }
    assert!(repush.contains("working-directory: filled/chocolatey-desktop"));
    assert!(repush.contains("choco push \"gitpoulpi.$VERSION.nupkg\""));
    assert!(repush.contains("choco push \"gitpoulpi-desktop.$VERSION.nupkg\""));
    assert!(repush.contains("filled/chocolatey-desktop/*.nupkg"));
}

#[test]
fn filling_the_templates_leaves_no_placeholder_and_keeps_the_icon_pin() {
    // The script is POSIX sh: a Windows machine without one (no Git for
    // Windows on the PATH) cannot run it; Linux CI does.
    if std::process::Command::new("sh")
        .arg("-c")
        .arg("exit 0")
        .output()
        .is_err()
    {
        eprintln!("skipped: no `sh` on the PATH");
        return;
    }
    let dir = std::env::temp_dir().join(format!("gp-fill-{}", std::process::id()));
    let dist = dir.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    let v = "1.2.3";
    for t in [
        "x86_64-pc-windows-msvc-setup.exe",
        "x86_64-pc-windows-msvc.zip",
        "aarch64-apple-darwin.tar.gz",
        "x86_64-apple-darwin.tar.gz",
        "x86_64-unknown-linux-gnu.tar.gz",
        "aarch64-unknown-linux-gnu.tar.gz",
    ] {
        std::fs::write(
            dist.join(format!("gitpoulpi-{v}-{t}.sha256")),
            format!("{} file\n", "ab".repeat(32)),
        )
        .unwrap();
    }
    // GitPoulpi Desktop's assets of the same release (no aarch64 Linux build).
    for t in [
        "x86_64-pc-windows-msvc-setup.exe",
        "x86_64-pc-windows-msvc.zip",
        "aarch64-apple-darwin.tar.gz",
        "x86_64-apple-darwin.tar.gz",
        "x86_64-unknown-linux-gnu.tar.gz",
    ] {
        std::fs::write(
            dist.join(format!("gitpoulpi-desktop-{v}-{t}.sha256")),
            format!("{} file\n", "ef".repeat(32)),
        )
        .unwrap();
    }
    // A COMMIT in the environment (older workflows set it) changes nothing.
    let ok = std::process::Command::new("sh")
        .arg(root().join("packaging/fill-templates.sh"))
        .arg(v)
        .arg(&dist)
        .arg(dir.join("out"))
        .env("SOURCE_SHA256", "cd".repeat(32))
        .env("COMMIT", "0123456789abcdef0123456789abcdef01234567")
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let filled = std::fs::read_to_string(dir.join("out/chocolatey/gitpoulpi.nuspec")).unwrap();
    assert!(filled.contains(&format!(
        "GitPoulpi@{ICON_COMMIT}/assets/logo/gitpoulpi-512.png"
    )));
    assert!(!filled.contains("@COMMIT@"));
    assert!(filled.contains("<copyright>Copyright (c) 2026 Poulpi-Lab</copyright>"));
    let script =
        std::fs::read_to_string(dir.join("out/chocolatey/tools/chocolateyinstall.ps1")).unwrap();
    assert!(!script.contains("TEMPLATE, NOT PUBLISHED"), "{script}");
    assert!(!script.contains("@SHA256_WINDOWS_SETUP@"), "{script}");
    assert!(script.starts_with("# Chocolatey runs elevated"), "{script}");
    // The desktop packages are filled from the desktop assets, never the terminal ones.
    let out = dir.join("out");
    let desktop_sha = "ef".repeat(32);
    let terminal_sha = "ab".repeat(32);
    for file in [
        "chocolatey-desktop/tools/chocolateyinstall.ps1",
        "winget/GitPoulpi.GitPoulpiDesktop.installer.yaml",
        "scoop/gitpoulpi-desktop.json",
        "homebrew/gitpoulpi-desktop.rb",
        "aur/gitpoulpi-desktop-bin/PKGBUILD",
    ] {
        let text = std::fs::read_to_string(out.join(file)).unwrap();
        assert!(text.contains(&desktop_sha), "{file}");
        assert!(!text.contains(&terminal_sha), "{file}");
        assert!(text.contains("gitpoulpi-desktop-"), "{file}");
    }
    for file in [
        "chocolatey/tools/chocolateyinstall.ps1",
        "scoop/gitpoulpi.json",
        "homebrew/gitpoulpi.rb",
        "aur/gitpoulpi-bin/PKGBUILD",
    ] {
        let text = std::fs::read_to_string(out.join(file)).unwrap();
        assert!(!text.contains(&desktop_sha), "{file}");
    }
    let desktop_nuspec =
        std::fs::read_to_string(out.join("chocolatey-desktop/gitpoulpi-desktop.nuspec")).unwrap();
    assert!(desktop_nuspec.contains(&format!(
        "<iconUrl>https://cdn.jsdelivr.net/gh/Poulpi-Lab/GitPoulpi@{ICON_COMMIT}/assets/logo/gitpoulpi-desktop-512.png</iconUrl>"
    )));
    let desktop_script =
        std::fs::read_to_string(out.join("chocolatey-desktop/tools/chocolateyinstall.ps1"))
            .unwrap();
    assert!(
        desktop_script.starts_with("# Chocolatey runs elevated"),
        "{desktop_script}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_packaging_files_hold_no_em_dash() {
    for file in [
        ".github/workflows/release.yml",
        ".github/workflows/release-cache.yml",
        ".github/workflows/ci.yml",
        "packaging/windows/gitpoulpi.iss",
        "packaging/msi/gitpoulpi.wxs",
        "packaging/docker/Dockerfile",
        "packaging/docker/entrypoint.sh",
        "packaging/docker/README.md",
        "packaging/apt/build-repo.sh",
        "packaging/apt/gitpoulpi.sources",
        "packaging/fill-templates.sh",
        "packaging/install.sh",
    ] {
        assert!(!read(file).contains('\u{2014}'), "{file}");
    }
}
#[test]
fn the_dist_profile_uses_thin_lto() {
    let cargo = read("Cargo.toml");
    let dist = cargo.split("[profile.dist]").nth(1).unwrap();
    let dist = dist.split("\n[").next().unwrap();
    assert!(dist.contains("lto = \"thin\""), "{dist}");
    assert!(dist.contains("codegen-units = 16"), "{dist}");
}
/// The `uses: Swatinem/rust-cache` step (with its `with:` block) of a job.
fn rust_cache_step(job_text: &str) -> String {
    steps(job_text)
        .into_iter()
        .find(|s| s.starts_with("uses: Swatinem/rust-cache@"))
        .unwrap_or_else(|| panic!("no rust-cache step in:\n{job_text}"))
}

#[test]
fn the_release_and_the_cache_workflows_share_the_cache_keys_and_only_main_saves() {
    let release = read(".github/workflows/release.yml");
    let warm = read(".github/workflows/release-cache.yml");
    // A tag run reads the cache but never saves it: a tag's cache is invisible to the next tag and would only
    // eat the repository quota.
    for (job_name, key) in [
        ("build", "shared-key: release-${{ matrix.target }}"),
        ("preflight", "shared-key: release-preflight"),
    ] {
        let step = rust_cache_step(&job(&release, job_name));
        assert!(step.contains(key), "release.yml {job_name}: {key}");
        assert!(step.contains("save-if: false"), "release.yml {job_name}");
        let warm_step = rust_cache_step(&job(&warm, job_name));
        assert!(
            warm_step.contains(key),
            "release-cache.yml {job_name}: {key}"
        );
        assert!(
            !warm_step.contains("save-if: false"),
            "release-cache.yml {job_name}"
        );
        // Without shared-key rust-cache appends the job id, and the keys would differ.
        assert!(!step.contains("\n          key:"), "release.yml {job_name}");
        assert!(
            !warm_step.contains("\n          key:"),
            "release-cache.yml {job_name}"
        );
    }
    // The warm workflow runs by hand and weekly, on main only, over the same matrix rows.
    assert!(warm.contains("workflow_dispatch:"));
    assert!(warm.contains("schedule:"));
    assert!(!warm.contains("tags:"));
    assert!(!warm.contains("pull_request"));
    assert!(warm.contains("github.ref == 'refs/heads/main'"));
    let rows = |yml: &str| -> Vec<String> {
        yml.lines()
            .filter(|l| l.trim_start().starts_with("- { os: "))
            .map(|l| l.trim().to_string())
            .collect()
    };
    assert_eq!(rows(&release), rows(&warm));
    assert_eq!(rows(&release).len(), 5);
    // It builds what `xtask dist` builds, with the same profile.
    assert!(warm.contains("cargo build --profile dist --target ${{ matrix.target }}"));
    for package in gitpoulpi_config::release::build_packages() {
        assert!(warm.contains(&format!("-p {package}")), "{package}");
    }
    // Never the bin targets that the shim replaced: they would link the old programs again.
    for gone in ["gitpoulpi-tui", "gitpoulpi-mcp"] {
        assert!(!warm.contains(&format!("-p {gone}")), "{gone}");
    }
    // The toolchain step (and its pinned SHA) is the same in both files.
    let toolchain = |yml: &str| -> String {
        yml.lines()
            .find(|l| l.contains("dtolnay/rust-toolchain@"))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(toolchain(&release), toolchain(&warm));
}
#[test]
fn the_build_waits_for_the_early_installer_checks_built_from_dummy_files() {
    let yml = read(".github/workflows/release.yml");
    let build = job(&yml, "build");
    for early in ["installers-windows", "installers-linux"] {
        assert!(
            build.contains("needs: [preflight, installers-windows, installers-linux]")
                && build.contains(early),
            "build must need {early}"
        );
        // Nothing to wait for: the check starts with the run.
        assert!(!job(&yml, early).contains("needs:"), "{early}");
    }
    let windows = job(&yml, "installers-windows");
    assert!(windows.contains("runs-on: windows-latest"));
    assert!(windows.contains("choco install innosetup"));
    assert!(windows.contains("packaging/windows/gitpoulpi.iss"));
    assert!(windows.contains("dotnet tool install --global wix --version 5.0.2"));
    assert!(windows.contains("wix build packaging/msi/gitpoulpi.wxs -arch x64"));
    assert!(windows.contains("-d \"MarkerFile="));
    // No compile: the early job must stay cheap.
    assert!(!windows.contains("cargo build") && !windows.contains("xtask"));
    let linux = job(&yml, "installers-linux");
    assert!(linux.contains("cargo deb -p gitpoulpi-cli --no-build"));
    assert!(linux.contains("target/deb-stage"));
    assert!(!linux.contains("cargo build") && !linux.contains("xtask"));
    // The real MSI step uses the same wix version and architecture.
    let real = steps(&build)
        .into_iter()
        .find(|s| s.contains("wix build"))
        .unwrap();
    assert!(real.contains("dotnet tool install --global wix --version 5.0.2"));
    assert!(real.contains("-arch x64"));
}

/// The build uploads only the deliverables: with `--target`, `target/dist` also holds the host build scripts
/// and proc macros, over the 1024 subjects the provenance attestation accepts (release 1.0.0, first attempt).
#[test]
fn the_build_uploads_only_the_deliverables() {
    let yml = read(".github/workflows/release.yml");
    assert!(
        !yml.contains("path: target/dist/*\n"),
        "the whole target/dist must not be uploaded"
    );
    assert!(yml.contains("target/dist/gitpoulpi*.*"));
    assert!(yml.contains("!target/dist/*.wixpdb"));
}

#[test]
fn no_installer_entry_point_starts_gitpoulpi_tui() {
    // The files still ship (compat), but nothing that starts the UI goes through the shim.
    let iss = read("packaging/windows/gitpoulpi.iss");
    assert!(iss.contains("UninstallDisplayIcon={app}\\gitpoulpi.exe"));
    for line in iss.lines() {
        if line.starts_with("Filename:") || line.starts_with("UninstallDisplayIcon") {
            assert!(!line.contains("gitpoulpi-tui"), "{line}");
        }
    }
    let scoop = read("packaging/scoop/gitpoulpi.json");
    let shortcuts = scoop.split("\"shortcuts\"").nth(1).unwrap();
    assert!(!shortcuts
        .split(']')
        .next()
        .unwrap()
        .contains("gitpoulpi-tui"));
    let docker = read("packaging/docker/Dockerfile");
    for line in docker.lines() {
        assert!(!line.contains("ENTRYPOINT") || !line.contains("gitpoulpi-tui"));
    }
    assert!(!read("packaging/docker/entrypoint.sh").contains("gitpoulpi-tui"));
    assert!(!read("packaging/install.sh").contains("exec gitpoulpi-tui"));
}

// --- GitPoulpi Desktop -----------------------------------------------------

use gitpoulpi_config::release::{Product, DESKTOP_BINARIES, DESKTOP_BINARY};
use xtask::dist::{archive_name_for, installer_name_for};

const DESKTOP_FILES: [&str; 13] = [
    "packaging/windows/gitpoulpi-desktop.iss",
    "packaging/msi/gitpoulpi-desktop.wxs",
    "packaging/scoop/gitpoulpi-desktop.json",
    "packaging/chocolatey/gitpoulpi-desktop/gitpoulpi-desktop.nuspec",
    "packaging/chocolatey/gitpoulpi-desktop/tools/chocolateyinstall.ps1",
    "packaging/winget/GitPoulpi.GitPoulpiDesktop.installer.yaml",
    "packaging/winget/GitPoulpi.GitPoulpiDesktop.locale.en-US.yaml",
    "packaging/winget/GitPoulpi.GitPoulpiDesktop.yaml",
    "packaging/homebrew/gitpoulpi-desktop.rb",
    "packaging/aur/gitpoulpi-desktop-bin/PKGBUILD",
    "packaging/apt/desktop-scripts/postinst",
    "packaging/apt/desktop-scripts/postrm",
    "packaging/linux/gitpoulpi-desktop.desktop",
];

/// The desktop's Inno script installs every program of the desktop archive beside the window, under its own
/// AppId and folder (never over the terminal product), writes `product=desktop` into the marker, and makes the
/// window's shortcuts through the window itself.
#[test]
fn the_desktop_inno_script_installs_the_desktop_archive_beside_the_terminal_product() {
    let iss = read("packaging/windows/gitpoulpi-desktop.iss");
    for bin in DESKTOP_BINARIES {
        let exe = exe_name(bin, WINDOWS);
        assert!(iss.contains(&format!("{{#SourceDir}}\\{exe}")), "{exe}");
    }
    for doc in [
        "THIRD-PARTY-LICENSES.txt",
        "THIRD-PARTY-LICENSES-DESKTOP.txt",
        "THIRD-PARTY-NOTICES-DESKTOP.md",
        "gitpoulpi-desktop.ico",
    ] {
        assert!(iss.contains(&format!("{{#SourceDir}}\\{doc}")), "{doc}");
    }
    let expected = installer_name_for(Product::Desktop, "{#AppVersion}", WINDOWS);
    let base = expected.strip_suffix(".exe").unwrap();
    assert!(
        iss.contains(&format!("OutputBaseFilename={base}")),
        "{base}"
    );
    // Its own uninstall entry: the AppId the updater writes DisplayVersion under, and winget's ProductCode.
    let app_id = "5E2B7C41-9D3A-4F68-B1E5-2A7C90D4F613";
    assert!(iss.contains(&format!("AppId={{{{{app_id}}}")));
    assert!(!iss.contains("8C1D3E5A-6B7F-4A29-9E0C-47A1B2C3D4E5"));
    let winget = read("packaging/winget/GitPoulpi.GitPoulpiDesktop.installer.yaml");
    assert!(winget.contains(&format!("ProductCode: \"{{{app_id}}}_is1\"")));
    assert!(iss.contains("DefaultDirName={autopf}\\GitPoulpi Desktop"));
    assert!(iss.contains("UninstallDisplayName=GitPoulpi Desktop"));
    // The marker: the channel as in the terminal script, and the product, before any [Run] entry.
    assert!(iss.contains("'channel=' + GetChannel"));
    assert!(iss.contains("'product=desktop'"));
    assert!(iss.contains("CurStep = ssInstall"));
    let (head, _) = iss.split_once("\n[Code]").unwrap();
    let files = head.split("\n[Files]").nth(1).unwrap();
    assert!(!files
        .split("\n[")
        .next()
        .unwrap()
        .contains(".gitpoulpi-dist"));
    for command in [
        "--shortcut install startmenu",
        "--shortcut install desktop",
        "--shortcut remove startmenu",
        "--shortcut remove desktop",
        "uninstall --keep-files",
        "path add",
    ] {
        assert!(iss.contains(command), "`{command}`");
    }
    // The shortcuts are the window's (gitpoulpi-desktop.exe), never the terminal CLI's.
    assert!(!iss.contains("desktop shortcut install"));
    for line in iss
        .lines()
        .filter(|l| !l.starts_with(';') && l.contains("--shortcut"))
    {
        assert!(line.contains("gitpoulpi-desktop.exe"), "{line}");
    }
    // The early installer check and the release build compile it.
    let yml = read(".github/workflows/release.yml");
    assert!(job(&yml, "installers-windows").contains("packaging/windows/gitpoulpi-desktop.iss"));
    assert!(job(&yml, "build").contains("packaging/windows/gitpoulpi-desktop.iss"));
}

#[test]
fn the_desktop_msi_ships_the_desktop_archive_with_a_start_menu_entry() {
    let wxs = read("packaging/msi/gitpoulpi-desktop.wxs");
    for bin in DESKTOP_BINARIES {
        assert!(wxs.contains(&exe_name(bin, WINDOWS)), "{bin}");
    }
    assert!(wxs.contains("Name=\".gitpoulpi-dist\" Source=\"$(MarkerFile)\""));
    assert!(wxs.contains("MajorUpgrade"));
    let code = |text: &str| {
        text.split("UpgradeCode=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .to_string()
    };
    assert_ne!(
        code(&wxs),
        code(&read("packaging/msi/gitpoulpi.wxs")),
        "the two products upgrade separately"
    );
    assert!(wxs.contains("Directory=\"ProgramMenuFolder\""));
    assert!(wxs.contains("Arguments=\"--launcher\""));
    assert!(wxs.contains("uninstall --keep-files"));
    for part in wxs.split("<!--").skip(1) {
        let body = part.split("-->").next().unwrap_or_default();
        assert!(!body.contains("--") && !body.ends_with('-'), "{body}");
    }
    let yml = read(".github/workflows/release.yml");
    assert!(yml.contains("wix build packaging/msi/gitpoulpi-desktop.wxs -arch x64"));
    assert!(yml.contains("--product desktop"));
}

/// Every package-manager template of the desktop downloads the desktop assets of the shared release, records
/// `product=desktop` (or runs the desktop installer, which writes it) and never links the terminal programs.
#[test]
fn the_desktop_package_templates_name_the_desktop_assets_and_record_the_product() {
    const DOWNLOAD: &str = "https://github.com/Poulpi-Lab/GitPoulpi/releases/download/releases/v";
    const LINUX: &str = "x86_64-unknown-linux-gnu";
    for file in DESKTOP_FILES {
        assert!(!read(file).contains('\u{2014}'), "{file}: em dash");
    }
    let cases: [(&str, &str, &[&str]); 3] = [
        (
            "packaging/aur/gitpoulpi-desktop-bin/PKGBUILD",
            "${pkgver}",
            &[LINUX],
        ),
        (
            "packaging/scoop/gitpoulpi-desktop.json",
            "@VERSION@",
            &[WINDOWS],
        ),
        (
            "packaging/scoop/gitpoulpi-desktop.json",
            "$version",
            &[WINDOWS],
        ),
    ];
    for (file, v, targets) in cases {
        let text = read(file);
        assert!(text.contains("TEMPLATE, NOT PUBLISHED"), "{file}");
        for target in targets {
            let asset = archive_name_for(Product::Desktop, v, target);
            assert!(
                text.contains(&format!("{DOWNLOAD}{v}/{asset}")),
                "{file}: {asset}"
            );
        }
    }
    // The cask names the macOS archives through its `arch` stanza.
    let cask = read("packaging/homebrew/gitpoulpi-desktop.rb");
    assert!(cask.contains(&format!(
        "{DOWNLOAD}#{{version}}/gitpoulpi-desktop-#{{version}}-#{{arch}}-apple-darwin.tar.gz"
    )));
    assert!(cask.contains("arch arm: \"aarch64\", intel: \"x86_64\""));
    assert_eq!(
        archive_name_for(Product::Desktop, "1", "aarch64-apple-darwin"),
        "gitpoulpi-desktop-1-aarch64-apple-darwin.tar.gz"
    );
    assert!(cask.contains(&format!(
        "app \"gitpoulpi-desktop-#{{version}}-#{{arch}}-apple-darwin/{}\"",
        gitpoulpi_config::release::MACOS_APP
    )));
    let setup = installer_name_for(Product::Desktop, "@VERSION@", WINDOWS);
    for file in [
        "packaging/winget/GitPoulpi.GitPoulpiDesktop.installer.yaml",
        "packaging/chocolatey/gitpoulpi-desktop/tools/chocolateyinstall.ps1",
    ] {
        let text = read(file);
        assert!(
            text.contains(&format!("{DOWNLOAD}@VERSION@/{setup}")),
            "{file}"
        );
        assert!(text.contains("/CHANNEL="), "{file}");
    }
    // The marker each package writes itself: its channel and the product.
    for (file, channel) in [
        ("packaging/aur/gitpoulpi-desktop-bin/PKGBUILD", "aur"),
        ("packaging/homebrew/gitpoulpi-desktop.rb", "homebrew"),
        ("packaging/scoop/gitpoulpi-desktop.json", "scoop"),
    ] {
        assert_channel(channel);
        let code: String = read(file)
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(code.contains(&format!("channel={channel}")), "{file}");
        assert!(code.contains("product=desktop"), "{file}");
    }
    // The AUR package ships every program of the desktop archive and links only the window.
    let pkgbuild = read("packaging/aur/gitpoulpi-desktop-bin/PKGBUILD");
    for bin in DESKTOP_BINARIES {
        assert!(pkgbuild.contains(bin), "{bin}");
    }
    assert!(pkgbuild.contains("ln -s /usr/lib/gitpoulpi-desktop/gitpoulpi-desktop \"${pkgdir}/usr/bin/gitpoulpi-desktop\""));
    assert!(!pkgbuild.contains("usr/bin/gitpoulpi\""));
    assert!(
        pkgbuild.contains("arch=('x86_64')"),
        "no aarch64 desktop build"
    );
    // Scoop: only the window gets a shim, so the terminal product's gitpoulpi is never shadowed.
    let scoop = read("packaging/scoop/gitpoulpi-desktop.json");
    let bins = scoop
        .split("\"bin\"")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    assert!(bins.contains("gitpoulpi-desktop.exe") && !bins.contains("\"gitpoulpi.exe\""));
    assert!(scoop.contains("$cmd -eq 'uninstall'"));
    // The .deb variant and its scripts: everything in /usr/lib/gitpoulpi-desktop, only the window linked.
    let cli = read("crates/gitpoulpi-cli/Cargo.toml");
    let variant = cli
        .split("[package.metadata.deb.variants.desktop]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap();
    assert!(variant.contains(&format!("name = \"{}\"", Product::Desktop.package())));
    for bin in DESKTOP_BINARIES {
        assert!(
            variant.contains(&format!("\"usr/lib/gitpoulpi-desktop/{bin}\"")),
            "deb: {bin}"
        );
    }
    assert!(variant.contains("usr/share/applications/gitpoulpi-desktop.desktop"));
    assert!(read("packaging/apt/desktop-scripts/postinst").contains(
        "ln -sf /usr/lib/gitpoulpi-desktop/gitpoulpi-desktop /usr/bin/gitpoulpi-desktop"
    ));
    let yml = read(".github/workflows/release.yml");
    assert!(yml.contains("cargo deb -p gitpoulpi-cli --variant desktop --no-build"));
    // The menu entry starts the window as a launcher would, under the icon the archive installs.
    let entry = read("packaging/linux/gitpoulpi-desktop.desktop");
    assert!(entry.contains(&format!("Exec={DESKTOP_BINARY} --launcher")));
    assert!(entry.contains("Icon=gitpoulpi-desktop"));
}

#[test]
fn install_sh_installs_the_desktop_product_beside_the_terminal_one() {
    let sh = read("packaging/install.sh");
    assert!(sh.contains("--product"));
    assert!(sh.contains("gitpoulpi-desktop-$VERSION-$target.tar.gz"));
    assert_eq!(
        archive_name_for(Product::Desktop, "1.2.3", "x86_64-unknown-linux-gnu"),
        "gitpoulpi-desktop-1.2.3-x86_64-unknown-linux-gnu.tar.gz"
    );
    assert!(sh.contains(gitpoulpi_config::release::MACOS_APP));
    assert!(sh.contains(".local/opt/gitpoulpi-desktop"));
    assert!(sh.contains("--shortcut install launcher"));
    assert!(sh.contains("--shortcut remove launcher"));
    assert!(sh.contains("product=desktop"));
    assert!(sh.contains("$BIN_DIR/gitpoulpi-desktop"));
}

/// The desktop is built on the rows that ship it: the Linux runner gets the window's build dependencies, and the
/// dummy-file checks build the desktop installers too.
#[test]
fn the_release_workflow_builds_and_packs_the_desktop() {
    let yml = read(".github/workflows/release.yml");
    let build = job(&yml, "build");
    assert!(build.contains("libxkbcommon-x11-dev"));
    assert!(
        build.contains("desktop -> target"),
        "the desktop build is cached"
    );
    let warm = read(".github/workflows/release-cache.yml");
    assert!(warm.contains("desktop -> target"));
    assert!(warm.contains("-p gitpoulpi-desktop"));
    let linux = job(&yml, "installers-linux");
    assert!(linux.contains("cargo deb -p gitpoulpi-cli --variant desktop --no-build"));
    let windows = job(&yml, "installers-windows");
    assert!(windows.contains("wix build packaging/msi/gitpoulpi-desktop.wxs -arch x64"));
    // The desktop installers embed the desktop's own icon files, never the terminal logo.
    assert!(windows.contains("assets/logo/gitpoulpi-desktop.ico \"$src\\gitpoulpi-desktop.ico\""));
    for (file, size) in [
        ("gitpoulpi-desktop-256.png", "256x256"),
        ("gitpoulpi-desktop-512.png", "512x512"),
        ("gitpoulpi-desktop.svg", "scalable"),
    ] {
        assert!(
            linux.contains(&format!(
                "cp assets/logo/{file} \"$stage/share/icons/hicolor/{size}/apps/"
            )),
            "{file}"
        );
    }
    for tui in [
        "gitpoulpi.ico",
        "gitpoulpi.png",
        "gitpoulpi-512.png",
        "gitpoulpi.svg",
    ] {
        assert!(!windows.contains(&format!("assets/logo/{tui}")), "{tui}");
        assert!(!linux.contains(&format!("assets/logo/{tui}")), "{tui}");
    }
    // The desktop's own supply-chain check and SBOM.
    let preflight = job(&yml, "preflight");
    assert!(preflight.contains("manifest-path: desktop/Cargo.toml"));
    assert!(root().join("desktop/deny.toml").exists());
    assert!(job(&yml, "publish").contains("gitpoulpi-desktop-${version}-sbom.cdx.json"));
    // Every channel job publishes the desktop package next to the terminal one.
    assert!(job(&yml, "chocolatey").contains("gitpoulpi-desktop.$VERSION.nupkg"));
    assert!(job(&yml, "winget").contains("komac update GitPoulpi.GitPoulpiDesktop"));
    assert!(job(&yml, "scoop").contains("bucket/gitpoulpi-desktop.json"));
    assert!(job(&yml, "homebrew").contains("Casks/gitpoulpi-desktop.rb"));
    assert!(job(&yml, "aur").contains("gitpoulpi-desktop-bin"));
}

/// aws-lc-sys links an AWS-LC it finds on the builder unless told not to: every place that produces a
/// release or a custom build says so.
#[test]
fn release_and_custom_builds_compile_aws_lc_from_source() {
    assert_eq!(
        xtask::dist::AWS_LC_FROM_SOURCE,
        ("AWS_LC_SYS_USE_SYSTEM", "0")
    );
    for (file, count) in [
        (".github/workflows/release.yml", 1),
        (".github/workflows/release-cache.yml", 2),
    ] {
        let yml = read(file);
        assert_eq!(
            yml.matches("AWS_LC_SYS_USE_SYSTEM: '0'").count(),
            count,
            "{file}"
        );
    }
    // Windows x86_64 needs no NASM on the builder because the prebuilt objects are on (rustls turns the feature on).
    let tree = std::process::Command::new("cargo")
        .args([
            "tree",
            "-p",
            "gitpoulpi-hosting",
            "-e",
            "features",
            "-i",
            "aws-lc-sys",
        ])
        .current_dir(root())
        .output()
        .expect("cargo tree");
    assert!(
        String::from_utf8_lossy(&tree.stdout).contains("aws-lc-sys feature \"prebuilt-nasm\""),
        "aws-lc-sys without prebuilt-nasm: Windows builds would need NASM"
    );
    for script in [
        "scripts/build-opti.sh",
        "scripts/build-desktop-opti.sh",
        "scripts/build-opti.ps1",
        "scripts/build-desktop-opti.ps1",
        "packaging/aur/gitpoulpi/PKGBUILD",
    ] {
        assert!(read(script).contains("AWS_LC_SYS_USE_SYSTEM"), "{script}");
    }
    assert_eq!(
        read("xtask/src/dist.rs")
            .matches("AWS_LC_FROM_SOURCE.0")
            .count(),
        2
    );
    assert_eq!(
        read("xtask/src/custom_build.rs")
            .matches("AWS_LC_FROM_SOURCE.0")
            .count(),
        2
    );
}
