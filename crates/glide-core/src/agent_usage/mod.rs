//! Live usage of an AI coding agent running in a tab (Claude Code, Codex,
//! Gemini CLI), read from the session log each one keeps on disk.
//!
//! Each agent has a module that finds its log for a working directory and
//! reads it into an [`AgentUsage`]. Logs are followed incrementally where they
//! are append-only.

mod claude;
mod codex;
mod gemini;
mod jsonl;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUsage {
    pub session_id: String,
    pub model: Option<String>,
    /// Tokens of context the latest request used.
    pub context_tokens: u64,
    pub context_window: u64,
    /// Session totals. `input_tokens` excludes cache reads and writes.
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    /// Plan limits, where the agent records them (Codex does).
    pub limits: Vec<PlanLimit>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanLimit {
    /// Length of the window in minutes (300 = 5 hours, 10080 = a week).
    pub window_minutes: u64,
    pub used_percent: f64,
    /// Unix seconds.
    pub resets_at: Option<u64>,
}

/// Where the agents keep their data. Each defaults under the user's home.
#[derive(Debug, Clone)]
pub struct AgentHomes {
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub gemini: PathBuf,
}

impl AgentHomes {
    /// From `$HOME`, honouring `CLAUDE_CONFIG_DIR` and `CODEX_HOME`.
    pub fn from_env() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
        Some(Self {
            claude: var("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")),
            codex: var("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            gemini: home.join(".gemini"),
        })
    }
}

/// Follows one agent session's log.
#[derive(Debug)]
pub enum UsageReader {
    Claude(claude::Reader),
    Codex(codex::Reader),
    Gemini(gemini::Reader),
}

impl UsageReader {
    pub fn new(agent: Agent, path: PathBuf) -> Self {
        match agent {
            Agent::Claude => Self::Claude(claude::Reader::new(path)),
            Agent::Codex => Self::Codex(codex::Reader::new(path)),
            Agent::Gemini => Self::Gemini(gemini::Reader::new(path)),
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Claude(r) => r.path(),
            Self::Codex(r) => r.path(),
            Self::Gemini(r) => r.path(),
        }
    }

    /// Reads what changed since the last call and returns the usage so far.
    pub fn poll(&mut self) -> std::io::Result<AgentUsage> {
        match self {
            Self::Claude(r) => r.poll(),
            Self::Codex(r) => r.poll(),
            Self::Gemini(r) => r.poll(),
        }
    }
}

/// The log of the `agent` session started in `cwd` at `since`, given the one a
/// tab already follows (`current`). See [`pick`].
pub fn find_log(
    agent: Agent,
    homes: &AgentHomes,
    cwd: &Path,
    since: SystemTime,
    current: Option<&Path>,
    resumed: bool,
) -> Option<PathBuf> {
    let candidates = match agent {
        Agent::Claude => claude::candidates(&homes.claude, cwd),
        Agent::Codex => codex::candidates(&homes.codex, cwd, since),
        Agent::Gemini => gemini::candidates(&homes.gemini, cwd),
    };
    pick(candidates, since, current, resumed)
}

/// Which of an agent's session logs for one directory belongs to a session
/// started at `since`.
///
/// Other sessions may write logs for the same directory, so a tab keeps the
/// log it follows (`current`) and only moves to one created after `since` (the
/// agent started a new session, as Claude's `/clear` does). With none followed
/// yet it takes a log created since then. Only a `resumed` session, which
/// appends to an older log, falls back to the one written to most recently.
pub fn pick(candidates: Vec<PathBuf>, since: SystemTime, current: Option<&Path>, resumed: bool) -> Option<PathBuf> {
    let files: Vec<(SystemTime, SystemTime, PathBuf)> = candidates
        .into_iter()
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?;
            let modified = m.modified().ok()?;
            let created = m.created().unwrap_or(modified);
            Some((created, modified, p))
        })
        .filter(|(_, modified, _)| *modified >= since)
        .collect();
    let newest_created = files
        .iter()
        .filter(|(created, _, _)| *created >= since)
        .max_by_key(|(created, _, _)| *created);
    match (current, newest_created) {
        (Some(cur), Some((_, _, p))) if p == cur => Some(cur.to_path_buf()),
        (Some(cur), Some((created, _, p))) => {
            let cur_created = std::fs::metadata(cur).and_then(|m| m.created()).ok();
            if cur_created.is_some_and(|c| c >= *created) { Some(cur.to_path_buf()) } else { Some(p.clone()) }
        }
        (Some(cur), None) => Some(cur.to_path_buf()),
        (None, Some((_, _, p))) => Some(p.clone()),
        (None, None) if resumed => files.into_iter().max_by_key(|(_, m, _)| *m).map(|(_, _, p)| p),
        (None, None) => None,
    }
}

/// Files in `dir` with the extension `ext`.
fn files_with_ext(dir: &Path, ext: &str) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == ext))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod test_util {
    use std::path::PathBuf;

    /// A fresh, empty directory for one test.
    pub fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("glide-usage-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_new_session_ignores_older_logs_for_the_same_folder() {
        let dir = test_util::temp_dir("pick");
        let other = dir.join("other.jsonl");
        std::fs::write(&other, "{}\n").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let since = SystemTime::now();
        std::thread::sleep(Duration::from_millis(20));
        // Another session keeps writing after this one started.
        std::fs::write(&other, "{}\n{}\n").unwrap();
        let all = || files_with_ext(&dir, "jsonl");
        assert_eq!(pick(all(), since, None, false), None);
        assert_eq!(pick(all(), since, None, true), Some(other.clone()));

        let mine = dir.join("mine.jsonl");
        std::fs::write(&mine, "{}\n").unwrap();
        assert_eq!(pick(all(), since, None, false), Some(mine.clone()));
        std::fs::write(&other, "{}\n{}\n{}\n").unwrap();
        assert_eq!(pick(all(), since, Some(&mine), false), Some(mine));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
