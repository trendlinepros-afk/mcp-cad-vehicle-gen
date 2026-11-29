//! The project chat: the conversation in the app's chat box. Saved in the
//! project so the in-app assistant (Claude API) and Claude over MCP share
//! it: a message typed in the app with no API key waits for Claude Desktop
//! or Claude Code to pick it up with `get_chat` and answer with `post_chat`.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{read_json, write_json, Result};

pub const CHAT_FILE: &str = "chat.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: Role,
    pub text: String,
    /// Pin numbers the message refers to (attached in the app, or written
    /// as #3 in the text).
    #[serde(default)]
    pub pins: Vec<u32>,
    /// "user", "claude (chat)", "claude (mcp)".
    pub author: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Chat {
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
}

impl Chat {
    /// User messages after the last assistant reply: what's still waiting.
    pub fn unanswered(&self) -> &[ChatMessage] {
        let start = self
            .messages
            .iter()
            .rposition(|m| m.role == Role::Assistant)
            .map(|i| i + 1)
            .unwrap_or(0);
        &self.messages[start..]
    }
}

pub fn load(project: &Path) -> Chat {
    read_json(&project.join(CHAT_FILE)).unwrap_or_default()
}

/// Pin numbers written as `#3` or `pin 3` in the text.
pub fn pins_in(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let low = text.to_lowercase();
    let bytes = low.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let after = if bytes[i] == b'#' {
            Some(i + 1)
        } else if low[i..].starts_with("pin ") {
            Some(i + 4)
        } else {
            None
        };
        if let Some(mut j) = after {
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if let Ok(n) = low[start..j].parse::<u32>() {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

pub fn post(
    project: &Path,
    role: Role,
    text: &str,
    mut pins: Vec<u32>,
    author: &str,
) -> Result<ChatMessage> {
    let mut chat = load(project);
    for n in pins_in(text) {
        if !pins.contains(&n) {
            pins.push(n);
        }
    }
    let msg = ChatMessage {
        id: Uuid::new_v4().to_string(),
        role,
        text: text.trim().to_owned(),
        pins,
        author: author.to_owned(),
        at: Utc::now(),
    };
    chat.messages.push(msg.clone());
    write_json(&project.join(CHAT_FILE), &chat)?;
    Ok(msg)
}

pub fn clear(project: &Path) -> Result<()> {
    write_json(&project.join(CHAT_FILE), &Chat::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_pin_references() {
        assert_eq!(pins_in("fix #3 and pin 12, also #3"), vec![3, 12]);
        assert!(pins_in("no pins # here").is_empty());
    }

    #[test]
    fn tracks_unanswered_messages() {
        let dir = std::env::temp_dir().join(format!("vs-chat-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        post(&dir, Role::User, "hello", vec![], "user").unwrap();
        post(&dir, Role::Assistant, "hi", vec![], "claude (chat)").unwrap();
        let m = post(&dir, Role::User, "move #2 up", vec![1], "user").unwrap();
        assert_eq!(m.pins, vec![1, 2]);
        let chat = load(&dir);
        assert_eq!(chat.unanswered().len(), 1);
        assert_eq!(chat.unanswered()[0].text, "move #2 up");
        let _ = std::fs::remove_dir_all(dir);
    }
}
