//! Noticing an edit of the settings files made from outside (another frontend, `gitpoulpi config set`,
//! a text editor), the way the terminal UI's `theme_watch.rs` does: a cheap fingerprint (modification
//! time and length of each file, a `stat` per file and never a read) compared on a timer. A moved
//! fingerprint starts the real re-read, which runs off the UI thread.

use std::path::Path;
use std::time::SystemTime;

use gitpoulpi_config::ConfigPaths;
use gitpoulpi_session::RecentRepos;

type Stat = Option<(SystemTime, u64)>;

/// `config.toml`, `desktop.toml`, `recent.toml`, and `tui.toml`: the keys homed in the terminal UI's
/// file that the desktop reads too (`merge.side_by_side_min_width`) are read from it once it exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fingerprint([Stat; 4]);

fn stat_of(path: &Path) -> Stat {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

impl Fingerprint {
    pub fn of(paths: &ConfigPaths) -> Self {
        Self([
            stat_of(&paths.config_file()),
            stat_of(&paths.desktop_file()),
            stat_of(&RecentRepos::file_in(paths.config_dir())),
            stat_of(&paths.tui_file()),
        ])
    }
}

/// What was last seen.
#[derive(Debug, Default)]
pub struct Watch {
    seen: Option<Fingerprint>,
}

impl Watch {
    /// Whether `now` differs from the last look. The first look only records.
    pub fn changed(&mut self, now: Fingerprint) -> bool {
        let changed = self.seen.is_some_and(|before| before != now);
        self.seen = Some(now);
        changed
    }

    /// Whether [`Watch::changed`] with `now` would record anything (a first look or a change).
    pub fn is_new(&self, now: Fingerprint) -> bool {
        self.seen != Some(now)
    }

    /// Records `now` without calling it a change: this process wrote the files itself.
    pub fn rebase(&mut self, now: Fingerprint) {
        self.seen = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64, len: u64) -> Stat {
        Some((SystemTime::UNIX_EPOCH + Duration::from_secs(secs), len))
    }

    #[test]
    fn the_first_look_records_and_any_file_moving_is_a_change() {
        let mut w = Watch::default();
        assert!(!w.changed(Fingerprint([at(1, 1), None, None, None])));
        assert!(!w.changed(Fingerprint([at(1, 1), None, None, None])));
        assert!(
            w.changed(Fingerprint([at(2, 1), None, None, None])),
            "config.toml"
        );
        assert!(
            w.changed(Fingerprint([at(2, 1), at(3, 9), None, None])),
            "desktop.toml"
        );
        assert!(
            w.changed(Fingerprint([at(2, 1), None, None, None])),
            "deleted"
        );
        assert!(
            w.changed(Fingerprint([at(2, 1), None, at(5, 5), None])),
            "recent.toml"
        );
        assert!(
            w.changed(Fingerprint([at(2, 1), None, at(5, 5), at(6, 2)])),
            "tui.toml"
        );
    }

    #[test]
    fn our_own_write_is_not_a_change() {
        let mut w = Watch::default();
        w.changed(Fingerprint([at(1, 1), None, None, None]));
        w.rebase(Fingerprint([at(2, 8), None, None, None]));
        assert!(!w.changed(Fingerprint([at(2, 8), None, None, None])));
    }
}
