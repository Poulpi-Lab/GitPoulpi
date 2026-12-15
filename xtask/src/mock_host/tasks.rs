//! Task list ticks on the mock: a new pull / merge request description or
//! comment text is kept, and every later read of it answers the new text,
//! like a real host (the tick flow reads the text again before it writes).
//!
//! - GitHub side: `PATCH /repos/<o>/<r>/pulls/<n>` with a `body` (answered
//!   here) and `PATCH .../issues/comments/<id>` (answered by the conversation
//!   module, kept here); `GET .../issues/<n>`, `.../pulls/<n>` and
//!   `.../issues/<n>/timeline` show them.
//! - GitLab side: `PUT .../merge_requests/<iid>` with a `description`
//!   (answered here) and `PUT .../merge_requests/<iid>/notes/<id>` (kept
//!   here); `GET .../merge_requests/<iid>` and `.../discussions` show them.
//!
//! State is per mock (keyed by its port), like `host_actions`.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::http::Request;

/// `(port, key, text)`: the newest text of each key.
static TEXTS: Mutex<Vec<(u16, String, String)>> = Mutex::new(Vec::new());

fn texts() -> std::sync::MutexGuard<'static, Vec<(u16, String, String)>> {
    TEXTS.lock().unwrap_or_else(|e| e.into_inner())
}

fn keep(port: u16, key: String, text: String) {
    let mut all = texts();
    all.retain(|(p, k, _)| !(*p == port && *k == key));
    all.push((port, key, text));
}

fn kept(port: u16, key: &str) -> Option<String> {
    texts()
        .iter()
        .find(|(p, k, _)| *p == port && k == key)
        .map(|(_, _, t)| t.clone())
}

fn segments(path: &str) -> Vec<&str> {
    path.trim_matches('/').split('/').collect()
}

/// Keeps what a write sends, and answers the writes no other module does.
pub(super) fn write(request: &Request, path: &str, port: u16) -> Option<(u16, String)> {
    let body: Value = serde_json::from_str(&request.body).unwrap_or(Value::Null);
    let seg = segments(path);
    match (request.method.as_str(), seg.as_slice()) {
        ("PATCH", ["api", "v3", "repos", _, _, "pulls", n]) => {
            let text = body["body"].as_str()?;
            keep(port, format!("gh-body-{n}"), text.to_string());
            Some((
                200,
                json!({"number": n.parse::<u64>().ok()?, "body": text}).to_string(),
            ))
        }
        ("PATCH", ["api", "v3", "repos", _, _, "issues", "comments", id]) => {
            let text = body["body"].as_str()?;
            keep(port, format!("gh-comment-{id}"), text.to_string());
            None
        }
        ("PUT", ["api", "v4", "projects", _, "merge_requests", iid]) => {
            let text = body["description"].as_str()?;
            keep(port, format!("gl-description-{iid}"), text.to_string());
            Some((
                200,
                json!({"iid": iid.parse::<u64>().ok()?, "description": text}).to_string(),
            ))
        }
        ("PUT", ["api", "v4", "projects", _, "merge_requests", _, "notes", id]) => {
            let text = body["body"].as_str()?;
            keep(port, format!("gl-note-{id}"), text.to_string());
            None
        }
        _ => None,
    }
}

/// Puts the kept texts into a read's answer.
pub(super) fn overlay(request: &Request, path: &str, port: u16, answer: String) -> String {
    if request.method != "GET" || texts().iter().all(|(p, _, _)| *p != port) {
        return answer;
    }
    let Ok(mut value) = serde_json::from_str::<Value>(&answer) else {
        return answer;
    };
    let seg = segments(path);
    let comment = |prefix: &str, c: &mut Value| {
        let id = match &c["id"] {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => return,
        };
        if let Some(text) = kept(port, &format!("{prefix}{id}")) {
            c["body"] = json!(text);
        }
    };
    match seg.as_slice() {
        ["api", "v3", "repos", _, _, "issues" | "pulls", n] => {
            if let Some(text) = kept(port, &format!("gh-body-{n}")) {
                value["body"] = json!(text);
            }
        }
        ["api", "v3", "repos", _, _, "issues", _, "timeline" | "comments"] => {
            for row in value.as_array_mut().into_iter().flatten() {
                comment("gh-comment-", row);
            }
        }
        ["api", "v4", "projects", _, "merge_requests", iid] => {
            if let Some(text) = kept(port, &format!("gl-description-{iid}")) {
                value["description"] = json!(text);
            }
        }
        ["api", "v4", "projects", _, "merge_requests", _, "discussions"] => {
            for discussion in value.as_array_mut().into_iter().flatten() {
                for note in discussion["notes"].as_array_mut().into_iter().flatten() {
                    comment("gl-note-", note);
                }
            }
        }
        _ => return answer,
    }
    value.to_string()
}
