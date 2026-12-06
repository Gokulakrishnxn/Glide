//! Codex keeps one rollout per session in
//! `~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`. The first line
//! (`session_meta`) names the working directory; `turn_context` lines name the
//! model; `event_msg` lines of type `token_count` carry the token totals, the
//! latest request's usage, the context window and the plan's rate limits.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use super::claude::session_id;
use super::jsonl::Tail;
use super::{files_with_ext, AgentUsage, PlanLimit};

/// Day folders to look through, newest first: a session started just before
/// midnight writes under the previous day.
const DAYS_TO_SCAN: usize = 2;

/// Rollouts for `cwd` written to since `since`, from the newest day folders.
pub fn candidates(codex_home: &Path, cwd: &Path, since: SystemTime) -> Vec<PathBuf> {
    let mut days = Vec::new();
    for year in newest_subdirs(&codex_home.join("sessions"), usize::MAX) {
        for month in newest_subdirs(&year, usize::MAX) {
            days.extend(newest_subdirs(&month, usize::MAX));
        }
    }
    days.sort();
    days.reverse();
    days.truncate(DAYS_TO_SCAN);
    days.iter()
        .flat_map(|d| files_with_ext(d, "jsonl"))
        .filter(|p| {
            std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t >= since)
        })
        .filter(|p| rollout_cwd(p).as_deref() == Some(cwd))
        .collect()
}

fn newest_subdirs(dir: &Path, n: usize) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort();
    dirs.reverse();
    dirs.truncate(n);
    dirs
}

/// The working directory in a rollout's `session_meta` line.
fn rollout_cwd(path: &Path) -> Option<PathBuf> {
    let file = std::fs::File::open(path).ok()?;
    let mut first = String::new();
    BufReader::new(file).read_line(&mut first).ok()?;
    let line: Line = serde_json::from_str(&first).ok()?;
    (line.kind.as_deref() == Some("session_meta")).then_some(())?;
    line.payload?.cwd.map(PathBuf::from)
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    payload: Option<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    cwd: Option<String>,
    model: Option<String>,
    info: Option<Info>,
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<Tokens>,
    last_token_usage: Option<Tokens>,
    model_context_window: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct Tokens {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
    #[serde(default)]
    cache_write_input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    total_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct RateLimits {
    primary: Option<Limit>,
    secondary: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    used_percent: f64,
    window_minutes: Option<u64>,
    resets_at: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Reader {
    tail: Option<Tail>,
    session_id: Option<String>,
    model: Option<String>,
    total: Tokens,
    last: Tokens,
    window: u64,
    limits: Vec<PlanLimit>,
}

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        Self { tail: Some(Tail::new(path)), ..Default::default() }
    }

    pub fn path(&self) -> &Path {
        self.tail.as_ref().expect("set in new").path()
    }

    pub fn poll(&mut self) -> std::io::Result<AgentUsage> {
        let chunk = self.tail.as_mut().expect("set in new").read()?;
        if chunk.restarted {
            let tail = self.tail.take();
            *self = Self { tail, ..Default::default() };
        }
        for line in chunk.lines {
            self.feed_line(&line);
        }
        Ok(self.usage())
    }

    fn feed_line(&mut self, line: &[u8]) {
        let Ok(line) = serde_json::from_slice::<Line>(line) else { return };
        let Some(p) = line.payload else { return };
        match (line.kind.as_deref(), p.kind.as_deref()) {
            (Some("session_meta"), _) => self.session_id = p.id,
            (Some("turn_context"), _) => {
                if p.model.is_some() {
                    self.model = p.model;
                }
            }
            (Some("event_msg"), Some("token_count")) => {
                if let Some(info) = p.info {
                    if let Some(t) = info.total_token_usage {
                        self.total = t;
                    }
                    if let Some(t) = info.last_token_usage {
                        self.last = t;
                    }
                    if let Some(w) = info.model_context_window {
                        self.window = w;
                    }
                }
                if let Some(rl) = p.rate_limits {
                    self.limits = [rl.primary, rl.secondary]
                        .into_iter()
                        .flatten()
                        .filter_map(|l| {
                            Some(PlanLimit { window_minutes: l.window_minutes?, used_percent: l.used_percent, resets_at: l.resets_at })
                        })
                        .collect();
                }
            }
            _ => {}
        }
    }

    fn usage(&self) -> AgentUsage {
        // Codex counts cached input inside input_tokens.
        let last = self.last;
        AgentUsage {
            session_id: self.session_id.clone().unwrap_or_else(|| session_id(self.path())),
            model: self.model.clone(),
            context_tokens: last.total_tokens.unwrap_or(last.input_tokens + last.output_tokens),
            context_window: self.window,
            input_tokens: self.total.input_tokens.saturating_sub(self.total.cached_input_tokens),
            output_tokens: self.total.output_tokens,
            cache_read_tokens: self.total.cached_input_tokens,
            cache_write_tokens: self.total.cache_write_input_tokens,
            limits: self.limits.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_usage::test_util::temp_dir;
    use std::time::Duration;

    // Trimmed from a real rollout.
    const META: &str = r#"{"timestamp":"2026-11-18T19:33:01.486Z","type":"session_meta","payload":{"session_id":"01a1","id":"01a1","cwd":"/work/site","originator":"codex_cli_rs"}}"#;
    const TURN: &str = r#"{"type":"turn_context","payload":{"turn_id":"t1","cwd":"/work/site","model":"gpt-6-astra","effort":"medium"}}"#;
    const NO_INFO: &str = r#"{"type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":null}}"#;
    const COUNT: &str = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1024429,"cached_input_tokens":933376,"cache_write_input_tokens":0,"output_tokens":2866,"reasoning_output_tokens":1195,"total_tokens":1027295},"last_token_usage":{"input_tokens":74790,"cached_input_tokens":73344,"cache_write_input_tokens":0,"output_tokens":65,"reasoning_output_tokens":0,"total_tokens":74855},"last_usage_includes_reasoning":true,"model_context_window":258400},"rate_limits":{"limit_id":"codex","primary":{"used_percent":60.0,"window_minutes":300,"resets_at":1795048250},"secondary":{"used_percent":9.0,"window_minutes":10080,"resets_at":1795635050},"plan_type":"plus"}}}"#;

    #[test]
    fn reads_context_totals_and_plan_limits() {
        let dir = temp_dir("codex-read");
        let path = dir.join("rollout.jsonl");
        std::fs::write(&path, [META, TURN, NO_INFO, COUNT].join("\n") + "\n").unwrap();
        let u = Reader::new(path).poll().unwrap();
        assert_eq!(u.session_id, "01a1");
        assert_eq!(u.model.as_deref(), Some("gpt-6-astra"));
        assert_eq!(u.context_tokens, 74_855);
        assert_eq!(u.context_window, 258_400);
        assert_eq!(u.input_tokens, 1_024_429 - 933_376);
        assert_eq!(u.cache_read_tokens, 933_376);
        assert_eq!(u.output_tokens, 2_866);
        assert_eq!(
            u.limits,
            vec![
                PlanLimit { window_minutes: 300, used_percent: 60.0, resets_at: Some(1_795_048_250) },
                PlanLimit { window_minutes: 10_080, used_percent: 9.0, resets_at: Some(1_795_635_050) },
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finds_rollouts_for_the_directory_in_the_newest_day_folders() {
        let home = temp_dir("codex-find");
        let old_day = home.join("sessions/2026/11/18");
        let day = home.join("sessions/2026/12/07");
        std::fs::create_dir_all(&old_day).unwrap();
        std::fs::create_dir_all(&day).unwrap();
        let since = SystemTime::now() - Duration::from_secs(1);
        let mine = day.join("rollout-a.jsonl");
        std::fs::write(&mine, format!("{META}\n")).unwrap();
        std::fs::write(day.join("rollout-b.jsonl"), META.replace("/work/site", "/elsewhere") + "\n").unwrap();
        std::fs::write(old_day.join("rollout-c.jsonl"), format!("{META}\n")).unwrap();
        std::fs::create_dir_all(home.join("sessions/2026/12/06")).unwrap();
        // Only the two newest day folders (12/07 and 12/06) are read.
        assert_eq!(candidates(&home, Path::new("/work/site"), since), vec![mine]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}

