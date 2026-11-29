//! The history-rewrite workbench's analysis tabs, the daemon side: the
//! requests the Secrets, Size and Identities tabs make, the run that waits
//! for a scan or an analysis (with its progress), and the tab states a
//! frontend keeps (the neutral rows of `gitpoulpi_app::rewrite_analysis` plus
//! what is in flight).
//!
//! A frontend keeps one [`SecretsState`], one [`SizeState`] and one
//! [`IdentitiesState`], starts a request with the `start_*` / `load_*` /
//! `save_*` functions, hands the connection's latest job progress to
//! [`JobRun::poll`] every tick, and applies the answer to the state's `list`
//! (`finished`, `loaded_list`, `merged`, or the error text). Nothing here
//! waits.

use std::ops::{Deref, DerefMut};
use std::time::Instant;

use gitpoulpi_app::rewrite_analysis::identities::IdentitiesList;
use gitpoulpi_app::rewrite_analysis::secrets::SecretsList;
use gitpoulpi_app::rewrite_analysis::size::SizeList;
use gitpoulpi_core::domain::rewrite::{
    Ident, IdentityList, MailmapAdded, RewriteProgress, Scope, ScopeOptions, SecretScan,
    SizeAnalysis,
};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::Error as CoreError;

type GitResult<T> = std::result::Result<T, CoreError>;
use gitpoulpi_ipc::mailmap::{AddArgs, IdentitiesArgs};
use gitpoulpi_ipc::rewrite::{AnalyzeArgs, ScanSecretsArgs};

use crate::client::{Reply, Requester};

/// Rows asked for in each list of the Size tab.
pub const SIZE_TOP: u32 = 200;

/// A job on its way (a secrets scan or a size analysis): the answer, and the
/// progress of the daemon job that computes it.
pub struct JobRun<T> {
    pub reply: Reply<T>,
    pub since: Instant,
    /// The daemon job, known from the first progress report that is its own.
    pub job: Option<u64>,
    pub progress: Option<RewriteProgress>,
    /// The progress the connection already held when the job was sent: the
    /// last report of an earlier job, which is not this one's.
    baseline: Option<Option<(u64, RewriteProgress)>>,
    /// The scope the job reads, to tell when the recipe's has moved on.
    pub scope: Scope,
}

impl<T> JobRun<T> {
    pub fn new(reply: Reply<T>, scope: Scope) -> Self {
        Self {
            reply,
            since: Instant::now(),
            job: None,
            progress: None,
            baseline: None,
            scope,
        }
    }

    /// Takes the connection's latest job progress (`None` when it has none)
    /// and the answer when it has come, with the scope the job read. Never
    /// waits.
    pub fn poll(
        &mut self,
        progress: Option<(u64, RewriteProgress)>,
    ) -> Option<(GitResult<T>, Scope)> {
        match self.baseline {
            None => self.baseline = Some(progress),
            Some(base) => {
                if let Some((job, report)) = progress {
                    if base != Some((job, report)) {
                        self.job = Some(job);
                        self.progress = Some(report);
                    }
                }
            }
        }
        let answer = self.reply.take()?;
        Some((answer, self.scope.clone()))
    }
}

/// Whether a failure is the user's cancel of the job.
pub fn is_canceled(error: &CoreError) -> bool {
    use gitpoulpi_core::TypedError as T;
    matches!(error.typed(), Some(T::Canceled { .. }))
}

/// A failure as the line the tab shows.
pub fn error_line(error: &CoreError) -> String {
    crate::client::error_text::error_text(error)
}

// ---------------------------------------------------------------- Secrets

/// The Secrets tab: the neutral list and the scan in flight.
#[derive(Default)]
pub struct SecretsState {
    pub list: SecretsList,
    pub running: Option<JobRun<SecretScan>>,
}

impl Deref for SecretsState {
    type Target = SecretsList;
    fn deref(&self) -> &SecretsList {
        &self.list
    }
}

impl DerefMut for SecretsState {
    fn deref_mut(&mut self) -> &mut SecretsList {
        &mut self.list
    }
}

/// "Scan for secrets": the request for `scope`.
pub fn scan_secrets_request(scope: &Scope) -> (OperationKind, serde_json::Value) {
    let args = ScanSecretsArgs {
        scope: scope.clone(),
    };
    (
        OperationKind::RewriteScanSecrets,
        serde_json::to_value(args).unwrap_or_default(),
    )
}

/// Sends the scan of `scope`.
pub fn start_scan(requester: &Requester, scope: Scope) -> JobRun<SecretScan> {
    let (kind, args) = scan_secrets_request(&scope);
    JobRun::new(requester.call(kind, args), scope)
}

// ------------------------------------------------------------------- Size

/// The Size tab: the neutral list and the analysis in flight.
#[derive(Default)]
pub struct SizeState {
    pub list: SizeList,
    pub running: Option<JobRun<SizeAnalysis>>,
}

impl Deref for SizeState {
    type Target = SizeList;
    fn deref(&self) -> &SizeList {
        &self.list
    }
}

impl DerefMut for SizeState {
    fn deref_mut(&mut self) -> &mut SizeList {
        &mut self.list
    }
}

/// "Analyse sizes": the request for `scope`.
pub fn analyze_request(scope: &Scope) -> (OperationKind, serde_json::Value) {
    let args = AnalyzeArgs {
        scope: scope.clone(),
        top: SIZE_TOP,
    };
    (
        OperationKind::RewriteAnalyze,
        serde_json::to_value(args).unwrap_or_default(),
    )
}

/// Sends the analysis of `scope`.
pub fn start_analysis(requester: &Requester, scope: Scope) -> JobRun<SizeAnalysis> {
    let (kind, args) = analyze_request(&scope);
    JobRun::new(requester.call(kind, args), scope)
}

// ------------------------------------------------------------- Identities

/// The Identities tab: the neutral list and the requests in flight.
#[derive(Default)]
pub struct IdentitiesState {
    pub list: IdentitiesList,
    /// The list being read, with the scope it is read for.
    pub load: Option<(Reply<IdentityList>, Scope)>,
    /// The `.mailmap` lines being written.
    pub saving: Option<Reply<MailmapAdded>>,
}

impl Deref for IdentitiesState {
    type Target = IdentitiesList;
    fn deref(&self) -> &IdentitiesList {
        &self.list
    }
}

impl DerefMut for IdentitiesState {
    fn deref_mut(&mut self) -> &mut IdentitiesList {
        &mut self.list
    }
}

impl IdentitiesState {
    /// A load, a save or neither is in the way of a merge.
    pub fn in_flight(&self) -> bool {
        self.load.is_some() || self.saving.is_some()
    }
}

/// The request for the identities of `scope`.
pub fn identities_request(
    scope: &Scope,
    options: &ScopeOptions,
) -> (OperationKind, serde_json::Value) {
    let args = IdentitiesArgs {
        scope: scope.clone(),
        options: options.clone(),
    };
    (
        OperationKind::MailmapIdentities,
        serde_json::to_value(args).unwrap_or_default(),
    )
}

/// Asks for the identities of `scope`.
pub fn load_identities(
    requester: &Requester,
    scope: Scope,
    options: &ScopeOptions,
) -> (Reply<IdentityList>, Scope) {
    let (kind, args) = identities_request(&scope, options);
    (requester.call(kind, args), scope)
}

/// The request that maps every identity of `from` to `canonical` in the
/// repository's `.mailmap` (one journaled step the Undo takes back).
pub fn mailmap_add_request(
    canonical: Ident,
    from: Vec<Ident>,
) -> (OperationKind, serde_json::Value) {
    let args = AddArgs {
        canonical,
        from,
        file: None,
    };
    (
        OperationKind::MailmapAdd,
        serde_json::to_value(args).unwrap_or_default(),
    )
}

/// Writes the merge.
pub fn save_merge(
    requester: &Requester,
    canonical: Ident,
    from: Vec<Ident>,
) -> Reply<MailmapAdded> {
    let (kind, args) = mailmap_add_request(canonical, from);
    requester.call(kind, args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::rewrite::RewritePhase;

    #[test]
    fn the_requests_name_their_operation_and_scope() {
        let scope = Scope::default();
        let (kind, args) = scan_secrets_request(&scope);
        assert_eq!(kind, OperationKind::RewriteScanSecrets);
        assert!(args.get("scope").is_some());
        let (kind, args) = analyze_request(&scope);
        assert_eq!(kind, OperationKind::RewriteAnalyze);
        assert_eq!(args["top"], SIZE_TOP);
        let (kind, _) = identities_request(&scope, &ScopeOptions::default());
        assert_eq!(kind, OperationKind::MailmapIdentities);
        let a = Ident::new("A", "a@x");
        let (kind, args) = mailmap_add_request(a.clone(), vec![Ident::new("B", "b@x")]);
        assert_eq!(kind, OperationKind::MailmapAdd);
        assert!(args.get("canonical").is_some());
    }

    #[test]
    fn a_job_ignores_the_progress_it_found_and_keeps_its_own() {
        let (reply, answer) = Reply::<u8>::channel();
        let mut run = JobRun::new(reply, Scope::default());
        let old = RewriteProgress {
            phase: RewritePhase::Walking,
            done: 0,
            total: 0,
        };
        // The first call only records what the connection already held.
        assert!(run.poll(Some((1, old))).is_none());
        assert_eq!(run.job, None);
        assert!(run.poll(Some((1, old))).is_none());
        assert_eq!(run.job, None);
        assert!(run.poll(Some((2, old))).is_none());
        assert_eq!(run.job, Some(2));
        answer(Ok(7));
        let (result, _) = run.poll(None).expect("answered");
        assert_eq!(result.unwrap(), 7);
    }
}
