//! The Radar's data and the rules over it, with no window: the scope's repositories, the worker's answers,
//! the board, the filters, the rows and the selection. The view (`view.rs`) draws it and the commands
//! (`acts.rs`) act on it; everything here is tested without either.
//!
//! The shape is the terminal UI's `RadarUi` (its `mod.rs`): a round of the shared worker fills `answers`, a
//! change of data or filter rebuilds the board and the rows, and the selection follows the same item across
//! a rebuild.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Instant;

use gitpoulpi_app::repo_facts::RepoFacts;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::{unix_now, ClientFactory, RadarFactory};
use gitpoulpi_link::radar::account::{self, AccountAnswer, CloneIndex, Offer};
use gitpoulpi_link::radar::model::{
    self, Board, BoardInput, Heading, Item, Narrow, Row, View, Who, WipFacts,
};
use gitpoulpi_link::radar::worker::{self, Msg, Prepare, RadarWorker, RepoAnswer, Setup};
use gitpoulpi_link::radar::Note;
use gitpoulpi_session::{ItemKey, RadarState};

use super::labels::note_of;
use super::prepare::FsPrepare;
use super::scope::{self, ScopeChoice, ScopeRepo, OPEN_TABS};

/// The profile combobox's value for "every profile".
pub const ALL_PROFILES: &str = "";

/// The groups that start folded: the snoozed ones, a count until asked for.
const FOLDED_BY_DEFAULT: [Heading; 1] = [Heading::Snoozed];

/// A profile the Profile list offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileChoice {
    pub id: String,
    pub label: String,
}

/// The enabled profiles that can list requests or issues, named as Settings names them; two profiles with
/// one name get their provider appended.
pub fn profile_choices(integrations: &[gitpoulpi_config::Integration]) -> Vec<ProfileChoice> {
    let usable: Vec<&gitpoulpi_config::Integration> = integrations
        .iter()
        .filter(|i| {
            let caps = i.kind.capabilities();
            i.enabled
                && caps.implemented
                && gitpoulpi_app::features::kind_built(i.kind)
                && (caps.pull_requests || caps.issues)
        })
        .collect();
    usable
        .iter()
        .map(|i| {
            let name = i.display_name();
            let clash = usable
                .iter()
                .filter(|o| o.display_name().eq_ignore_ascii_case(name))
                .count()
                > 1;
            ProfileChoice {
                id: i.id.clone(),
                label: if clash {
                    format!(
                        "{name} ({})",
                        gitpoulpi_link::hosting_rows::provider_name(i.kind)
                    )
                } else {
                    name.to_string()
                },
            }
        })
        .collect()
}

/// What starts the worker and where the Radar keeps its files: production reads the real thing, a test
/// hands over fakes.
#[derive(Clone)]
pub struct Wiring {
    pub factory: Arc<dyn ClientFactory>,
    /// `None`: the filesystem wiring over the config folder.
    pub prepare: Option<Arc<dyn Prepare>>,
    pub now: fn() -> i64,
}

impl Default for Wiring {
    fn default() -> Self {
        Self {
            factory: Arc::new(RadarFactory::default()),
            prepare: None,
            now: unix_now,
        }
    }
}

pub struct RadarModel {
    pub session: String,
    pub dir: Option<PathBuf>,
    worker: Option<RadarWorker>,
    round: u64,
    pub in_flight: bool,
    pub started: Option<Instant>,
    probe: Option<mpsc::Receiver<(PathBuf, RepoFacts)>>,
    pub scopes: Vec<ScopeChoice>,
    pub scope: String,
    pub repos: Vec<ScopeRepo>,
    /// A folder scope's scan, running on a thread: the scope it was started for and what it found.
    scan: Option<mpsc::Receiver<(String, Vec<PathBuf>)>>,
    answers: Vec<RepoAnswer>,
    account_answers: Vec<AccountAnswer>,
    /// The integrations being asked for account-wide rows.
    pub active: Vec<String>,
    /// The code hosts whose lists are off: a hint row each.
    pub offers: Vec<Offer>,
    clones: CloneIndex,
    force_account: bool,
    wips: HashMap<PathBuf, RepoFacts>,
    pub state: RadarState,
    state_path: Option<PathBuf>,
    pub board: Board,
    pub notes: Vec<Note>,
    pub rows: Vec<Row>,
    built_at: i64,
    now: fn() -> i64,
    pub view: View,
    pub who: Who,
    pub profile: String,
    pub profiles: Vec<ProfileChoice>,
    pub query: String,
    pub folded: HashSet<Heading>,
    pub selected: usize,
    pub message: Option<String>,
    /// What the last paint measured, in the order repository, author, `#`, age, branches: the width each
    /// column was drawn with, the automatic one and the widest entry (the terminal UI's `col_eff`,
    /// `col_auto`, `col_content`), and the repository column's limit.
    pub col_eff: [usize; 5],
    pub col_auto: [usize; 5],
    pub col_content: [usize; 5],
    pub repo_max: usize,
}

impl RadarModel {
    /// The model over the config folder `dir`, with the worker `wiring` describes.
    pub fn open(session: &str, dir: Option<PathBuf>, wiring: Wiring) -> Self {
        let prepare = wiring
            .prepare
            .clone()
            .unwrap_or_else(|| Arc::new(FsPrepare::new(dir.clone())));
        let worker = RadarWorker::spawn(wiring.factory, prepare);
        let mut model = Self::with_parts(session, dir, Some(worker), wiring.now);
        model.refresh();
        model
    }

    /// Everything injectable, and no round started.
    pub fn with_parts(
        session: &str,
        dir: Option<PathBuf>,
        worker: Option<RadarWorker>,
        now: fn() -> i64,
    ) -> Self {
        let state_path = dir.as_deref().map(RadarState::file_in);
        let mut state = state_path
            .as_deref()
            .map(RadarState::load)
            .unwrap_or_default();
        state.prune(now());
        let scopes = dir.as_deref().map(scope::choices_in).unwrap_or_default();
        let (scope, repos) = dir
            .as_deref()
            .map(|d| scope::radar_scope_saved(d, session, state.scope.as_deref()))
            .unwrap_or_else(|| (OPEN_TABS.to_string(), Vec::new()));
        let profiles = dir
            .as_deref()
            .map(|d| profile_choices(&super::prepare::integrations_in(d)))
            .unwrap_or_default();
        let profile = valid_profile(&profiles, state.profile.as_deref());
        let mut model = Self {
            session: session.to_string(),
            dir,
            worker,
            round: 0,
            in_flight: false,
            started: None,
            probe: None,
            scopes,
            scope,
            repos,
            scan: None,
            answers: Vec::new(),
            account_answers: Vec::new(),
            active: Vec::new(),
            offers: Vec::new(),
            clones: CloneIndex::default(),
            force_account: false,
            wips: HashMap::new(),
            state,
            state_path,
            board: Board::default(),
            notes: Vec::new(),
            rows: vec![Row::Empty],
            built_at: now(),
            now,
            view: View::All,
            who: Who::Everyone,
            profile,
            profiles,
            query: String::new(),
            folded: FOLDED_BY_DEFAULT.into_iter().collect(),
            selected: 0,
            message: None,
            col_eff: [0; 5],
            col_auto: [0; 5],
            col_content: [0; 5],
            repo_max: 60,
        };
        model.rebuild();
        model
    }

    pub fn now(&self) -> i64 {
        (self.now)()
    }

    // ---- the data -----------------------------------------------------------------------------------

    /// Asks every repository of the scope again: the cached rows stay and are replaced as the hosts answer.
    pub fn refresh(&mut self) {
        if self.folder_needs_scan() {
            return self.start_scan();
        }
        let jobs = worker::unique_jobs(self.repos.iter().map(|r| (r.path.clone(), r.name.clone())));
        if self.worker.is_some() {
            let (tx, rx) = mpsc::channel();
            let paths: Vec<PathBuf> = jobs.iter().map(|j| j.path.clone()).collect();
            std::thread::spawn(move || {
                for path in paths {
                    if let Some(facts) = crate::panels::home::facts::probe(&path) {
                        if tx.send((path, facts)).is_err() {
                            return;
                        }
                    }
                }
            });
            self.probe = Some(rx);
        }
        if let Some(worker) = self.worker.as_mut() {
            let force = std::mem::take(&mut self.force_account);
            self.round = worker.start(jobs, force);
            self.in_flight = true;
            self.started = Some(Instant::now());
        }
        self.rebuild();
    }

    /// The Refresh button, `r` and the palette: a folder scope is scanned again, then everything is asked
    /// again whatever the age of the last answer.
    pub fn reload(&mut self) {
        self.force_account = true;
        if scope::is_folder_scope(&self.scope) && self.scope_folder().is_some() {
            self.start_scan();
        } else {
            self.refresh();
        }
    }

    fn scope_folder(&self) -> Option<PathBuf> {
        scope::folder_of(self.dir.as_deref()?, &self.scope)
    }

    fn folder_needs_scan(&self) -> bool {
        self.scope_folder()
            .is_some_and(|root| scope::cached_repos(&root).is_none())
    }

    fn start_scan(&mut self) {
        let Some(root) = self.scope_folder() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let scope = self.scope.clone();
        std::thread::spawn(move || {
            let found = scope::scan_and_cache(&root);
            let _ = tx.send((scope, found));
        });
        self.scan = Some(rx);
        self.in_flight = true;
        self.started = Some(Instant::now());
        self.rebuild();
    }

    /// Whether a round, a scan or the probe is still running (the view keeps polling).
    pub fn busy(&self) -> bool {
        self.in_flight || self.scan.is_some()
    }

    /// The worker's answers, the probe's facts and a snooze that ended by the clock. True when something on
    /// screen changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(Ok((scope, found))) = self.scan.as_ref().map(|rx| rx.try_recv()) {
            self.scan = None;
            if scope == self.scope {
                self.repos = scope::folder_repos(found);
                self.answers.clear();
                self.wips.clear();
                self.refresh();
                changed = true;
            }
        }
        while let Some(msg) = self.worker.as_ref().and_then(RadarWorker::try_recv) {
            match msg {
                Msg::Answer(answer) if answer.round == self.round => {
                    self.apply_answer(*answer);
                    changed = true;
                }
                Msg::Account(answer) if answer.round == self.round => {
                    self.apply_account(*answer);
                    changed = true;
                }
                Msg::Setup(setup) if setup.round == self.round => {
                    self.apply_setup(*setup);
                    changed = true;
                }
                Msg::Done(round) if round == self.round => {
                    self.in_flight = false;
                    changed = true;
                }
                _ => {}
            }
        }
        if let Some(probe) = &self.probe {
            while let Ok((path, facts)) = probe.try_recv() {
                self.wips.insert(path, facts);
                changed = true;
            }
        }
        let now = self.now();
        let snooze_ended = self
            .state
            .snoozes
            .iter()
            .any(|s| s.until.is_some_and(|u| u > self.built_at && u <= now));
        if changed || snooze_ended {
            self.rebuild();
            changed = true;
        }
        changed
    }

    /// Folds one answer in. A failed or paused one keeps the lists the cache (or an earlier answer) had:
    /// stale beats blank.
    fn apply_answer(&mut self, mut new: RepoAnswer) {
        let Some(i) = self.answers.iter().position(|a| a.path == new.path) else {
            self.answers.push(new);
            return;
        };
        let prev = &self.answers[i];
        if new.cached && !prev.cached {
            return;
        }
        if new.snapshot.problem.is_some() || new.paused.is_some() {
            if new.snapshot.prs.is_empty() {
                new.snapshot.prs = prev.snapshot.prs.clone();
                new.snapshot.can_pulls |= prev.snapshot.can_pulls;
            }
            new.snapshot.fetched_at = prev.snapshot.fetched_at;
        }
        if new.snapshot.issues_problem.is_some() || new.paused.is_some() {
            if new.snapshot.issues.is_empty() {
                new.snapshot.issues = prev.snapshot.issues.clone();
            }
            new.snapshot.fetched_at = prev.snapshot.fetched_at;
        }
        if new.host.is_empty() {
            new.host = prev.host.clone();
        }
        if new.me.is_empty() {
            new.me = prev.me.clone();
        }
        self.answers[i] = new;
    }

    fn apply_account(&mut self, mut new: AccountAnswer) {
        let Some(i) = self.account_answers.iter().position(|a| a.id == new.id) else {
            self.account_answers.push(new);
            return;
        };
        let prev = &self.account_answers[i];
        let failed = new.problem.is_some() || new.paused.is_some();
        if new.cached && !prev.cached && !failed {
            return;
        }
        if failed && new.items.prs.is_empty() && new.items.issues.is_empty() {
            new.items = prev.items.clone();
            new.fetched_at = prev.fetched_at;
        }
        self.account_answers[i] = new;
    }

    fn apply_setup(&mut self, setup: Setup) {
        self.account_answers
            .retain(|a| setup.active.contains(&a.id));
        self.active = setup.active;
        self.offers = setup.offers;
        self.clones = setup.clones;
    }

    /// Recomputes the board, the notes and the rows after any change.
    pub fn rebuild(&mut self) {
        let keep = self.selected_key();
        let now = self.now();
        self.built_at = now;
        let order = |path: &PathBuf| {
            self.repos
                .iter()
                .position(|r| &r.path == path)
                .unwrap_or(usize::MAX)
        };
        let mut answers: Vec<RepoAnswer> = self
            .answers
            .iter()
            .filter(|a| self.repos.iter().any(|r| r.path == a.path))
            .cloned()
            .collect();
        answers.sort_by_key(|a| order(&a.path));
        let wips: Vec<(PathBuf, String, WipFacts)> = self
            .repos
            .iter()
            .filter_map(|r| {
                let facts = self.wips.get(&r.path)?;
                Some((r.path.clone(), r.name.clone(), WipFacts::of(facts)?))
            })
            .collect();
        self.board = Board::build(&BoardInput {
            answers: &answers,
            accounts: &self.account_answers,
            clones: &self.clones,
            wips: &wips,
            state: &self.state,
            now,
        });
        let folder = scope::is_folder_scope(&self.scope);
        self.notes = answers
            .iter()
            .filter_map(|a| note_of(a, now, folder))
            .chain(account::notes(&self.account_answers, now))
            .collect();
        self.relayout_keeping(keep);
    }

    /// Rows from the board and the filters; keeps the selection on the same item when it is listed.
    pub fn relayout(&mut self) {
        let keep = self.selected_key();
        self.relayout_keeping(keep);
    }

    fn relayout_keeping(&mut self, keep: Option<ItemKey>) {
        self.rows = model::rows(
            &self.board,
            self.view,
            Narrow {
                who: self.who,
                profile: &self.profile,
            },
            &self.query,
            &self.folded,
            self.notes.len(),
            self.offers.len(),
        );
        if let Some(key) = keep {
            if let Some(i) = self.rows.iter().position(|r| {
                matches!(r, Row::Item(i) if self.board.items.get(*i).is_some_and(|it| it.key == key))
            }) {
                self.selected = i;
            }
        }
        self.selected = self.selected.min(self.rows.len().saturating_sub(1));
        if matches!(self.rows.get(self.selected), Some(Row::Blank)) {
            self.selected += 1;
        }
    }

    pub fn selected_key(&self) -> Option<ItemKey> {
        match self.rows.get(self.selected)? {
            Row::Item(i) => Some(self.board.items.get(*i)?.key.clone()),
            _ => None,
        }
    }

    pub fn selected_item_index(&self) -> Option<usize> {
        match self.rows.get(self.selected)? {
            Row::Item(i) => Some(*i),
            _ => None,
        }
    }

    pub fn selected_item(&self) -> Option<&Item> {
        self.board.items.get(self.selected_item_index()?)
    }

    pub fn item(&self, row: usize) -> Option<&Item> {
        match self.rows.get(row)? {
            Row::Item(i) => self.board.items.get(*i),
            _ => None,
        }
    }

    pub fn has_row_selected(&self) -> bool {
        self.selected_item_index().is_some()
    }

    pub fn save_state(&self) {
        if let Some(path) = &self.state_path {
            let _ = self.state.save(path);
        }
    }

    // ---- selection -----------------------------------------------------------------------------------

    /// The first row the selection can stop on: not the spacer, nor the "nothing to show" line of an empty
    /// list. Down from the filter lands there; Up there goes back to the filter.
    pub fn first_stop(&self) -> Option<usize> {
        self.rows
            .iter()
            .position(|r| !matches!(r, Row::Blank | Row::Empty))
    }

    /// Moves the selection by `delta` rows, skipping the spacer.
    pub fn step(&mut self, delta: isize) {
        let last = self.rows.len().saturating_sub(1) as isize;
        let mut to = (self.selected as isize + delta).clamp(0, last);
        if matches!(self.rows.get(to as usize), Some(Row::Blank)) {
            to = (to + if delta < 0 { -1 } else { 1 }).clamp(0, last);
        }
        self.selected = to as usize;
    }

    /// The heading the selected row is under (or is).
    fn heading_at(&self, row: usize) -> Option<Heading> {
        self.rows[..=row.min(self.rows.len().saturating_sub(1))]
            .iter()
            .rev()
            .find_map(|r| match r {
                Row::Heading(h, _) => Some(*h),
                _ => None,
            })
    }

    /// Folds or unfolds the group of the selected row (the selection lands on its heading).
    pub fn toggle_fold(&mut self) {
        let Some(heading) = self.heading_at(self.selected) else {
            return;
        };
        if !self.folded.remove(&heading) {
            self.folded.insert(heading);
        }
        self.relayout();
        if let Some(i) = self
            .rows
            .iter()
            .position(|r| matches!(r, Row::Heading(h, _) if *h == heading))
        {
            self.selected = i;
        }
    }

    // ---- filters -------------------------------------------------------------------------------------

    pub fn set_query(&mut self, text: &str) {
        self.query = text.to_string();
        self.selected = 0;
        self.relayout();
    }

    pub fn set_view(&mut self, view: View) {
        self.view = view;
        self.selected = 0;
        self.relayout();
    }

    pub fn set_who(&mut self, who: Who) {
        self.who = who;
        self.selected = 0;
        self.relayout();
    }

    pub fn set_profile(&mut self, id: &str) {
        if self.profile != id {
            self.profile = id.to_string();
            self.state.profile = (!id.is_empty()).then(|| id.to_string());
            self.save_state();
            self.selected = 0;
            self.relayout();
        }
    }

    /// Picks a scope (an unset folder asks for its Settings row instead: the key is returned).
    pub fn set_scope(&mut self, id: &str) -> Option<&'static str> {
        if scope::is_folder_scope(id) {
            let unset = self
                .dir
                .as_deref()
                .is_none_or(|d| scope::folder_of(d, id).is_none());
            if unset {
                return Some(if id == scope::CLONE_FOLDER {
                    "repos.clone_root"
                } else {
                    "repos.browse_root"
                });
            }
        }
        self.scope = id.to_string();
        self.state.scope = Some(id.to_string());
        self.save_state();
        if let Some(dir) = &self.dir {
            self.repos = scope::repos_in(dir, &self.session, id);
        }
        self.answers.clear();
        self.wips.clear();
        self.refresh();
        None
    }

    pub fn toggle_not_cloned(&mut self) -> String {
        self.state.show_not_cloned = !self.state.show_not_cloned;
        self.save_state();
        self.rebuild();
        if self.state.show_not_cloned {
            msg::radar::MSG_NOT_CLONED_SHOWN.get().to_string()
        } else {
            msg::radar::MSG_NOT_CLONED_HIDDEN.get().to_string()
        }
    }

    pub fn toggle_drafts(&mut self) -> String {
        self.state.show_drafts = !self.state.show_drafts;
        self.save_state();
        self.rebuild();
        if self.state.show_drafts {
            msg::radar::MSG_DRAFTS_SHOWN.get().to_string()
        } else {
            msg::radar::MSG_DRAFTS_HIDDEN.get().to_string()
        }
    }

    /// Turns on the review requests of the offered code host `index`, then asks again.
    pub fn turn_on(&mut self, index: usize) -> String {
        let Some(offer) = self.offers.get(index).cloned() else {
            return msg::radar::MSG_NOTHING_TO_TURN_ON.get().to_string();
        };
        let Some(dir) = self.dir.clone() else {
            return msg::radar::msg_turn_on_failed(msg::radar::WHY_NO_CONFIG.get());
        };
        match super::prepare::turn_on_review_requests(&dir, &offer.id) {
            Ok(()) => {
                self.offers.retain(|o| o.id != offer.id);
                self.force_account = true;
                self.refresh();
                msg::radar::msg_turned_on(offer.label)
            }
            Err(why) => msg::radar::msg_turn_on_failed(why),
        }
    }

    /// Re-reads what Settings may have changed since the Radar opened (the profiles).
    pub fn reread_profiles(&mut self) {
        if let Some(dir) = self.dir.as_deref() {
            self.profiles = profile_choices(&super::prepare::integrations_in(dir));
        }
        if valid_profile(&self.profiles, Some(&self.profile)) != self.profile {
            self.profile = ALL_PROFILES.to_string();
            self.relayout();
        }
    }

    /// Repositories of the answers that are not linked to a host.
    pub fn unlinked_count(&self) -> u64 {
        self.answers
            .iter()
            .filter(|a| !a.linked() && a.snapshot.problem.is_none() && a.paused.is_none())
            .count() as u64
    }

    /// The line under the filter: the counts, and what the selected request says about itself.
    pub fn status_line(&self) -> String {
        let mut line = format!(
            "{}  \u{00B7}  {}",
            msg::radar::status_items(self.board.items.len() as u64),
            msg::radar::status_repos(self.repos.len() as u64)
        );
        if scope::is_folder_scope(&self.scope) {
            let unlinked = self.unlinked_count();
            if unlinked > 0 {
                line.push_str(&format!(
                    "  \u{00B7}  {}",
                    msg::radar::status_unlinked(unlinked)
                ));
            }
        }
        if let Some(item) = self.selected_item() {
            let mut words = super::labels::status_words(item);
            if item.repo.is_none() {
                words.insert(0, msg::radar::NOT_CLONED.get().to_string());
            }
            line.push_str(&format!(
                "  \u{00B7}  {} {} {}",
                if item.project.is_empty() {
                    &item.repo_name
                } else {
                    &item.project
                },
                item.label,
                super::labels::row_title(item)
            ));
            if !words.is_empty() {
                line.push_str(&format!(": {}", words.join(", ")));
            }
            let branches = item.branches_text();
            if !branches.is_empty() {
                line.push_str(&format!(" ({branches})"));
            }
        }
        line
    }

    /// The name Settings gives profile `id` (the id itself when no answer carries it).
    pub fn profile_label(&self, id: &str) -> String {
        self.account_answers
            .iter()
            .find(|a| a.id == id)
            .map_or_else(|| id.to_string(), |a| a.label.clone())
    }

    /// What `act` is for the row under the selection: the action's text the status line uses.
    pub fn describe(item: &Item) -> String {
        match item.kind {
            model::ItemKind::Wip => item.repo_name.clone(),
            _ => format!("{} {}", item.label, item.title),
        }
    }
}

/// `saved` when it still names a profile of `choices`, else all of them.
pub fn valid_profile(choices: &[ProfileChoice], saved: Option<&str>) -> String {
    match saved {
        Some(id) if choices.iter().any(|c| c.id == id) => id.to_string(),
        _ => ALL_PROFILES.to_string(),
    }
}
