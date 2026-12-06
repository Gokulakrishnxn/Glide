//! Gemini CLI saves each chat as one JSON file in
//! `~/.gemini/tmp/<project>/chats/session-*.json`, where `<project>` is the
//! short name `~/.gemini/projects.json` gives the working directory. Each
//! `gemini` message records the `model` and the `tokens` of its request.
//! The file is rewritten as the chat grows, so it is read whole when it changes.
//!
//! Written from Gemini CLI's chat-recording format; not yet checked against a
//! live session here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use super::claude::session_id;
use super::{files_with_ext, AgentUsage};

/// Gemini 2.x and later models take a million-token context.
const WINDOW: u64 = 1_048_576;

pub fn candidates(gemini_home: &Path, cwd: &Path) -> Vec<PathBuf> {
    let Some(project) = project_name(gemini_home, cwd) else { return Vec::new() };
    files_with_ext(&gemini_home.join("tmp").join(project).join("chats"), "json")
}

#[derive(Deserialize)]
struct Projects {
    projects: HashMap<String, String>,
}

fn project_name(gemini_home: &Path, cwd: &Path) -> Option<String> {
    let text = std::fs::read_to_string(gemini_home.join("projects.json")).ok()?;
    let projects: Projects = serde_json::from_str(&text).ok()?;
    projects.projects.get(cwd.to_str()?).cloned()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    session_id: Option<String>,
    #[serde(default)]
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(rename = "type")]
    kind: Option<String>,
    model: Option<String>,
    tokens: Option<Tokens>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct Tokens {
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    cached: u64,
    #[serde(default)]
    thoughts: u64,
    total: Option<u64>,
}

#[derive(Debug)]
pub struct Reader {
    path: PathBuf,
    seen: Option<(SystemTime, u64)>,
    usage: AgentUsage,
}

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        let usage = AgentUsage { session_id: session_id(&path), context_window: WINDOW, ..Default::default() };
        Self { path, seen: None, usage }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn poll(&mut self) -> std::io::Result<AgentUsage> {
        let meta = std::fs::metadata(&self.path)?;
        let stamp = (meta.modified()?, meta.len());
        if self.seen != Some(stamp) {
            let text = std::fs::read(&self.path)?;
            // A half-written file fails to parse: keep the last reading.
            if let Ok(chat) = serde_json::from_slice::<Chat>(&text) {
                self.usage = summarise(&chat, &self.path);
                self.seen = Some(stamp);
            }
        }
        Ok(self.usage.clone())
    }
}

fn summarise(chat: &Chat, path: &Path) -> AgentUsage {
    let mut u = AgentUsage {
        session_id: chat.session_id.clone().unwrap_or_else(|| session_id(path)),
        context_window: WINDOW,
        ..Default::default()
    };
    for m in chat.messages.iter().filter(|m| m.kind.as_deref() == Some("gemini")) {
        if m.model.is_some() {
            u.model = m.model.clone();
        }
        let Some(t) = m.tokens else { continue };
        // Gemini counts cached input inside `input`.
        u.input_tokens += t.input.saturating_sub(t.cached);
        u.cache_read_tokens += t.cached;
        u.output_tokens += t.output + t.thoughts;
        u.context_tokens = t.total.unwrap_or(t.input + t.output + t.thoughts);
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_usage::test_util::temp_dir;

    #[test]
    fn finds_chats_through_projects_json_and_sums_them() {
        let home = temp_dir("gemini");
        std::fs::write(home.join("projects.json"), r#"{"projects":{"/work/site":"site"}}"#).unwrap();
        let chats = home.join("tmp/site/chats");
        std::fs::create_dir_all(&chats).unwrap();
        let path = chats.join("session-1.json");
        std::fs::write(
            &path,
            r#"{"sessionId":"g1","messages":[
                {"type":"user","content":"hi"},
                {"type":"gemini","model":"gemini-3-pro","tokens":{"input":9000,"output":40,"cached":8000,"thoughts":10,"total":9050}},
                {"type":"user","content":"more"},
                {"type":"gemini","model":"gemini-3-pro","tokens":{"input":12000,"output":60,"cached":9000,"thoughts":0,"total":12060}}
            ]}"#,
        )
        .unwrap();

        assert_eq!(candidates(&home, Path::new("/work/site")), vec![path.clone()]);
        assert!(candidates(&home, Path::new("/other")).is_empty());

        let u = Reader::new(path).poll().unwrap();
        assert_eq!(u.session_id, "g1");
        assert_eq!(u.model.as_deref(), Some("gemini-3-pro"));
        assert_eq!(u.context_tokens, 12_060);
        assert_eq!(u.context_window, WINDOW);
        assert_eq!(u.input_tokens, 1_000 + 3_000);
        assert_eq!(u.cache_read_tokens, 17_000);
        assert_eq!(u.output_tokens, 110);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
