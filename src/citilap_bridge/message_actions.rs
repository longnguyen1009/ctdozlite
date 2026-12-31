use super::{auth_headers, hex_encode, validate_bridge_base_url, BridgeConfig};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub fn message_copy_allowed(text: &str) -> bool {
    let normalized = text.to_ascii_lowercase();
    if text.trim().is_empty()
        || [
            "/api/",
            "token=",
            "sig=",
            "signature=",
            "authorization:",
            "api_key=",
            "blob:",
            "data:",
            "file:",
        ]
        .iter()
        .any(|part| normalized.contains(part))
    {
        return false;
    }
    normalized.split_whitespace().all(|word| {
        if !word.contains("//") {
            return true;
        }
        let url = word.trim_matches(['(', ')', '<', '>', '[', ']']);
        !url.contains(['?', '#', '@']) && super::is_safe_https_external_url(url)
    })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReactionReceipt {
    pub task_id: String,
    pub status: String,
    pub icon: String,
}

#[derive(Clone, Deserialize)]
pub struct ForwardPreview {
    pub target_id: String,
    pub recipient: String,
    pub account: String,
    pub text: String,
    pub group: bool,
    pub client_request_id: String,
}

#[derive(Clone)]
pub enum ChatReply {
    Copy(String),
    Denied(u16),
    Preview(ForwardPreview, String),
    Notice(&'static str),
}

#[derive(Clone)]
pub enum ChatAction {
    Copy {
        cid: String,
        mid: String,
    },
    Forward {
        cid: String,
        mid: String,
        target: String,
        ticket: String,
    },
    Reaction {
        cid: String,
        mid: String,
        icon: String,
        previous: String,
        handoff: i64,
        context: i64,
    },
}

impl std::fmt::Debug for ChatAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChatAction(redacted)")
    }
}

const INVALID: &str = "Thao tác không hợp lệ. Hãy tải lại hội thoại.";
const UNKNOWN: &str = "Chưa rõ kết quả. Kiểm tra hội thoại và biên nhận trước khi thao tác lại.";

impl ChatAction {
    pub fn request(&self) -> Result<(String, Value), &'static str> {
        let (cid, mid, op, body) = match self {
            Self::Copy { cid, mid } => (cid, mid, "copy", Value::Null),
            Self::Forward {
                cid,
                mid,
                target,
                ticket,
            } => {
                if target.is_empty() || target == cid || ticket.len() > 160 {
                    return Err(INVALID);
                }
                (
                    cid,
                    mid,
                    "forward",
                    json!({"target_id":target,"confirmation":ticket}),
                )
            }
            Self::Reaction {
                cid,
                mid,
                icon,
                previous,
                handoff,
                context,
            } => {
                if !matches!(
                    icon.as_str(),
                    "👍" | "❤️" | "😆" | "😮" | "😢" | "😠" | "clear"
                ) {
                    return Err(INVALID);
                }
                let mut nonce = [0; 16];
                getrandom::fill(&mut nonce).map_err(|_| INVALID)?;
                (
                    cid,
                    mid,
                    "reaction",
                    json!({"icon":icon,"previous_task_id":previous,
                    "expected_handoff_version":handoff,"expected_context_version":context,
                    "request_id":hex_encode(&nonce)}),
                )
            }
        };
        if ![cid, mid].iter().all(|s| {
            !s.is_empty()
                && s.len() <= 64
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':'))
        }) {
            return Err(INVALID);
        }
        Ok((
            format!("/api/desk/v1/threads/{cid}/messages/{mid}/{op}"),
            body,
        ))
    }

    pub fn parse(&self, data: Value) -> Result<ChatReply, &'static str> {
        let status = match self {
            Self::Copy { cid, mid } => {
                if data["conversation_id"] != *cid || data["message_id"] != *mid {
                    return Err(INVALID);
                }
                let text = data["text"]
                    .as_str()
                    .filter(|v| message_copy_allowed(v))
                    .ok_or(INVALID)?;
                return Ok(ChatReply::Copy(text.to_owned()));
            }
            Self::Forward { target, ticket, .. } if ticket.is_empty() => {
                let preview: ForwardPreview =
                    serde_json::from_value(data["preview"].clone()).map_err(|_| INVALID)?;
                let token = data["confirmation"].as_str().ok_or(INVALID)?;
                if preview.target_id != *target
                    || preview.recipient.trim().is_empty()
                    || preview.account.trim().is_empty()
                    || preview.text.trim().is_empty()
                    || preview.client_request_id.is_empty()
                    || token.is_empty()
                    || token.len() > 160
                {
                    return Err(INVALID);
                }
                return Ok(ChatReply::Preview(preview, token.to_owned()));
            }
            Self::Forward { target, .. }
                if data["ok"] == true
                    && data["conversation_id"] == *target
                    && data["created_task_id"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty()) =>
            {
                data["delivery_status"].as_str()
            }
            Self::Reaction { icon, .. }
                if data["icon"] == *icon
                    && data["task_id"].as_str().is_some_and(|s| !s.is_empty()) =>
            {
                data["status"].as_str()
            }
            _ => return Err(UNKNOWN),
        };
        Ok(ChatReply::Notice(match status {
            Some("SUCCEEDED" | "sent") => "Kênh đã xác nhận thao tác.",
            Some("PENDING" | "LEASED" | "SENDING" | "queued" | "sending") => {
                "Đã tiếp nhận, đang chờ xác nhận từ kênh."
            }
            Some("FAILED" | "CANCELLED_STALE" | "blocked" | "failed" | "cancelled") => {
                "Thao tác bị chặn hoặc thất bại."
            }
            _ => UNKNOWN,
        }))
    }

    pub(super) async fn execute(&self, cfg: &BridgeConfig) -> Result<ChatReply, &'static str> {
        let (path, body) = self.request()?;
        let base = validate_bridge_base_url(&cfg.base_url).map_err(|_| INVALID)?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|_| INVALID)?;
        let url = format!("{base}{path}");
        let request = if matches!(self, Self::Copy { .. }) {
            http.get(url)
        } else {
            http.post(url).json(&body)
        };
        let mut response = request
            .headers(auth_headers(&cfg.api_token))
            .send()
            .await
            .map_err(|_| UNKNOWN)?;
        match response.status().as_u16() {
            200 => {}
            code @ (401 | 403) => return Ok(ChatReply::Denied(code)),
            404 | 409 | 422 | 423 => {
                return Err("Thao tác bị chặn, đã hết hạn hoặc tin đã đổi. Hãy tải lại.")
            }
            _ => return Err(UNKNOWN),
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| UNKNOWN)? {
            if bytes.len() + chunk.len() > 131072 {
                return Err(UNKNOWN);
            }
            bytes.extend_from_slice(&chunk);
        }
        self.parse(serde_json::from_slice(&bytes).map_err(|_| UNKNOWN)?)
    }
}
