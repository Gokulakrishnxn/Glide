//! Claude Code keeps one transcript per session in
//! `~/.claude/projects/<escaped cwd>/<session id>.jsonl`. Every assistant line
//! carries the API `usage` of its request: the context in use is what the
//! latest main-thread request sent (input plus cache reads and writes).
//! Claude Code does not record plan limits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::jsonl::Tail;
use super::{files_with_ext, AgentUsage};

const DEFAULT_WINDOW: u64 = 200_000;
const LARGE_WINDOW: u64 = 1_000_000;

/// The folder Claude Code keeps a directory's transcripts in: the path with
/// every character other than a letter or digit replaced by `-`.
pub fn project_dir(claude_home: &Path, cwd: &Path) -> PathBuf {
    let escaped: String = cwd
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    claude_home.join("projects").join(escaped)
}

pub fn candidates(claude_home: &Path, cwd: &Path) -> Vec<PathBuf> {
    files_with_ext(&project_dir(claude_home, cwd), "jsonl")
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "isSidechain", default)]
    is_sidechain: bool,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Usage>,
}

#[derive(Debug)]
pub struct Reader {
    tail: Tail,
    /// Usage per API message id; streaming may write a message more than once.
    by_message: HashMap<String, Usage>,
    last: Option<Usage>,
    model: Option<String>,
}

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        Self { tail: Tail::new(path), by_message: HashMap::new(), last: None, model: None }
    }

    pub fn path(&self) -> &Path {
        self.tail.path()
    }

    pub fn poll(&mut self) -> std::io::Result<AgentUsage> {
        let chunk = self.tail.read()?;
        if chunk.restarted {
            self.by_message.clear();
            self.last = None;
            self.model = None;
        }
        for line in chunk.lines {
            self.feed_line(&line);
        }
        Ok(self.usage())
    }

    fn feed_line(&mut self, line: &[u8]) {
        let Ok(line) = serde_json::from_slice::<Line>(line) else { return };
        if line.kind.as_deref() != Some("assistant") || line.is_sidechain {
            return;
        }
        let Some(msg) = line.message else { return };
        let Some(usage) = msg.usage else { return };
        if let Some(id) = msg.id {
            self.by_message.insert(id, usage);
        }
        self.last = Some(usage);
        // Synthetic messages carry a placeholder model like "<synthetic>".
        if msg.model.as_deref().is_some_and(|m| !m.starts_with('<')) {
            self.model = msg.model;
        }
    }

    fn usage(&self) -> AgentUsage {
        let last = self.last.unwrap_or_default();
        let mut u = AgentUsage {
            session_id: session_id(self.path()),
            model: self.model.clone(),
            context_tokens: last.input_tokens + last.cache_read_input_tokens + last.cache_creation_input_tokens,
            ..Default::default()
        };
        for m in self.by_message.values() {
            u.input_tokens += m.input_tokens;
            u.output_tokens += m.output_tokens;
            u.cache_read_tokens += m.cache_read_input_tokens;
            u.cache_write_tokens += m.cache_creation_input_tokens;
        }
        let large = self.model.as_deref().is_some_and(|m| m.contains("[1m]"));
        u.context_window = if large || u.context_tokens > DEFAULT_WINDOW { LARGE_WINDOW } else { DEFAULT_WINDOW };
        u
    }
}

pub(super) fn session_id(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_usage::test_util::temp_dir;
    use std::fs::File;
    use std::io::Write;

    fn assistant(id: &str, input: u64, read: u64, write: u64, out: u64, sidechain: bool) -> String {
        format!(
            r#"{{"type":"assistant","isSidechain":{sidechain},"message":{{"id":"{id}","model":"claude-opus-5-5","usage":{{"input_tokens":{input},"cache_read_input_tokens":{read},"cache_creation_input_tokens":{write},"output_tokens":{out}}}}}}}"#
        )
    }

    #[test]
    fn context_is_the_latest_main_request_and_totals_count_each_message_once() {
        let dir = temp_dir("claude-basic");
        let path = dir.join("abc.jsonl");
        let mut f = File::create(&path).unwrap();
        writeln!(f, r#"{{"type":"user","message":{{"role":"user"}}}}"#).unwrap();
        writeln!(f, "{}", assistant("m1", 2, 10_000, 5_000, 100, false)).unwrap();
        // The same message written twice while streaming.
        writeln!(f, "{}", assistant("m1", 2, 10_000, 5_000, 100, false)).unwrap();
        writeln!(f, "{}", assistant("m2", 3, 15_000, 1_000, 50, false)).unwrap();
        // A subagent request does not change the main context.
        writeln!(f, "{}", assistant("s1", 1, 90_000, 0, 10, true)).unwrap();
        drop(f);

        let u = Reader::new(path).poll().unwrap();
        assert_eq!(u.session_id, "abc");
        assert_eq!(u.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(u.context_tokens, 16_003);
        assert_eq!(u.context_window, 200_000);
        assert_eq!(u.output_tokens, 150);
        assert_eq!(u.cache_read_tokens, 25_000);
        assert!(u.limits.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_only_what_was_appended_and_waits_for_whole_lines() {
        let dir = temp_dir("claude-append");
        let path = dir.join("abc.jsonl");
        std::fs::write(&path, assistant("m1", 0, 1_000, 0, 1, false) + "\n").unwrap();
        let mut r = Reader::new(path.clone());
        assert_eq!(r.poll().unwrap().context_tokens, 1_000);

        let line = assistant("m2", 0, 250_000, 0, 1, false);
        let (a, b) = line.split_at(40);
        File::options().append(true).open(&path).unwrap().write_all(a.as_bytes()).unwrap();
        assert_eq!(r.poll().unwrap().context_tokens, 1_000);
        File::options().append(true).open(&path).unwrap().write_all(format!("{b}\n").as_bytes()).unwrap();
        let u = r.poll().unwrap();
        assert_eq!(u.context_tokens, 250_000);
        assert_eq!(u.context_window, 1_000_000);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn escapes_the_project_folder_like_claude_code() {
        let dir = project_dir(Path::new("/h/.claude"), Path::new("/Users/me/my.app_x"));
        assert_eq!(dir, PathBuf::from("/h/.claude/projects/-Users-me-my-app-x"));
    }
}
