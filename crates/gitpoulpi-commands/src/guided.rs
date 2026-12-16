//! A refusal with proposed actions ([`gitpoulpi_core::domain::guided`]) in
//! the CLI's and the MCP server's JSON: the case, its facts, the message
//! and the commands that do what a UI would propose.
//!
//! `Session` flattens a failed call to its message, so the guidance travels
//! on the side, keyed by that message (as the error's detail does):
//! [`guidance_for`] finds it again where the failure is reported.

use gitpoulpi_core::domain::guided::{DivergedOp, Guidance};
use gitpoulpi_core::domain::{
    OperationKind, PullMode, PushRejectReason, RebaseRefusal, UndoRefusal,
};
use gitpoulpi_core::TypedError;
use serde_json::Value;

static GUIDANCE: std::sync::Mutex<Vec<(String, Guidance)>> = std::sync::Mutex::new(Vec::new());

/// Remembers the guidance of a failure whose message is `message`.
pub(crate) fn remember(message: &str, guidance: Guidance) {
    let mut all = GUIDANCE.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(m, _)| m != message);
    all.push((message.to_string(), guidance));
    if all.len() > 16 {
        all.remove(0);
    }
}

/// The guidance of a failure whose message is `message` (or which
/// `message` wraps), when it had one.
pub fn guidance_for(message: &str) -> Option<Guidance> {
    let all = GUIDANCE.lock().unwrap_or_else(|e| e.into_inner());
    all.iter()
        .rev()
        .find(|(m, _)| message.contains(m.as_str()))
        .map(|(_, g)| g.clone())
}

/// The JSON a caller reads: `case` and its facts, `message`, and
/// `suggestions` (`[{label, command}]`).
pub fn to_json(guidance: &Guidance) -> Value {
    let mut value = serde_json::to_value(guidance).unwrap_or_default();
    if let Some(map) = value.as_object_mut() {
        map.insert("message".into(), guidance.message().into());
        map.insert(
            "suggestions".into(),
            serde_json::to_value(guidance.suggestions()).unwrap_or_default(),
        );
    }
    value
}

/// A refusal a caller can tell from a failure, with the proposed commands:
/// `{"refused": {reason, message, guidance}}`, exit code 2.
pub(crate) fn refused(guidance: &Guidance) -> crate::commands::Emitted {
    let message = guidance.message();
    let mut human = format!("refused: {message}");
    for s in guidance.suggestions() {
        human.push_str(&format!("\n  {}: {}", s.label, s.command));
    }
    crate::commands::Emitted {
        json: serde_json::json!({ "refused": {
            "reason": guidance.code(),
            "message": message,
            "guidance": to_json(guidance),
        } }),
        human,
        exit_code: 2,
    }
}

/// The guidance a refusal carries, read from the request that was refused
/// and the typed error it got: `Guided` as it is, and the older typed
/// refusals that name a case of their own.
pub fn from_refusal(command: OperationKind, args: &Value, typed: &TypedError) -> Option<Guidance> {
    let text = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_string);
    match (command, typed) {
        (_, TypedError::Guided(g)) => Some(g.clone()),
        (OperationKind::Pull, TypedError::NotFastForward) => {
            let ff_only = args
                .get("opts")
                .and_then(|o| o.get("mode"))
                .and_then(|m| serde_json::from_value::<PullMode>(m.clone()).ok())
                == Some(PullMode::FastForwardOnly);
            ff_only.then(|| Guidance::Diverged {
                operation: DivergedOp::Pull,
                branch: "HEAD".to_string(),
                onto: None,
            })
        }
        (OperationKind::FastForward, TypedError::NotFastForward) => Some(Guidance::Diverged {
            operation: DivergedOp::FastForward,
            branch: text("branch").unwrap_or_default(),
            onto: text("target"),
        }),
        (
            OperationKind::Undo | OperationKind::Redo,
            TypedError::UndoRefused(UndoRefusal::InProgress { op }),
        ) => Some(Guidance::OperationInProgress {
            in_progress: op.clone(),
            operation: if command == OperationKind::Undo {
                "undo".into()
            } else {
                "redo".into()
            },
        }),
        (
            OperationKind::RebaseInteractive,
            TypedError::RebaseRefused(RebaseRefusal::OperationInProgress),
        ) => Some(Guidance::OperationInProgress {
            in_progress: "operation".into(),
            operation: "interactive rebase".into(),
        }),
        (_, TypedError::PushRejected(r)) if r.reason == PushRejectReason::StaleLease => {
            Some(Guidance::StaleLease {
                remote: r.remote.clone(),
                branch: r.branch.clone(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::PushRejection;

    #[test]
    fn the_json_names_the_case_its_facts_and_the_commands() {
        let json = to_json(&Guidance::DeleteUnmerged {
            branch: "topic".into(),
            commits: 2,
            upstream: None,
            worktree: None,
        });
        assert_eq!(json["case"], "delete_unmerged");
        assert_eq!(json["commits"], 2);
        assert_eq!(
            json["suggestions"][0]["command"],
            "gitpoulpi branch delete topic --force"
        );
        assert!(json["message"].as_str().unwrap().contains("2 commits"));
    }

    #[test]
    fn older_typed_refusals_read_as_their_case() {
        let ff_only = serde_json::json!({ "opts": { "mode": "fast_forward_only" } });
        assert_eq!(
            from_refusal(OperationKind::Pull, &ff_only, &TypedError::NotFastForward)
                .map(|g| g.code()),
            Some("diverged")
        );
        let merge = serde_json::json!({ "opts": { "mode": "merge" } });
        assert_eq!(
            from_refusal(OperationKind::Pull, &merge, &TypedError::NotFastForward),
            None
        );
        assert_eq!(
            from_refusal(
                OperationKind::Undo,
                &serde_json::json!({}),
                &TypedError::UndoRefused(UndoRefusal::InProgress { op: "merge".into() })
            ),
            Some(Guidance::OperationInProgress {
                in_progress: "merge".into(),
                operation: "undo".into()
            })
        );
        let stale = TypedError::PushRejected(PushRejection {
            remote: "origin".into(),
            branch: "main".into(),
            reason: PushRejectReason::StaleLease,
            detail: None,
        });
        assert_eq!(
            from_refusal(OperationKind::Push, &serde_json::json!({}), &stale).map(|g| g.code()),
            Some("stale_lease")
        );
    }

    #[test]
    fn a_remembered_guidance_is_found_by_a_message_that_wraps_it() {
        remember("tag v9 already exists", Guidance::StaleIndexLock);
        assert_eq!(
            guidance_for("error: tag v9 already exists"),
            Some(Guidance::StaleIndexLock)
        );
        assert_eq!(guidance_for("something else entirely"), None);
    }
}
