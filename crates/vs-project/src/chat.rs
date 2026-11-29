//! The project chat: the conversation in the app's chat box. Saved in the
//! project so the in-app assistant (Claude API) and Claude over MCP share
//! it: a message typed in the app with no API key waits for Claude Desktop
//! or Claude Code to pick it up with `get_chat` and answer with `post_chat`.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{io_err, read_json, write_atomic, write_json, ProjectError, Result};

pub const CHAT_FILE: &str = "chat.json";
/// Screenshots pasted into the chat, one file each.
pub const CHAT_IMAGES_DIR: &str = "chat_images";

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
    /// Screenshots attached to the message (file names in `chat_images`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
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
    pins: Vec<u32>,
    author: &str,
) -> Result<ChatMessage> {
    post_with_images(project, role, text, pins, Vec::new(), author)
}

/// Post a message with screenshots saved by [`save_image`].
pub fn post_with_images(
    project: &Path,
    role: Role,
    text: &str,
    mut pins: Vec<u32>,
    images: Vec<String>,
    author: &str,
) -> Result<ChatMessage> {
    for name in &images {
        image_path(project, name)?;
    }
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
        images,
        author: author.to_owned(),
        at: Utc::now(),
    };
    chat.messages.push(msg.clone());
    write_json(&project.join(CHAT_FILE), &chat)?;
    Ok(msg)
}

pub fn clear(project: &Path) -> Result<()> {
    // Pasted screenshots go with the conversation.
    let _ = std::fs::remove_dir_all(project.join(CHAT_IMAGES_DIR));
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

/// The image type from its first bytes: PNG, JPEG or WebP.
fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn image_path(project: &Path, name: &str) -> Result<std::path::PathBuf> {
    let ok = !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && matches!(name.rsplit('.').next(), Some("png" | "jpg" | "webp"));
    if !ok {
        return Err(ProjectError::InvalidName(format!(
            "bad chat image name `{name}`"
        )));
    }
    Ok(project.join(CHAT_IMAGES_DIR).join(name))
}

/// Save a pasted screenshot (PNG, JPEG or WebP) and return its file name.
pub fn save_image(project: &Path, bytes: &[u8]) -> Result<String> {
    let ext = image_ext(bytes)
        .ok_or_else(|| ProjectError::InvalidName("not a PNG, JPEG or WebP image".into()))?;
    let dir = project.join(CHAT_IMAGES_DIR);
    std::fs::create_dir_all(&dir).map_err(io_err(&dir))?;
    let name = format!("{}.{ext}", Uuid::new_v4().simple());
    write_atomic(&dir.join(&name), bytes)?;
    Ok(name)
}

/// A chat screenshot's bytes and media type.
pub fn read_image(project: &Path, name: &str) -> Result<(Vec<u8>, &'static str)> {
    let p = image_path(project, name)?;
    let bytes = std::fs::read(&p).map_err(io_err(&p))?;
    let mime = match image_ext(&bytes) {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    Ok((bytes, mime))
}

#[cfg(test)]
mod image_tests {
    use super::*;

    #[test]
    fn screenshots_are_saved_attached_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        let name = save_image(dir.path(), &png).unwrap();
        assert!(name.ends_with(".png"));
        let m = post_with_images(
            dir.path(),
            Role::User,
            "see this",
            vec![],
            vec![name.clone()],
            "user",
        )
        .unwrap();
        assert_eq!(load(dir.path()).messages[0].images, vec![name.clone()]);
        assert_eq!(m.images.len(), 1);
        let (bytes, mime) = read_image(dir.path(), &name).unwrap();
        assert_eq!((bytes, mime), (png, "image/png"));
        assert!(save_image(dir.path(), b"hello").is_err());
        assert!(read_image(dir.path(), "../chat.json").is_err());
        assert!(post_with_images(
            dir.path(),
            Role::User,
            "x",
            vec![],
            vec!["../x.png".into()],
            "user"
        )
        .is_err());
    }
}
