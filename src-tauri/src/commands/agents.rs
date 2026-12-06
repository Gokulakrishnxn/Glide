//! Live usage of an AI agent CLI (claude, codex, gemini) running in a tab.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use glide_core::agent_usage::{find_log, Agent, AgentHomes, AgentUsage, UsageReader};
use tauri::State;

use crate::state::AppState;

/// Usage for the `agent` a tab (`key`) started in `cwd` at `started_at_ms`;
/// `resumed` when it continues an earlier session. None until the agent has
/// written its session log.
#[tauri::command]
pub fn agent_usage(
    state: State<'_, AppState>,
    key: String,
    agent: Agent,
    cwd: String,
    started_at_ms: u64,
    resumed: bool,
) -> Result<Option<AgentUsage>, String> {
    let Some(homes) = AgentHomes::from_env() else { return Ok(None) };
    // A little slack: the log can be created just before the block starts.
    let since = UNIX_EPOCH + Duration::from_millis(started_at_ms.saturating_sub(5_000));

    let mut readers = state.agent_readers.lock().unwrap();
    // A different agent in the same tab starts over.
    if readers.get(&key).is_some_and(|(a, _)| *a != agent) {
        readers.remove(&key);
    }
    let current = readers.get(&key).map(|(_, r)| r.path().to_path_buf());
    let Some(path) = find_log(agent, &homes, &PathBuf::from(cwd), since, current.as_deref(), resumed) else {
        return Ok(None);
    };
    if current.as_deref() != Some(path.as_path()) {
        readers.insert(key.clone(), (agent, UsageReader::new(agent, path)));
    }
    let (_, reader) = readers.get_mut(&key).expect("inserted above");
    reader.poll().map(Some).map_err(|e| e.to_string())
}

/// Forget a tab's session log once its agent exits.
#[tauri::command]
pub fn agent_usage_release(state: State<'_, AppState>, key: String) {
    state.agent_readers.lock().unwrap().remove(&key);
}
