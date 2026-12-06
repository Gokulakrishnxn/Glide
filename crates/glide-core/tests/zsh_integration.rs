//! End-to-end: a real zsh in a PTY with Glide's integration emits block events.
//! Skipped when zsh is not installed.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use glide_core::blocks::BlockTracker;
use glide_core::osc::OscParser;
use glide_core::pty::{PtyConfig, PtySession};
use glide_core::{shell, SessionEvent};

const ZSH: &str = "/bin/zsh";

fn wait_for(rx: &mpsc::Receiver<SessionEvent>, seen: &mut Vec<SessionEvent>, pred: impl Fn(&SessionEvent) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(e) = rx.recv_timeout(Duration::from_millis(100)) {
            let hit = pred(&e);
            seen.push(e);
            if hit {
                return;
            }
        }
    }
    panic!("timed out; events so far: {seen:#?}");
}

#[test]
fn zsh_emits_blocks() {
    if !std::path::Path::new(ZSH).exists() {
        return;
    }
    // An empty HOME so the user's own config cannot affect the test.
    let home = std::env::temp_dir().join(format!("glide-test-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".zshrc"), "PS1='test%# '\n").unwrap();

    let mut config = PtyConfig { program: Some(ZSH.into()), ..Default::default() };
    config.env.push(("HOME".into(), home.to_string_lossy().into_owned()));
    assert!(shell::install(&mut config).unwrap());

    let (tx, rx) = mpsc::channel();
    let tracker = std::sync::Arc::new(std::sync::Mutex::new(BlockTracker::new()));
    let t = tracker.clone();
    let mut parser = OscParser::new();
    let session = PtySession::spawn(
        config,
        move |bytes| {
            for e in t.lock().unwrap().feed(parser.feed(bytes)) {
                let _ = tx.send(e);
            }
        },
        |_| {},
    )
    .unwrap();

    let mut seen = Vec::new();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::PromptReady { .. }));
    assert!(seen.contains(&SessionEvent::IntegrationDetected));

    tracker.lock().unwrap().expect_command("echo hi; false");
    session.write(b"\x1b[200~echo hi; false\x1b[201~\r").unwrap();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::BlockFinished { .. }));

    let started = seen.iter().find_map(|e| match e {
        SessionEvent::BlockStarted { block_id, command, .. } => Some((*block_id, command.clone())),
        _ => None,
    });
    assert_eq!(started, Some((1, "echo hi; false".to_string())));
    let output: String = seen
        .iter()
        .filter_map(|e| match e {
            SessionEvent::Output { block_id: Some(1), data } => Some(data.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(output.trim(), "hi", "the prompt and the echoed command must not leak into the block");
    assert!(seen.iter().any(|e| matches!(e, SessionEvent::BlockFinished { block_id: 1, exit_code: Some(1), .. })));

    // cd updates the cwd reported with the next prompt.
    session.write(b"cd /tmp\r").unwrap();
    wait_for(&rx, &mut seen, |e| {
        matches!(e, SessionEvent::PromptReady { cwd: Some(c), .. } if c.ends_with("/tmp"))
    });

    // A multi-line command, sent as one bracketed paste, is one block.
    seen.clear();
    tracker.lock().unwrap().expect_command("echo one\necho two");
    session.write(b"\x1b[200~echo one\necho two\x1b[201~\r").unwrap();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::BlockFinished { .. }));
    let started: Vec<_> = seen.iter().filter(|e| matches!(e, SessionEvent::BlockStarted { .. })).collect();
    assert_eq!(started.len(), 1, "{seen:#?}");
    let output: String = seen
        .iter()
        .filter_map(|e| match e {
            SessionEvent::Output { block_id: Some(_), data } => Some(data.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(output.replace("\r\n", "\n").trim(), "one\ntwo");

    // Ctrl+C interrupts a running command: the block finishes with 130.
    seen.clear();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::PromptReady { .. }));
    session.write(b"\x1b[200~sleep 30\x1b[201~\r").unwrap();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::BlockStarted { .. }));
    std::thread::sleep(Duration::from_millis(200));
    session.write(b"\x03").unwrap();
    wait_for(&rx, &mut seen, |e| matches!(e, SessionEvent::BlockFinished { exit_code: Some(130), .. }));

    session.kill();
    let _ = std::fs::remove_dir_all(&home);
}
