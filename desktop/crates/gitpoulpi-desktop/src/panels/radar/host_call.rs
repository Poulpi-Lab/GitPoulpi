//! The Radar's writes on the host (Merge, Close, Mark as ready) run on a thread of their own with their own
//! runtime, never on the render thread. Tests hand the view a runner that answers from memory.

use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_hosting::HostingClient;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::{ClientFactory as _, DefaultFactory};

use super::acts::{HostAct, HostCall};
use super::prepare::integrations_in;

/// How a host call is made: production talks to the host, a test answers from memory.
pub type HostRunner = Arc<dyn Fn(&HostCall) -> Result<(), String> + Send + Sync>;

/// The real thing over the profiles of the config folder `dir`.
pub fn real_runner(dir: Option<PathBuf>) -> HostRunner {
    Arc::new(move |call| run_call(dir.as_deref(), call))
}

fn run_call(dir: Option<&std::path::Path>, call: &HostCall) -> Result<(), String> {
    let all = dir.map(integrations_in).unwrap_or_default();
    let integration = all
        .iter()
        .find(|i| i.id == call.host_id)
        .ok_or_else(|| msg::radar::why_no_integration(&call.host_id))?;
    let client = DefaultFactory
        .client(integration, &all)
        .map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime
        .block_on(call_host(client.as_ref(), call))
        .map_err(|e| e.to_string())
}

async fn call_host(client: &dyn HostingClient, call: &HostCall) -> gitpoulpi_hosting::Result<()> {
    match (call.act, call.pr) {
        (HostAct::Merge(method), _) => {
            client
                .merge_pull_request(&call.project, call.number, method)
                .await
        }
        (HostAct::Ready, _) => {
            client
                .mark_pull_request_ready(&call.project, call.number)
                .await
        }
        (HostAct::Close, true) => client.close_pull_request(&call.project, call.number).await,
        (HostAct::Close, false) => {
            client
                .set_issue_state(&call.project, call.number, true)
                .await
        }
    }
}
