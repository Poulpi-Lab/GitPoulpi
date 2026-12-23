//! A big synthetic repository for timing tests: tens of thousands of commits, merged feature branches
//! and branches left open, written with one `git fast-import` (a 50,000-commit history takes seconds).
//!
//! The shape is the perf fixture's (`xtask/src/perf.rs` `build_fixture`): a main line where a feature
//! branch starts every hundred commits and is merged back ten commits later. On top of that, every
//! `open_every` commits a branch starts from main and is never merged (its lane runs beside the main line
//! up to the top of the graph), and every thousandth commit of main is tagged. Deterministic: the same
//! [`BigHistory`] always writes the same objects.
//!
//! Built once into a folder kept between runs ([`BigHistory::build_in`] skips a folder that already
//! holds this shape), so a bench does not pay the import every time.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::{Error, Result};

/// The shape of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BigHistory {
    /// Files in the tree (each about 40 lines).
    pub files: usize,
    /// Commits in all, the branches' included.
    pub commits: usize,
    /// A branch that is never merged starts from main every this many commits (0: none).
    pub open_every: usize,
}

impl Default for BigHistory {
    /// 50,000 commits over 2,000 files, an open branch every 500 commits (100 of them).
    fn default() -> Self {
        Self {
            files: 2000,
            commits: 50_000,
            open_every: 500,
        }
    }
}

impl BigHistory {
    fn marker(&self) -> String {
        format!(
            "big-history files={} commits={} open_every={}\n",
            self.files, self.commits, self.open_every
        )
    }

    /// Whether `dir` already holds this history (written by [`BigHistory::build_in`]).
    pub fn ready_in(&self, dir: &Path) -> bool {
        std::fs::read_to_string(dir.join(".git").join("big-history"))
            .is_ok_and(|m| m == self.marker())
    }

    /// Writes the history into `dir` (removed first), checked out on `main`, unless it is already there.
    /// The marker lives inside `.git`, so the working tree stays clean.
    pub fn build_in(&self, dir: &Path) -> Result<()> {
        if self.ready_in(dir) {
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)?;
        git(
            dir,
            &["init", "-q", "-b", "main", "--object-format=sha1", "."],
        )?;
        let stream = self.stream();
        let mut child = Command::new("git")
            .args(["fast-import", "--quiet", "--done"])
            .current_dir(dir)
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(&stream)?;
        if !child.wait()?.success() {
            return Err(Error::GitFailed("git fast-import".into()));
        }
        git(dir, &["checkout", "-q", "main"])?;
        git(dir, &["config", "user.name", "Dev"])?;
        git(dir, &["config", "user.email", "dev@example.com"])?;
        std::fs::write(dir.join(".git").join("big-history"), self.marker())?;
        Ok(())
    }

    /// The `git fast-import` stream.
    fn stream(&self) -> Vec<u8> {
        let nf = self.files.max(1);
        let files: Vec<String> = (0..nf)
            .map(|i| format!("src/mod{:02}/file{:04}.txt", i % 50, i))
            .collect();
        let mut content: Vec<Vec<String>> = files
            .iter()
            .map(|f| (0..40).map(|j| format!("line {j} of {f}")).collect())
            .collect();
        let mut seed: u64 = 1;
        let mut rnd = move |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % n
        };
        let mut out: Vec<u8> = Vec::with_capacity(self.commits * 1500);
        let mut mark = 0u64;
        let mut t = 1_600_000_000u64;
        let mut commit = |out: &mut Vec<u8>,
                          branch: &str,
                          msg: &str,
                          changes: &[usize],
                          content: &[Vec<String>],
                          from: Option<u64>,
                          merge: Option<u64>|
         -> u64 {
            mark += 1;
            t += 60;
            out.extend(
                format!(
                    "commit refs/heads/{branch}\nmark :{mark}\nauthor Dev {n} <dev{n}@example.com> {t} +0000\ncommitter Dev {n} <dev{n}@example.com> {t} +0000\ndata {}\n{msg}\n",
                    msg.len() + 1,
                    n = mark % 7,
                )
                .as_bytes(),
            );
            if let Some(f) = from {
                out.extend(format!("from :{f}\n").as_bytes());
            }
            if let Some(m) = merge {
                out.extend(format!("merge :{m}\n").as_bytes());
            }
            for &c in changes {
                let body = content[c].join("\n") + "\n";
                out.extend(
                    format!("M 100644 inline {}\ndata {}\n", files[c], body.len()).as_bytes(),
                );
                out.extend(body.as_bytes());
            }
            out.push(b'\n');
            mark
        };
        let all: Vec<usize> = (0..nf).collect();
        let mut main = commit(&mut out, "main", "initial", &all, &content, None, None);
        let mut feat: Option<u64> = None;
        let mut open = 0usize;
        let mut i = 1usize;
        while i < self.commits {
            let k = 1 + rnd(4);
            let ch: Vec<usize> = (0..k).map(|_| rnd(nf)).collect();
            for &f in &ch {
                let line = rnd(40);
                content[f][line] = format!("edit {i} {}", content[f][line]);
            }
            if self.open_every > 0 && i % self.open_every == self.open_every / 2 {
                // A branch left open: three commits from main, never merged.
                open += 1;
                let name = format!("open/b{open:03}");
                let mut tip = main;
                for n in 0..3 {
                    tip = commit(
                        &mut out,
                        &name,
                        &format!("open branch {open} work {n}"),
                        &ch,
                        &content,
                        Some(tip),
                        None,
                    );
                    i += 1;
                }
                continue;
            }
            if i % 100 == 10 {
                feat = Some(main);
            }
            match feat {
                Some(f) if (10..20).contains(&(i % 100)) => {
                    feat = Some(commit(
                        &mut out,
                        &format!("feature/f{}", i / 100),
                        &format!("feature work {i}"),
                        &ch,
                        &content,
                        Some(f),
                        None,
                    ));
                }
                Some(f) if i % 100 == 20 => {
                    main = commit(
                        &mut out,
                        "main",
                        &format!("Merge feature {}", i / 100),
                        &ch,
                        &content,
                        Some(main),
                        Some(f),
                    );
                    feat = None;
                }
                _ => {
                    main = commit(
                        &mut out,
                        "main",
                        &format!("commit {i}: change {k} files"),
                        &ch,
                        &content,
                        Some(main),
                        None,
                    );
                    if i.is_multiple_of(1000) {
                        out.extend(
                            format!("reset refs/tags/v{}\nfrom :{main}\n\n", i / 1000).as_bytes(),
                        );
                    }
                }
            }
            i += 1;
        }
        out.extend(b"done\n");
        out
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<()> {
    let out = Command::new("git").args(args).current_dir(dir).output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(Error::GitFailed(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_history_has_its_commits_branches_and_tags() {
        crate::isolate_process_env();
        let dir = crate::process_tempdir().unwrap();
        let shape = BigHistory {
            files: 20,
            commits: 2100,
            open_every: 500,
        };
        shape.build_in(dir.path()).unwrap();
        assert!(shape.ready_in(dir.path()));
        let run = |args: &[&str]| {
            let out = Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap()
        };
        assert_eq!(run(&["rev-list", "--all", "--count"]).trim(), "2100");
        let branches = run(&["for-each-ref", "--format=%(refname)", "refs/heads"]);
        assert_eq!(branches.lines().filter(|b| b.contains("/open/")).count(), 4);
        assert!(branches.lines().any(|b| b.ends_with("/feature/f1")));
        assert_eq!(run(&["tag"]).lines().count(), 2);
        assert!(run(&["status", "--porcelain"]).is_empty());
        // Built again: kept as it is.
        let head = run(&["rev-parse", "HEAD"]);
        shape.build_in(dir.path()).unwrap();
        assert_eq!(run(&["rev-parse", "HEAD"]), head);
    }
}
