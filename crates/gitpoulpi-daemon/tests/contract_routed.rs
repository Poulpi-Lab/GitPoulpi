//! The shared contract suite against the daemon's per-operation router with
//! a mixed table (libgit2 main, half the families forced to system git), so
//! a request answered by one implementation and the next by the other still
//! behaves exactly like either one alone.

use std::sync::Arc;

use gitpoulpi_config::{BackendKind, OperationBackend, OperationBackends, OperationFamily};
use gitpoulpi_daemon::{FixedSource, GlobalChoices, RoutedBackend, RoutingSource};

fn mixed() -> RoutedBackend {
    let mut operations = OperationBackends::default();
    for (i, family) in OperationFamily::BOTH.iter().enumerate() {
        if i % 2 == 1 {
            operations.set(*family, OperationBackend::SystemGit);
        }
    }
    let source: Arc<dyn RoutingSource> = Arc::new(FixedSource::new(GlobalChoices {
        main: BackendKind::Libgit2,
        operations,
        ..Default::default()
    }));
    RoutedBackend::production(source, None)
}

macro_rules! contract_tests {
    ($($name:ident),+ $(,)?) => {
        mod routed_mixed {
            $(
                #[test]
                fn $name() {
                    gitpoulpi_testkit::contract::$name(&super::mixed());
                }
            )+
        }
    };
}

gitpoulpi_testkit::for_each_contract_check!(contract_tests);
