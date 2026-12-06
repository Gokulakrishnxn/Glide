//! Turns the token stream from [`crate::osc`] into block events.
//!
//! ```text
//!   (no marks yet) ── raw: every byte is Output { block_id: None }
//!   A ─ prompt ─ B ─ input echo ─ C ─ command output ─ D ─ A ...
//!   └──────── dropped ────────────┘ └─ Output{Some} ─┘
//! ```
//!
//! The UI draws its own prompt and already knows the command, so the shell's
//! prompt and the echo of the typed command are dropped.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::events::SessionEvent;
use crate::osc::{Mark, Token};
use crate::utf8::Utf8Decoder;

#[derive(Debug)]
enum State {
    /// No mark seen yet: raw terminal.
    Raw,
    /// Between A and C: prompt and typed input, dropped.
    Prompt,
    /// Between C and D.
    Running { id: u64, started: Instant },
    /// After D, before the next A. Normally empty.
    Idle,
}

#[derive(Debug)]
pub struct BlockTracker {
    state: State,
    next_id: u64,
    pending_command: Option<String>,
    cwd: Option<String>,
    git_branch: Option<String>,
    decoder: Utf8Decoder,
}

impl Default for BlockTracker {
    fn default() -> Self {
        Self {
            state: State::Raw,
            next_id: 1,
            pending_command: None,
            cwd: None,
            git_branch: None,
            decoder: Utf8Decoder::new(),
        }
    }
}

impl BlockTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record the command the UI is about to send, for the next block's header.
    pub fn expect_command(&mut self, command: impl Into<String>) {
        self.pending_command = Some(command.into());
    }

    pub fn feed(&mut self, tokens: Vec<Token>) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        for token in tokens {
            match token {
                Token::Text(bytes) => {
                    if let Some(block_id) = self.output_target() {
                        let data = self.decoder.decode(&bytes);
                        push_output(&mut events, block_id, data);
                    }
                }
                Token::Cwd(path) => self.cwd = Some(path.to_string_lossy().into_owned()),
                Token::Meta { key, value } => {
                    if key == "git" {
                        self.git_branch = Some(value).filter(|v| !v.is_empty());
                    }
                }
                Token::Mark(mark) => self.on_mark(mark, &mut events),
            }
        }
        events
    }

    /// Flush any held-back partial character (when the stream ends).
    pub fn finish(&mut self) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        self.flush_decoder(&mut events);
        events
    }

    /// Where text goes now: `Some(None)` raw, `Some(Some(id))` a block,
    /// `None` dropped.
    fn output_target(&self) -> Option<Option<u64>> {
        match self.state {
            State::Raw => Some(None),
            State::Running { id, .. } => Some(Some(id)),
            State::Prompt | State::Idle => None,
        }
    }

    fn flush_decoder(&mut self, events: &mut Vec<SessionEvent>) {
        let tail = self.decoder.finish();
        if let Some(block_id) = self.output_target() {
            push_output(events, block_id, tail);
        }
    }

    fn on_mark(&mut self, mark: Mark, events: &mut Vec<SessionEvent>) {
        // A partial character never spans a mark; flush it to where it belongs.
        self.flush_decoder(events);
        if matches!(self.state, State::Raw) {
            events.push(SessionEvent::IntegrationDetected);
        }
        match mark {
            Mark::PromptStart => {
                if let State::Running { id, started } = self.state {
                    // A prompt without D (e.g. the shell was interrupted).
                    events.push(finished(id, started, None));
                }
                self.state = State::Prompt;
                events.push(SessionEvent::PromptReady { cwd: self.cwd.clone(), git_branch: self.git_branch.clone() });
            }
            Mark::CommandStart => {
                if matches!(self.state, State::Raw | State::Idle) {
                    self.state = State::Prompt;
                }
            }
            Mark::CommandExecuted => {
                if let State::Running { id, started } = self.state {
                    events.push(finished(id, started, None));
                }
                let id = self.next_id;
                self.next_id += 1;
                self.state = State::Running { id, started: Instant::now() };
                events.push(SessionEvent::BlockStarted {
                    block_id: id,
                    command: self.pending_command.take().unwrap_or_default(),
                    cwd: self.cwd.clone(),
                    started_at: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
                });
            }
            Mark::CommandFinished(code) => {
                if let State::Running { id, started } = self.state {
                    events.push(finished(id, started, code));
                }
                self.state = State::Idle;
            }
        }
    }
}

fn finished(block_id: u64, started: Instant, exit_code: Option<i32>) -> SessionEvent {
    SessionEvent::BlockFinished { block_id, exit_code, duration_ms: started.elapsed().as_millis() as u64 }
}

fn push_output(events: &mut Vec<SessionEvent>, block_id: Option<u64>, data: String) {
    if data.is_empty() {
        return;
    }
    // Merge with the previous output event for the same target.
    if let Some(SessionEvent::Output { block_id: prev_id, data: prev }) = events.last_mut() {
        if *prev_id == block_id {
            prev.push_str(&data);
            return;
        }
    }
    events.push(SessionEvent::Output { block_id, data });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::OscParser;

    fn run(tracker: &mut BlockTracker, bytes: &[u8]) -> Vec<SessionEvent> {
        let mut p = OscParser::new();
        tracker.feed(p.feed(bytes))
    }

    fn out(block_id: Option<u64>, data: &str) -> SessionEvent {
        SessionEvent::Output { block_id, data: data.into() }
    }

    #[test]
    fn raw_without_marks() {
        let mut t = BlockTracker::new();
        assert_eq!(run(&mut t, b"$ hello"), vec![out(None, "$ hello")]);
    }

    #[test]
    fn full_cycle() {
        let mut t = BlockTracker::new();
        let ev = run(
            &mut t,
            b"motd\r\n\x1b]7;file://h/home/me\x07\x1b]6973;git=main\x07\x1b]133;A\x07me$ \x1b]133;B\x07",
        );
        assert_eq!(
            ev,
            vec![
                out(None, "motd\r\n"),
                SessionEvent::IntegrationDetected,
                SessionEvent::PromptReady { cwd: Some("/home/me".into()), git_branch: Some("main".into()) },
            ]
        );

        t.expect_command("ls");
        let ev = run(&mut t, b"ls\r\n\x1b]133;C\x07a  b\r\n\x1b]133;D;2\x07\x1b]133;A\x07me$ ");
        assert_eq!(ev.len(), 4, "{ev:?}");
        assert!(matches!(&ev[0], SessionEvent::BlockStarted { block_id: 1, command, cwd: Some(c), .. }
            if command == "ls" && c == "/home/me"));
        assert_eq!(ev[1], out(Some(1), "a  b\r\n"));
        assert!(matches!(ev[2], SessionEvent::BlockFinished { block_id: 1, exit_code: Some(2), .. }));
        assert!(matches!(ev[3], SessionEvent::PromptReady { .. }));
    }

    #[test]
    fn split_character_flushed_at_mark() {
        let mut t = BlockTracker::new();
        run(&mut t, b"\x1b]133;A\x07");
        run(&mut t, b"\x1b]133;C\x07");
        let mut p = OscParser::new();
        let ev = t.feed(p.feed(&[0xC3]));
        assert!(ev.is_empty());
        let ev = t.feed(p.feed(&[0xA9, b'\n']));
        assert_eq!(ev, vec![out(Some(1), "é\n")]);
    }

    #[test]
    fn empty_branch_clears() {
        let mut t = BlockTracker::new();
        run(&mut t, b"\x1b]6973;git=main\x07\x1b]6973;git=\x07");
        let ev = run(&mut t, b"\x1b]133;A\x07");
        assert_eq!(ev[1], SessionEvent::PromptReady { cwd: None, git_branch: None });
    }
}
