//! Paths between Windows and a WSL distribution, both ways, with `wslpath`'s
//! rules:
//!
//! | Windows | WSL |
//! |---|---|
//! | `C:\Users\me\repo`, `c:/users/me/repo` | `/mnt/c/Users/me/repo` (drive lower case, the rest as written) |
//! | `\\wsl.localhost\Ubuntu\home\me\repo`, `\\wsl$\Ubuntu\...` | `/home/me/repo` (only the distribution git runs in) |
//! | `\\?\C:\...`, `\\?\UNC\wsl.localhost\...` | as without the `\\?\` prefix |
//! | `\\server\share\...`, another distribution | unreachable: a typed error |
//!
//! Back: `/mnt/<drive>/rest` is `<DRIVE>:\rest`; any other absolute path is
//! `\\wsl.localhost\<distro>\rest` (or `\\wsl$\...` when that is how the
//! repository was opened); a relative path is left alone. The automount root
//! (`/mnt/` unless `/etc/wsl.conf` moves it) is asked once with
//! `wslpath -u C:\`.
//!
//! Arguments: only an argument that is entirely an absolute Windows path, or
//! `--option=<absolute Windows path>`, is mapped; the value after `-m` /
//! `--message` (a commit message) never is. Messages git prints (stderr) have
//! their `/mnt/<drive>/...` paths turned back for reading.

use std::path::{Path, PathBuf};

/// How a host path relates to the distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathMap {
    /// Same machine (the tests' in-process helper): nothing is translated.
    Identity,
    Wsl(WslPaths),
}

/// The facts the translation needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslPaths {
    /// Where Windows drives are mounted, with its final `/` (`/mnt/`).
    pub mount_root: String,
    /// The distribution git runs in.
    pub distro: String,
    /// The host of the UNC paths written back (`wsl.localhost` or `wsl$`).
    pub unc_host: String,
}

impl WslPaths {
    pub fn new(distro: &str, mount_root: &str) -> Self {
        let mut mount_root = mount_root.trim().to_string();
        if !mount_root.ends_with('/') {
            mount_root.push('/');
        }
        Self {
            mount_root,
            distro: distro.to_string(),
            unc_host: "wsl.localhost".into(),
        }
    }
}

/// The automount root out of `wslpath -u 'C:\'` (`/mnt/c/` gives `/mnt/`).
pub fn mount_root_from_wslpath(out: &str) -> Option<String> {
    let t = out.trim().trim_end_matches('/');
    let root = t.strip_suffix('c').or_else(|| t.strip_suffix('C'))?;
    root.starts_with('/').then(|| root.to_string())
}

fn is_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b.len() == 2 || b[2] == b'\\' || b[2] == b'/')
}

/// `\\?\C:\x` -> `C:\x`, `\\?\UNC\h\s` -> `\\h\s`.
fn strip_verbatim(s: &str) -> std::borrow::Cow<'_, str> {
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}").into();
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return rest.into();
    }
    s.into()
}

/// Whether `s` is an absolute Windows path (drive or UNC, verbatim or not).
pub fn is_windows_absolute(s: &str) -> bool {
    let s = strip_verbatim(s);
    is_drive_path(&s) || s.starts_with(r"\\") || s.starts_with("//")
}

impl PathMap {
    /// A path of this machine as git in the distribution names it. A path
    /// that is not absolute Windows (relative, or already Linux) is returned
    /// with its separators as they are.
    pub fn to_wsl(&self, host: &str) -> Result<String, String> {
        let PathMap::Wsl(w) = self else {
            return Ok(host.to_string());
        };
        let s = strip_verbatim(host);
        if is_drive_path(&s) {
            let drive = s.as_bytes()[0].to_ascii_lowercase() as char;
            let rest = s[2..].replace('\\', "/");
            let rest = rest.trim_start_matches('/');
            let mut out = format!("{}{drive}", w.mount_root);
            if !rest.is_empty() {
                out.push('/');
                out.push_str(rest);
            }
            return Ok(out);
        }
        if s.starts_with(r"\\") || s.starts_with("//") {
            let body = s[2..].replace('\\', "/");
            let mut parts = body.splitn(3, '/');
            let host_name = parts.next().unwrap_or("");
            let distro = parts.next().unwrap_or("");
            let rest = parts.next().unwrap_or("");
            let wsl_host = host_name.eq_ignore_ascii_case("wsl.localhost")
                || host_name.eq_ignore_ascii_case("wsl$");
            if wsl_host && distro.eq_ignore_ascii_case(&w.distro) {
                return Ok(format!("/{}", rest.trim_end_matches('/')));
            }
            return Err(host.to_string());
        }
        Ok(host.to_string())
    }

    /// A path git in the distribution printed, as this machine names it.
    pub fn to_host(&self, wsl: &str) -> PathBuf {
        PathBuf::from(self.to_host_string(wsl))
    }

    fn to_host_string(&self, wsl: &str) -> String {
        let PathMap::Wsl(w) = self else {
            return wsl.to_string();
        };
        if !wsl.starts_with('/') {
            return wsl.to_string();
        }
        if let Some(rest) = wsl.strip_prefix(&w.mount_root) {
            let mut chars = rest.chars();
            if let Some(drive) = chars.next().filter(char::is_ascii_alphabetic) {
                let after = chars.as_str();
                if after.is_empty() || after.starts_with('/') {
                    let tail = after.trim_start_matches('/').replace('/', "\\");
                    return format!("{}:\\{tail}", drive.to_ascii_uppercase());
                }
            }
        }
        let tail = wsl.trim_start_matches('/').replace('/', "\\");
        format!(r"\\{}\{}\{tail}", w.unc_host, w.distro)
    }

    /// Remembers how a repository was opened (`\\wsl$\` or
    /// `\\wsl.localhost\`) so paths written back read the same way.
    pub fn note_host_spelling(&mut self, host: &str) {
        if let PathMap::Wsl(w) = self {
            let s = strip_verbatim(host).to_ascii_lowercase();
            if s.starts_with(r"\\wsl$\") {
                w.unc_host = "wsl$".into();
            } else if s.starts_with(r"\\wsl.localhost\") {
                w.unc_host = "wsl.localhost".into();
            }
        }
    }

    /// One argument for git there (see the module docs).
    pub fn map_arg(&self, arg: &str) -> Result<String, String> {
        if matches!(self, PathMap::Identity) {
            return Ok(arg.to_string());
        }
        if arg.contains('\n') {
            return Ok(arg.to_string());
        }
        if is_windows_absolute(arg) {
            return self.to_wsl(arg);
        }
        if let Some((opt, value)) = arg.split_once('=') {
            if opt.starts_with("--") && is_windows_absolute(value) {
                return Ok(format!("{opt}={}", self.to_wsl(value)?));
            }
        }
        Ok(arg.to_string())
    }

    /// Every argument, leaving a commit message (the value after `-m` or
    /// `--message`) alone; the value of a `-c key=value` has the paths in it
    /// mapped as in a command ([`Self::map_command`]: a credential helper, an
    /// ssh command), except a `url.<base>.insteadOf` value: the remote URL as
    /// the repository's config spells it, which must stay as it is to match.
    ///
    /// The values `git config` and `git remote` write stay as given (a remote
    /// URL, a config value): the repository's config is shared with the
    /// Windows side, which cannot follow a `/mnt/c/...` path; a remote URL
    /// that is a Windows path reaches git in WSL as a URL rewrite instead.
    /// A `--file` of `git config` is still mapped.
    pub fn map_args(&self, args: &[String]) -> Result<Vec<String>, String> {
        let mut out = Vec::with_capacity(args.len());
        let mut message_next = false;
        let mut config_next = false;
        let mut command: Option<&str> = None;
        let mut file_next = false;
        for arg in args {
            if message_next {
                out.push(arg.clone());
                message_next = false;
                continue;
            }
            if matches!(command, Some("config" | "remote")) {
                let keep = !file_next && !arg.starts_with('-');
                file_next = arg == "-f" || arg == "--file";
                out.push(if keep {
                    arg.clone()
                } else {
                    self.map_arg(arg)?
                });
                continue;
            }
            if command.is_none() && !config_next && !arg.starts_with('-') {
                command = Some(arg.as_str());
            }
            if config_next {
                config_next = false;
                if let Some((key, value)) = arg.split_once('=') {
                    let lower = key.to_ascii_lowercase();
                    let url_match = lower.starts_with("url.") && lower.ends_with("insteadof");
                    if url_match {
                        out.push(arg.clone());
                    } else {
                        out.push(format!("{key}={}", self.map_command(value)));
                    }
                    continue;
                }
            }
            message_next = arg == "-m" || arg == "--message";
            config_next = arg == "-c";
            out.push(self.map_arg(arg)?);
        }
        Ok(out)
    }

    /// A variable's value for git there: an absolute Windows path (a
    /// temporary index, a todo file, a progress file) is mapped; in anything
    /// else (an ssh command), the paths in it ([`Self::map_command`]).
    pub fn map_env_value(&self, value: &str) -> Result<String, String> {
        if is_windows_absolute(value) && !value.contains('\n') {
            self.to_wsl(value)
        } else {
            Ok(self.map_command(value))
        }
    }

    /// A shell command (`ssh -i "C:/Users/me/key"`, `!"C:/Program
    /// Files/x.exe" get`) with each quoted or bare word that is an absolute
    /// Windows path mapped; a path it cannot map is left as it was.
    pub fn map_command(&self, text: &str) -> String {
        if matches!(self, PathMap::Identity) {
            return text.to_string();
        }
        let map = |word: &str| -> Option<String> {
            is_windows_absolute(word)
                .then(|| self.to_wsl(word).ok())
                .flatten()
        };
        let mut out = String::with_capacity(text.len());
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '"' || c == '\'' {
                let start = i + 1;
                let mut end = text.len();
                for (j, d) in chars.by_ref() {
                    if d == c {
                        end = j;
                        break;
                    }
                }
                let inner = &text[start..end];
                out.push(c);
                out.push_str(&map(inner).unwrap_or_else(|| inner.to_string()));
                if end < text.len() {
                    out.push(c);
                }
            } else if c.is_whitespace() || c == '!' {
                out.push(c);
            } else {
                let start = i;
                let mut end = text.len();
                while let Some(&(j, d)) = chars.peek() {
                    if d.is_whitespace() || d == '"' || d == '\'' {
                        end = j;
                        break;
                    }
                    chars.next();
                }
                let word = &text[start..end];
                out.push_str(&map(word).unwrap_or_else(|| word.to_string()));
            }
        }
        out
    }

    /// git's message with its `/mnt/<drive>/...` paths written the Windows
    /// way, for reading. Paths elsewhere in the distribution are left as git
    /// wrote them (they read fine).
    pub fn map_message(&self, text: &str) -> String {
        let PathMap::Wsl(w) = self else {
            return text.to_string();
        };
        let root = w.mount_root.as_str();
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(root) {
            let before_ok = rest[..at]
                .chars()
                .next_back()
                .is_none_or(|c| c.is_whitespace() || "'\"`(:=".contains(c));
            let after = &rest[at + root.len()..];
            let mut it = after.chars();
            let drive_ok = it.next().is_some_and(|c| c.is_ascii_alphabetic())
                && it
                    .next()
                    .is_none_or(|c| c == '/' || c.is_whitespace() || "'\"`)".contains(c));
            out.push_str(&rest[..at]);
            if before_ok && drive_ok {
                let end = after
                    .find(|c: char| c.is_whitespace() || "'\"`)".contains(c))
                    .unwrap_or(after.len());
                let path = format!("{root}{}", &after[..end]);
                out.push_str(&self.to_host_string(&path));
                rest = &after[end..];
            } else {
                out.push_str(root);
                rest = after;
            }
        }
        out.push_str(rest);
        out
    }
}

/// `path` as text for [`PathMap::to_wsl`].
pub fn host_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ubuntu() -> PathMap {
        PathMap::Wsl(WslPaths::new("Ubuntu", "/mnt/"))
    }

    #[test]
    fn drive_paths_map_to_the_mount_root_both_ways() {
        let m = ubuntu();
        assert_eq!(
            m.to_wsl(r"C:\Users\Me\My Repo").unwrap(),
            "/mnt/c/Users/Me/My Repo"
        );
        assert_eq!(m.to_wsl("d:/src/x").unwrap(), "/mnt/d/src/x");
        assert_eq!(m.to_wsl(r"D:\").unwrap(), "/mnt/d");
        assert_eq!(m.to_wsl("E:").unwrap(), "/mnt/e");
        assert_eq!(m.to_wsl(r"\\?\C:\Temp\été x").unwrap(), "/mnt/c/Temp/été x");
        assert_eq!(
            m.to_host("/mnt/c/Users/Me/My Repo"),
            PathBuf::from(r"C:\Users\Me\My Repo")
        );
        assert_eq!(m.to_host("/mnt/d"), PathBuf::from(r"D:\"));
        // Only a single letter after the root is a drive.
        assert_eq!(
            m.to_host("/mnt/wsl/x"),
            PathBuf::from(r"\\wsl.localhost\Ubuntu\mnt\wsl\x")
        );
        // A relative path stays as it is.
        assert_eq!(
            m.to_host(".git/FETCH_HEAD"),
            PathBuf::from(".git/FETCH_HEAD")
        );
        assert_eq!(m.to_wsl("src/main.rs").unwrap(), "src/main.rs");
    }

    #[test]
    fn a_moved_automount_root_is_honoured() {
        let m = PathMap::Wsl(WslPaths::new("Ubuntu", "/"));
        assert_eq!(m.to_wsl(r"C:\x").unwrap(), "/c/x");
        assert_eq!(m.to_host("/c/x"), PathBuf::from(r"C:\x"));
        assert_eq!(
            mount_root_from_wslpath("/mnt/c/\n").as_deref(),
            Some("/mnt/")
        );
        assert_eq!(mount_root_from_wslpath("/c/").as_deref(), Some("/"));
        assert_eq!(mount_root_from_wslpath("C:\\"), None);
    }

    #[test]
    fn the_distribution_s_own_files_map_through_its_unc_names() {
        let mut m = ubuntu();
        assert_eq!(
            m.to_wsl(r"\\wsl.localhost\Ubuntu\home\me\repo").unwrap(),
            "/home/me/repo"
        );
        assert_eq!(
            m.to_wsl(r"\\WSL$\ubuntu\home\me\repo\").unwrap(),
            "/home/me/repo"
        );
        assert_eq!(
            m.to_wsl(r"\\?\UNC\wsl.localhost\Ubuntu\home\me").unwrap(),
            "/home/me"
        );
        assert_eq!(
            m.to_wsl("//wsl.localhost/Ubuntu/srv/a b").unwrap(),
            "/srv/a b"
        );
        assert_eq!(
            m.to_host("/home/me/repo"),
            PathBuf::from(r"\\wsl.localhost\Ubuntu\home\me\repo")
        );
        m.note_host_spelling(r"\\wsl$\Ubuntu\home\me\repo");
        assert_eq!(
            m.to_host("/home/me/repo"),
            PathBuf::from(r"\\wsl$\Ubuntu\home\me\repo")
        );
        // Another distribution, a network share: unreachable.
        assert!(m.to_wsl(r"\\wsl.localhost\Debian\home").is_err());
        assert!(m.to_wsl(r"\\server\share\repo").is_err());
    }

    #[test]
    fn only_whole_path_arguments_are_mapped_and_never_a_message() {
        let m = ubuntu();
        let args: Vec<String> = [
            "worktree",
            "add",
            r"C:\w t",
            "--git-dir=D:\\r\\.git",
            "-m",
            r"C:\temp is full",
            "--message",
            r"D:\x",
            "src/a.rs",
            "HEAD~1",
            "--format=%H",
            "--",
            "file name.txt",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mapped = m.map_args(&args).unwrap();
        assert_eq!(mapped[2], "/mnt/c/w t");
        assert_eq!(mapped[3], "--git-dir=/mnt/d/r/.git");
        assert_eq!(mapped[5], r"C:\temp is full", "a message is not a path");
        assert_eq!(mapped[7], r"D:\x");
        assert_eq!(&mapped[8..], &args[8..]);
        // A multi-line argument is text.
        assert_eq!(m.map_arg("C:\\x\nmore").unwrap(), "C:\\x\nmore");
        assert!(m.map_arg(r"\\server\s").is_err());
        assert_eq!(PathMap::Identity.map_arg(r"C:\x").unwrap(), r"C:\x");
    }

    #[test]
    fn variables_holding_paths_are_mapped_and_commands_are_not() {
        let m = ubuntu();
        assert_eq!(m.map_env_value(r"C:\Temp\idx").unwrap(), "/mnt/c/Temp/idx");
        assert_eq!(
            m.map_env_value("cp \"$GITPOULPI_TODO\"").unwrap(),
            "cp \"$GITPOULPI_TODO\""
        );
        assert_eq!(m.map_env_value(":").unwrap(), ":");
        assert_eq!(m.map_env_value("C").unwrap(), "C");
    }

    #[test]
    fn paths_inside_commands_are_mapped() {
        let m = ubuntu();
        assert_eq!(
            m.map_command(r#"ssh -i "C:/Users/me/.ssh/id key" -o IdentitiesOnly=yes"#),
            r#"ssh -i "/mnt/c/Users/me/.ssh/id key" -o IdentitiesOnly=yes"#
        );
        assert_eq!(
            m.map_command(r#"!"C:\Program Files\GitPoulpi\gitpoulpi.exe" credential get"#),
            r#"!"/mnt/c/Program Files/GitPoulpi/gitpoulpi.exe" credential get"#
        );
        assert_eq!(
            m.map_command(r"D:\tools\helper.exe --x"),
            "/mnt/d/tools/helper.exe --x"
        );
        assert_eq!(m.map_command("cache --timeout=300"), "cache --timeout=300");
        assert_eq!(
            m.map_command(r#"cp "$GITPOULPI_TODO""#),
            r#"cp "$GITPOULPI_TODO""#
        );
        assert_eq!(m.map_command(r#"x "unterminated"#), r#"x "unterminated"#);
        let args: Vec<String> = ["-c", r#"credential.helper=!"C:/h.exe""#, "fetch"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            m.map_args(&args).unwrap()[1],
            r#"credential.helper=!"/mnt/c/h.exe""#
        );
        // What git config and git remote write keeps its spelling; a config
        // file is still mapped.
        let args: Vec<String> = [
            "--no-pager",
            "-c",
            "core.quotePath=false",
            "config",
            "--file",
            r"C:\m",
            "remote.o.url",
            r"C:\r.git",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mapped = m.map_args(&args).unwrap();
        assert_eq!(mapped[5], "/mnt/c/m");
        assert_eq!(mapped[7], r"C:\r.git");
        let args: Vec<String> = ["remote", "add", "o", r"C:\r.git"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(m.map_args(&args).unwrap()[3], r"C:\r.git");
        let args: Vec<String> = ["clone", r"C:\r.git"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(m.map_args(&args).unwrap()[1], "/mnt/c/r.git");
        // A URL rewrite keeps the config's spelling to match it.
        let rewrite = r"url./mnt/c/r.git.insteadOf=C:\r.git";
        let args: Vec<String> = ["-c", rewrite, "push"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(m.map_args(&args).unwrap()[1], rewrite);
        assert_eq!(
            m.map_env_value(r#"ssh -i "C:/k""#).unwrap(),
            r#"ssh -i "/mnt/c/k""#
        );
    }

    #[test]
    fn messages_get_their_drive_paths_back() {
        let m = ubuntu();
        assert_eq!(
            m.map_message("fatal: '/mnt/c/Users/me/x' is not a git repository\n"),
            "fatal: 'C:\\Users\\me\\x' is not a git repository\n"
        );
        assert_eq!(
            m.map_message("error: could not lock /mnt/d/r/.git/index.lock: File exists"),
            "error: could not lock D:\\r\\.git\\index.lock: File exists"
        );
        // Not a path start, or not a drive: unchanged.
        assert_eq!(m.map_message("a/mnt/c/x /mnt/wsl"), "a/mnt/c/x /mnt/wsl");
        assert_eq!(PathMap::Identity.map_message("/mnt/c/x"), "/mnt/c/x");
    }

    #[test]
    fn windows_absolute_detection() {
        for yes in [r"C:\x", "c:/x", "C:", r"\\h\s", "//h/s", r"\\?\C:\x"] {
            assert!(is_windows_absolute(yes), "{yes}");
        }
        for no in ["/home/x", "x/y", "C", "HEAD:path", "a:b", ""] {
            assert!(!is_windows_absolute(no), "{no}");
        }
    }
}
