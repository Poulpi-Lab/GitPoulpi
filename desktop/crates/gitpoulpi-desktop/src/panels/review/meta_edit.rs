//! The metadata of the request (assignees, reviewers, labels, milestone): the shared picker
//! (`meta::view::open`), and the review read again once the host took the edit.

use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::{Context, Window};

use crate::meta::{self, MetaField, MetaTarget};

use super::{ReviewView, ReviewViewEvent};

impl ReviewView {
    /// Whether the provider takes metadata edits and the request is read.
    pub fn can_edit_meta(&self) -> bool {
        self.loaded.is_some() && meta::supports(self.target.integration.kind)
    }

    /// Whether the repository blocks assignment.
    pub fn assignment_blocked(&self) -> bool {
        gitpoulpi_hosting::scope::assignment_blocked(
            &self.target.integration.id,
            &self.target.project,
        )
    }

    /// The fields the provider takes for this request.
    pub fn meta_fields(&self) -> Vec<MetaField> {
        MetaField::ALL
            .into_iter()
            .filter(|f| meta::supports_field(self.target.integration.kind, *f))
            .collect()
    }

    fn meta_target(&self) -> MetaTarget {
        MetaTarget {
            integration: self.target.integration.clone(),
            all: self.target.all.clone(),
            project: self.target.project.clone(),
            kind: gitpoulpi_hosting::MetaKind::PullRequest,
            number: self.target.number,
            caption: self.target.caption(),
        }
    }

    /// Opens the picker of `field`; once the host took the edit the request is read again.
    pub fn edit_meta(&mut self, field: MetaField, window: &mut Window, cx: &mut Context<Self>) {
        if field == MetaField::Assignees && self.assignment_blocked() {
            return self.say(
                gitpoulpi_i18n::msg::hosting_ui::WHY_ASSIGNMENT_BLOCKED
                    .get()
                    .to_string(),
                cx,
            );
        }
        if !self.can_edit_meta() || !self.meta_fields().contains(&field) {
            return self.say(msg::WHY_NO_META.get().to_string(), cx);
        }
        let me = cx.entity().downgrade();
        meta::view::open(
            window,
            cx,
            self.factory.clone(),
            self.meta_target(),
            field,
            move |text, _, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.say(text, cx);
                    this.refresh(cx);
                    cx.emit(ReviewViewEvent::MetaSaved);
                });
            },
        );
    }
}
