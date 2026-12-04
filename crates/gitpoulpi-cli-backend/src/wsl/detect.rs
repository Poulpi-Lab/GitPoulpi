//! Is git in WSL usable, and in which distribution: `wsl.exe` present,
//! the distribution chosen (`git_backend.wsl_distro`, empty for WSL's
//! default), git in it at [`GIT_MIN_VERSION`] or newer.
//!
//! The parsers are plain functions, tested on every platform; only the
//! `wsl.exe` calls are Windows code.

use gitpoulpi_core::domain::{WslStatus, WslUnavailableReason, GIT_MIN_VERSION};

/// `wsl.exe`'s output as text: it writes UTF-16LE unless `WSL_UTF8=1` is
/// honoured (newer versions), so both are accepted.
pub fn decode_wsl_output(bytes: &[u8]) -> String {
    let looks_utf16 = bytes.len() >= 2
        && bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count() * 2 >= bytes.len() / 2;
    if looks_utf16 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
            .trim_start_matches('\u{feff}')
            .to_string()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// The distributions of `wsl.exe --list --verbose` and which is the
/// default (the line marked `*`). The header line (localized) is skipped:
/// a distribution line has a state word and a version number after the
/// name.
pub fn parse_list_verbose(text: &str) -> (Vec<String>, Option<String>) {
    let mut names = Vec::new();
    let mut default = None;
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        let (star, rest) = match line.strip_prefix('*') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, line),
        };
        let words: Vec<&str> = rest.split_whitespace().collect();
        // NAME STATE VERSION: the name may hold spaces.
        if words.len() < 3 || words[words.len() - 1].parse::<u8>().is_err() {
            continue;
        }
        let name = words[..words.len() - 2].join(" ");
        if star {
            default = Some(name.clone());
        }
        names.push(name);
    }
    (names, default)
}

/// The distributions of `wsl.exe --list --quiet` (one name a line).
pub fn parse_list_quiet(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\0'))
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// The distribution to use: `setting` when one of `names` matches it (case
/// does not matter), else WSL's default (else the first one).
pub fn choose_distro(
    setting: &str,
    names: &[String],
    default: Option<&str>,
) -> Result<String, WslUnavailableReason> {
    if names.is_empty() {
        return Err(WslUnavailableReason::NoDistribution);
    }
    let setting = setting.trim();
    if !setting.is_empty() {
        return names
            .iter()
            .find(|n| n.eq_ignore_ascii_case(setting))
            .cloned()
            .ok_or_else(|| WslUnavailableReason::DistributionMissing {
                name: setting.to_string(),
            });
    }
    Ok(default
        .and_then(|d| names.iter().find(|n| n.as_str() == d))
        .unwrap_or(&names[0])
        .clone())
}

/// `git version 2.43.0` checked against [`GIT_MIN_VERSION`]: the version
/// text, or why it does not do.
pub fn check_git_version(
    distro: &str,
    out: &str,
) -> Result<(String, (u32, u32)), WslUnavailableReason> {
    let text = out.trim().strip_prefix("git version ").map(str::trim);
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Err(WslUnavailableReason::GitMissing {
            distro: distro.to_string(),
        });
    };
    let mut parts = text.split('.');
    let major = parts.next().and_then(|p| p.parse().ok());
    let minor = parts.next().and_then(|p| {
        p.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()
    });
    match (major, minor) {
        (Some(major), Some(minor)) if (major, minor) >= GIT_MIN_VERSION => {
            Ok((text.to_string(), (major, minor)))
        }
        (Some(_), Some(_)) => Err(WslUnavailableReason::GitTooOld {
            distro: distro.to_string(),
            version: text.to_string(),
        }),
        _ => Err(WslUnavailableReason::GitMissing {
            distro: distro.to_string(),
        }),
    }
}

/// Whether `wsl.exe`'s text says WSL itself is not installed (it answers
/// with the usage text and the install hint, translated: matched on the
/// command it suggests, which is never translated).
pub fn says_not_installed(text: &str) -> bool {
    text.contains("--install")
}

/// A `wsl.exe` command that opens no console window and answers in UTF-8
/// where it can.
#[cfg(windows)]
pub fn wsl_command() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new("wsl.exe");
    cmd.env("WSL_UTF8", "1").creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

/// Runs `wsl.exe <args>` to its end: (success, decoded stdout + stderr).
#[cfg(windows)]
fn run_wsl(args: &[&str]) -> Result<(bool, String), WslUnavailableReason> {
    let out = wsl_command()
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|_| WslUnavailableReason::NotInstalled)?;
    let mut text = decode_wsl_output(&out.stdout);
    text.push_str(&decode_wsl_output(&out.stderr));
    Ok((out.status.success(), text))
}

/// The distribution `setting` names (empty: WSL's default).
#[cfg(windows)]
pub fn resolve_distro(setting: &str) -> Result<String, WslUnavailableReason> {
    let (ok, text) = run_wsl(&["--list", "--verbose"])?;
    if !ok {
        if says_not_installed(&text) {
            return Err(WslUnavailableReason::NotInstalled);
        }
        // No distribution makes `--list` fail too.
        let (ok_q, quiet) = run_wsl(&["--list", "--quiet"])?;
        if !ok_q {
            return Err(if says_not_installed(&quiet) {
                WslUnavailableReason::NotInstalled
            } else {
                WslUnavailableReason::NoDistribution
            });
        }
        return choose_distro(setting, &parse_list_quiet(&quiet), None);
    }
    let (names, default) = parse_list_verbose(&text);
    choose_distro(setting, &names, default.as_deref())
}

/// What a check finds, without starting the helper: the distribution, then
/// `git --version` in it (one short `wsl.exe` each).
#[cfg(windows)]
pub fn probe(setting: &str) -> WslStatus {
    let distro = match resolve_distro(setting) {
        Ok(d) => d,
        Err(reason) => return WslStatus::Unavailable(reason),
    };
    let version = run_wsl(&["-d", &distro, "--cd", "~", "--exec", "git", "--version"]);
    match version {
        Ok((true, text)) => match check_git_version(&distro, &text) {
            Ok((git_version, _)) => {
                if super::helper_bytes().is_none() {
                    WslStatus::Unavailable(WslUnavailableReason::HelperNotBuilt)
                } else {
                    WslStatus::Ready {
                        distro,
                        git_version,
                    }
                }
            }
            Err(reason) => WslStatus::Unavailable(reason),
        },
        Ok((false, _)) => WslStatus::Unavailable(WslUnavailableReason::GitMissing { distro }),
        Err(reason) => WslStatus::Unavailable(reason),
    }
}

/// Off Windows there is no WSL.
#[cfg(not(windows))]
pub fn probe(_setting: &str) -> WslStatus {
    WslStatus::Unavailable(WslUnavailableReason::NotWindows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn wsl_output_decodes_from_utf16_and_utf8() {
        assert_eq!(
            decode_wsl_output(&utf16("Ubuntu\r\nDebian\r\n")),
            "Ubuntu\r\nDebian\r\n"
        );
        assert_eq!(decode_wsl_output("Ubuntu\n".as_bytes()), "Ubuntu\n");
        assert_eq!(decode_wsl_output(b""), "");
    }

    #[test]
    fn the_verbose_list_names_the_default_whatever_the_header_language() {
        let text = "  NOM                    ÉTAT            VERSION\r\n\
                    * Ubuntu-22.04           Running         2\r\n  \
                    Debian                 Stopped         2\r\n  \
                    My Distro              Stopped         1\r\n";
        let (names, default) = parse_list_verbose(text);
        assert_eq!(names, ["Ubuntu-22.04", "Debian", "My Distro"]);
        assert_eq!(default.as_deref(), Some("Ubuntu-22.04"));
        let (names, default) = parse_list_verbose(&decode_wsl_output(&utf16(text)));
        assert_eq!(names.len(), 3);
        assert_eq!(default.as_deref(), Some("Ubuntu-22.04"));
        assert_eq!(
            parse_list_quiet("Ubuntu\r\n\0\r\nDebian\r\n"),
            ["Ubuntu", "Debian"]
        );
    }

    #[test]
    fn the_distribution_is_the_named_one_else_the_default() {
        let names = vec!["Ubuntu".to_string(), "Debian".to_string()];
        assert_eq!(choose_distro("", &names, Some("Debian")).unwrap(), "Debian");
        assert_eq!(choose_distro("", &names, None).unwrap(), "Ubuntu");
        assert_eq!(
            choose_distro("ubuntu", &names, Some("Debian")).unwrap(),
            "Ubuntu"
        );
        assert_eq!(
            choose_distro("Arch", &names, None),
            Err(WslUnavailableReason::DistributionMissing {
                name: "Arch".into()
            })
        );
        assert_eq!(
            choose_distro("", &[], None),
            Err(WslUnavailableReason::NoDistribution)
        );
    }

    #[test]
    fn git_versions_are_checked_against_the_minimum() {
        assert_eq!(
            check_git_version("U", "git version 2.43.0\n").unwrap(),
            ("2.43.0".to_string(), (2, 43))
        );
        assert_eq!(
            check_git_version("U", "git version 2.34.1").unwrap().1,
            (2, 34)
        );
        assert_eq!(
            check_git_version("U", "git version 3.0.0").unwrap().1,
            (3, 0)
        );
        assert_eq!(
            check_git_version("U", "git version 2.17.1"),
            Err(WslUnavailableReason::GitTooOld {
                distro: "U".into(),
                version: "2.17.1".into()
            })
        );
        assert_eq!(
            check_git_version("U", "sh: git: not found"),
            Err(WslUnavailableReason::GitMissing { distro: "U".into() })
        );
        assert!(says_not_installed("... run wsl.exe --install ..."));
        assert!(!says_not_installed("Ubuntu"));
    }
}
