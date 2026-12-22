//! Reference pure-Rust Tier-2 sidecar extension for ctdozlite.
//!
//! Build with `cargo build --release`, copy `target/release/ext-telegram-tab(.exe)` into `bin/`,
//! and drop the folder into `<data_dir>/extensions/telegram-chat/`.

use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

struct ChatState {
    bot_token: String,
    selected_chat: usize,
    chats: Vec<(String, Vec<String>)>,
}

impl ChatState {
    fn new() -> Self {
        Self {
            bot_token: String::new(),
            selected_chat: 0,
            chats: vec![
                (
                    "Saved Messages".into(),
                    vec!["Chào mừng đến với Telegram Tab thuần Rust trên ctdozlite!".into()],
                ),
                (
                    "ctdozlite Community".into(),
                    vec!["Gắn Bot Token ở thanh trên để kết nối Telegram Bot API.".into()],
                ),
            ],
        }
    }

    fn render_tree(&self) -> Value {
        let mut list_items = Vec::new();
        for (idx, (title, msgs)) in self.chats.iter().enumerate() {
            list_items.push(json!({
                "type": "list_item",
                "id": format!("chat_{idx}"),
                "title": title,
                "subtitle": msgs.last().cloned().unwrap_or_default(),
                "selected": idx == self.selected_chat,
                "action_id": format!("select_chat:{idx}")
            }));
        }

        let (active_title, active_msgs) = self
            .chats
            .get(self.selected_chat)
            .cloned()
            .unwrap_or_else(|| ("Telegram".into(), vec![]));
        let mut msg_nodes = vec![json!({ "type": "heading", "text": active_title }), json!({ "type": "divider" })];
        for m in active_msgs {
            msg_nodes.push(json!({
                "type": "card",
                "children": [{ "type": "text", "text": m }]
            }));
        }

        json!({
            "type": "split",
            "left_width": 250,
            "left": {
                "type": "column",
                "children": [
                    { "type": "heading", "text": "Telegram (Rust)" },
                    { "type": "text_input", "field_id": "bot_token", "placeholder": "Bot Token (123456:ABC...)", "submit_action_id": "save_token" },
                    { "type": "button", "label": "Lưu Token", "variant": "primary", "action_id": "save_token" },
                    { "type": "divider" },
                    { "type": "scroll", "id": "tg_list", "children": list_items }
                ]
            },
            "right": {
                "type": "column",
                "children": [
                    { "type": "scroll", "id": "tg_msgs", "children": msg_nodes },
                    { "type": "divider" },
                    {
                        "type": "row",
                        "children": [
                            { "type": "text_input", "field_id": "composer", "placeholder": "Nhập tin nhắn Telegram…", "submit_action_id": "send_msg" },
                            { "type": "button", "label": "Gửi", "variant": "primary", "action_id": "send_msg" }
                        ]
                    }
                ]
            }
        })
    }
}

fn send(val: &Value) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{val}");
    let _ = out.flush();
}

fn main() {
    let stdin = io::stdin();
    let mut state = ChatState::new();

    for line in stdin.lock().lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "init" => {
                if let Some(id) = id {
                    send(&json!({ "jsonrpc": "2.0", "id": id, "result": { "ready": true } }));
                }
            }
            "ui.render" => {
                if let Some(id) = id {
                    send(&json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "tab_id": "tg-main", "tree": state.render_tree() }
                    }));
                }
            }
            "ui.event" => {
                let action_id = params.get("action_id").and_then(Value::as_str).unwrap_or("");
                let fields = params.get("fields").cloned().unwrap_or(Value::Null);
                let mut toast: Option<String> = None;

                if let Some(idx_s) = action_id.strip_prefix("select_chat:") {
                    if let Ok(idx) = idx_s.parse::<usize>() {
                        if idx < state.chats.len() {
                            state.selected_chat = idx;
                        }
                    }
                } else if action_id == "save_token" {
                    let tok = fields
                        .get("bot_token")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !tok.is_empty() {
                        state.bot_token = tok;
                        send(&json!({
                            "jsonrpc": "2.0",
                            "id": 9001,
                            "method": "host.storage.set",
                            "params": { "key": "bot_token", "value": state.bot_token }
                        }));
                        toast = Some("Đã lưu Telegram Bot Token vào storage.json riêng.".into());
                    }
                } else if action_id == "send_msg" {
                    let text = fields
                        .get("composer")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !text.is_empty() {
                        if let Some((_, msgs)) = state.chats.get_mut(state.selected_chat) {
                            msgs.push(format!("Bạn: {text}"));
                        }
                    }
                }

                if let Some(id) = id {
                    let mut res = json!({ "tab_id": "tg-main", "tree": state.render_tree() });
                    if let Some(t) = toast {
                        res["toast"] = json!(t);
                    }
                    send(&json!({ "jsonrpc": "2.0", "id": id, "result": res }));
                }
            }
            "command.invoke" => {
                if let Some(id) = id {
                    send(&json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "open_tab": "tg-main", "toast": "Đã mở tab Telegram" }
                    }));
                }
            }
            "shutdown" => break,
            _ => {}
        }
    }
}
