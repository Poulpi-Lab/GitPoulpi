//! The Radar's writes on the host: Merge, Close, Mark as ready, and the Clone
//! of a repository that is not cloned. The refusal rules and the call itself
//! are `gitpoulpi_link::radar::host_acts`; this is the confirmation and the
//! terminal's handling of the answer.
//!
//! Merge and Close change the host and cannot be undone from here, so both
//! stop at a confirmation that names the request, its branches and (for a
//! merge) the method. Mark as ready is reversible on the host (the request can
//! be made a draft again), like the other metadata edits it asks for nothing.
//! The call runs on its own thread; the result comes back through `poll`, which
//! asks every host again so the row changes (a merged or closed request leaves
//! the list, a ready one loses its draft chip).

use std::sync::mpsc;

use gitpoulpi_hosting::MergeMethod;
pub(super) use gitpoulpi_link::radar::host_acts::why_not;
use gitpoulpi_link::radar::host_acts::{start_call, HostAct, HostCall};

use super::*;
use crate::dialog_kit::{Confirm, ConfirmEvent};

/// What a button of the confirmation answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Merge(MergeMethod),
    Close,
    Cancel,
}

/// The confirmation open over the list.
pub(super) struct Asked {
    dialog: Confirm<Choice>,
    call: HostCall,
}

/// A call in flight.
pub(super) struct Acting {
    rx: mpsc::Receiver<Result<(), String>>,
    call: HostCall,
}

fn method_label(method: MergeMethod) -> &'static str {
    match method {
        MergeMethod::Merge => msg::radar::METHOD_MERGE.get(),
        MergeMethod::Squash => msg::radar::METHOD_SQUASH.get(),
        MergeMethod::Rebase => msg::radar::METHOD_REBASE.get(),
    }
}

impl RadarUi {
    /// Merge, Close, Mark as ready on `item`: the refusal, the confirmation,
    /// or the call.
    pub(super) fn host_act(&mut self, item: &Item, act: Act) -> Outcome {
        if let Some(why) = why_not(item, act) {
            return self.say(why);
        }
        if self.acting.is_some() {
            return self.say(msg::radar::MSG_HOST_BUSY.get().to_string());
        }
        let pr = item.kind == ItemKind::Pr;
        let call = |act| HostCall {
            act,
            host_id: item.host_id.clone(),
            project: item.host_project.clone(),
            number: item.number,
            pr,
            label: item.label.clone(),
        };
        match act {
            Act::Ready => {
                let call = call(HostAct::Ready);
                self.spawn(call)
            }
            Act::Merge => {
                let branches = item.branches_text();
                let body =
                    msg::radar::merge_body(item.title.clone(), branches, item.host_project.clone());
                let mut buttons: Vec<(String, Choice)> = MergeMethod::ALL
                    .into_iter()
                    .filter(|m| item.acts.takes(*m))
                    .map(|m| (method_label(m).to_string(), Choice::Merge(m)))
                    .collect();
                buttons.push((msg::radar::CONFIRM_CANCEL.get().to_string(), Choice::Cancel));
                let dialog = Confirm::new(
                    msg::radar::merge_title(item.label.clone()),
                    body,
                    buttons,
                    Choice::Cancel,
                )
                .stacked()
                .keep_breaks()
                .min_width(60);
                self.confirm = Some(Asked {
                    dialog,
                    call: call(HostAct::Merge(MergeMethod::Merge)),
                });
                Outcome::None
            }
            _ => {
                let body = if pr {
                    msg::radar::close_body(
                        item.title.clone(),
                        item.branches_text(),
                        item.host_project.clone(),
                    )
                } else {
                    msg::radar::close_issue_body(item.title.clone(), item.host_project.clone())
                };
                let dialog = Confirm::new(
                    msg::radar::close_title(item.label.clone()),
                    body,
                    vec![
                        (msg::radar::CONFIRM_CLOSE.get().to_string(), Choice::Close),
                        (msg::radar::CONFIRM_CANCEL.get().to_string(), Choice::Cancel),
                    ],
                    Choice::Cancel,
                )
                .stacked()
                .keep_breaks()
                .min_width(60);
                self.confirm = Some(Asked {
                    dialog,
                    call: call(HostAct::Close),
                });
                Outcome::None
            }
        }
    }

    /// The Clone action: the ordinary Clone dialog on the row's project.
    pub(super) fn clone_repo(&mut self, item: &Item) -> Outcome {
        if let Some(why) = why_not(item, Act::CloneRepo) {
            return self.say(why);
        }
        Outcome::CloneRepo(Box::new(CloneRequest {
            integration: item.integration.clone(),
            project: item.host_project.clone(),
            clone_url: item.clone_url.clone(),
        }))
    }

    pub(super) fn confirm_key(&mut self, key: KeyEvent) -> Outcome {
        let Some(asked) = self.confirm.as_mut() else {
            return Outcome::None;
        };
        let event = asked.dialog.on_key(key);
        self.settle_confirm(event)
    }

    pub(super) fn confirm_mouse(&mut self, mouse: MouseEvent) -> Outcome {
        let Some(asked) = self.confirm.as_mut() else {
            return Outcome::None;
        };
        let event = asked.dialog.on_mouse(mouse);
        self.settle_confirm(event)
    }

    fn settle_confirm(&mut self, event: ConfirmEvent<Choice>) -> Outcome {
        let ConfirmEvent::Chose(choice) = event else {
            return Outcome::None;
        };
        let Some(asked) = self.confirm.take() else {
            return Outcome::None;
        };
        let mut call = asked.call;
        match choice {
            Choice::Cancel => Outcome::None,
            Choice::Merge(method) => {
                call.act = HostAct::Merge(method);
                self.spawn(call)
            }
            Choice::Close => self.spawn(call),
        }
    }

    pub(super) fn paint_confirm(&mut self, buf: &mut ratatui::buffer::Buffer, body: Rect) {
        if let Some(asked) = self.confirm.as_mut() {
            asked.dialog.render(buf, body);
        }
    }

    fn spawn(&mut self, call: HostCall) -> Outcome {
        let rx = start_call(call.clone());
        self.acting = Some(Acting { rx, call });
        self.say(msg::radar::MSG_ASKING_HOST.get().to_string())
    }

    /// Takes the answer of the call in flight: the line to show, and the
    /// lists asked again so the row changes.
    pub(super) fn acting_poll(&mut self) -> bool {
        let Some(acting) = self.acting.as_ref() else {
            return false;
        };
        let answer = match acting.rx.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Err("the call stopped".to_string()), // i18n-english
        };
        let Some(acting) = self.acting.take() else {
            return false;
        };
        let label = acting.call.label.clone();
        let text = match answer {
            Ok(()) => {
                self.reload();
                match acting.call.act {
                    HostAct::Merge(_) => msg::radar::msg_merged(label),
                    HostAct::Close => msg::radar::msg_closed(label),
                    HostAct::Ready => msg::radar::msg_ready(label),
                }
            }
            Err(why) => msg::radar::msg_host_failed(label, why),
        };
        self.message = Some(text.clone());
        self.said = Some(text);
        true
    }
}
