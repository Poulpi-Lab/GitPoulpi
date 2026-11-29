//! Starts the ✦ suggestion worker (`gitpoulpi_link::review_ai_worker`) for
//! this view: the view's code source is handed over as a [`ReviewCode`], and
//! the terminal's dialogs as the worker's gates. A build without the `ai`
//! feature never shows the controls; its stub answers with the typed "not
//! built" message.

use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

use super::ai::Answer;
use super::ReviewView;

#[cfg(feature = "ai")]
mod real {
    use std::sync::Mutex;

    use gitpoulpi_core::domain::{Blob, FileDiff, Oid};
    use gitpoulpi_link::review_ai_worker::{Poll, ReviewCode};

    use super::super::source::{CodeSource, Pending};

    /// The view's [`CodeSource`] as the worker's [`ReviewCode`].
    pub(in super::super) struct CodeAdapter(pub(in super::super) Mutex<CodeSource>);

    fn poll<T: Send + 'static>(pending: Pending<T>) -> Poll<T> {
        Poll::new(move || pending.take())
    }

    impl ReviewCode for CodeAdapter {
        fn all_files(&self, base: Oid, head: Oid) -> Poll<Vec<FileDiff>> {
            poll(self.0.lock().unwrap().all_files(base, head))
        }

        fn blob(&self, at: Oid, path: &str) -> Poll<Blob> {
            poll(self.0.lock().unwrap().blob(at, path))
        }
    }
}
#[cfg(feature = "ai")]
pub(super) use real::CodeAdapter;

impl ReviewView {
    /// Starts one run of the worker; `cancel` stops it.
    pub(super) fn spawn_suggest(&self, cancel: Arc<AtomicBool>) -> mpsc::Receiver<Answer> {
        #[cfg(feature = "ai")]
        {
            use gitpoulpi_link::review_ai::brief_threads;
            use gitpoulpi_link::review_ai_worker::{start, AskInput};
            let (Some(host), Some(git)) = (&self.host, &self.git) else {
                unreachable!("a run starts once the code and the host are here");
            };
            start(AskInput {
                session: self.sug.session().to_string(),
                repo_root: self.target.repo_root.clone(),
                source: Arc::new(CodeAdapter(std::sync::Mutex::new(self.source.clone()))),
                gates: Arc::new(crate::ai_ui::TermGates),
                #[cfg(test)]
                fake: self.sug.fake.clone(),
                #[cfg(not(test))]
                fake: None,
                title: self.target.title.clone(),
                description: host.detail.body.clone(),
                threads: brief_threads(&host.threads),
                base: git.diff_base,
                head: git.head,
                cancel,
                remote_key: self.target.remote_key(),
                remote_file: self.remote_file(),
                integrations: self.target.all.clone(),
                per_run: self.sug.per_run.clone(),
            })
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = cancel;
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(Err(
                gitpoulpi_core::Error::NotBuilt { feature: "ai" }.to_string()
            ));
            rx
        }
    }
}
