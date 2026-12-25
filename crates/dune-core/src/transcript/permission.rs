// Adapted from moe (crates/moe-core/src/transcript/permission.rs), AGPL-3.0-only.

use dune_proto::model::transcript::{PermissionOption, SessionItem};
use serde_json::Value;

use super::{Changes, Transcript};

fn option_of(o: &Value) -> PermissionOption {
    PermissionOption {
        id: o["optionId"].as_str().unwrap_or_default().to_string(),
        name: o["name"].as_str().unwrap_or_default().to_string(),
        kind: o["kind"].as_str().unwrap_or_default().to_string(),
    }
}

impl Transcript {
    /// Records a `session/request_permission`; `request_id` is the JSON-RPC
    /// id, kept as its JSON text. An open request with the same id (an agent
    /// that asks again after a re-attach) is superseded: it is marked expired.
    pub fn push_permission(&mut self, request_id: &Value, params: &Value) -> Changes {
        let options = params["options"]
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().map(option_of).collect());

        let id = request_id.to_string();
        let mut changes = Changes::new();

        for (index, item) in self.items.iter_mut().enumerate() {
            if let SessionItem::Permission {
                request_id: asked,
                answer: None,
                expired: expired @ false,
                ..
            } = item
                && *asked == id
            {
                *expired = true;
                changes.push(index);
            }
        }

        changes.extend(
            self.push(SessionItem::Permission {
                request_id: id,
                title: params["toolCall"]["title"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                options,
                answer: None,
                expired: false,
            }),
        );

        changes
    }

    /// Records the option chosen for the permission with that id text.
    pub fn answer_permission(&mut self, request_id: &str, option_id: &str) -> Changes {
        let found = self.items.iter().rposition(
            |i| matches!(i, SessionItem::Permission { request_id: id, .. } if id == request_id),
        );
        let Some(index) = found else {
            return Vec::new();
        };

        if let SessionItem::Permission { answer, .. } = &mut self.items[index] {
            *answer = Some(option_id.to_string());
        }

        vec![index]
    }

    /// Marks every unanswered permission request as expired (its connection ended, so no answer
    /// can reach the agent); returns their indices.
    pub fn expire_permissions(&mut self) -> Changes {
        let mut changes = Changes::new();

        for (index, item) in self.items.iter_mut().enumerate() {
            if let SessionItem::Permission {
                answer: None,
                expired: expired @ false,
                ..
            } = item
            {
                *expired = true;
                changes.push(index);
            }
        }

        changes
    }
}
