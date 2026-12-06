//! PTY sessions: spawn a shell in a pseudo-terminal and stream its output.
//!
//! Built on `portable-pty`, which wraps openpty on Unix and ConPTY on Windows.
//! Its reads are blocking, so every session owns one reader thread. A terminal
//! has a handful of sessions, so a thread each is cheaper and simpler than an
//! async reactor.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

/// Size of each read from the PTY. Big enough to swallow bursts such as `cat`
/// on a large file in a few reads, small enough to stay responsive.
const READ_CHUNK: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    #[error("failed to open pty: {0}")]
    Open(String),
    #[error("failed to spawn shell `{0}`: {1}")]
    Spawn(String, String),
    #[error("pty io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("pty error: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, PtyError>;

/// What to start inside the PTY.
#[derive(Debug, Clone)]
pub struct PtyConfig {
    /// Program to run. `None` means the user's login shell (see [`default_shell`]).
    pub program: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Extra environment variables, applied on top of the inherited environment.
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

impl Default for PtyConfig {
    fn default() -> Self {
        Self { program: None, args: Vec::new(), cwd: None, env: Vec::new(), cols: 80, rows: 24 }
    }
}

/// The user's shell: `$SHELL` on Unix, `%COMSPEC%`/PowerShell on Windows.
pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        std::env::var("COMSPEC").unwrap_or_else(|_| "powershell.exe".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| if cfg!(target_os = "macos") { "/bin/zsh".into() } else { "/bin/bash".into() })
    }
}

/// A running program attached to a PTY.
///
/// Dropping the session kills the child process.
pub struct PtySession {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    pid: Option<u32>,
    reader: Mutex<Option<JoinHandle<()>>>,
}

impl PtySession {
    /// Spawn `config` in a new PTY.
    ///
    /// `on_output` runs on the reader thread for every chunk read. `on_exit`
    /// runs once, after the output is drained, with the exit code if known.
    pub fn spawn<O, E>(config: PtyConfig, mut on_output: O, on_exit: E) -> Result<Arc<Self>>
    where
        O: FnMut(&[u8]) + Send + 'static,
        E: FnOnce(Option<u32>) + Send + 'static,
    {
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize { rows: config.rows, cols: config.cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| PtyError::Open(e.to_string()))?;

        let program = config.program.clone().unwrap_or_else(default_shell);
        let mut cmd = CommandBuilder::new(&program);
        cmd.args(&config.args);
        let cwd = config
            .cwd
            .clone()
            .filter(|p| p.is_dir())
            .or_else(home_dir);
        if let Some(cwd) = cwd {
            cmd.cwd(cwd);
        }
        // Advertise a modern terminal. Programs use these to enable colours
        // and features; TERM_PROGRAM lets user configs detect Glide.
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "Glide");
        cmd.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        for (k, v) in &config.env {
            cmd.env(k, v);
        }

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| PtyError::Spawn(program.clone(), e.to_string()))?;
        // The slave end belongs to the child now. Keeping our copy open would
        // stop the reader from ever seeing EOF after the child exits.
        drop(pair.slave);

        let pid = child.process_id();
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(|e| PtyError::Other(e.to_string()))?;
        let writer = pair.master.take_writer().map_err(|e| PtyError::Other(e.to_string()))?;

        let handle = std::thread::Builder::new()
            .name(format!("pty-reader-{}", pid.unwrap_or(0)))
            .spawn(move || {
                let mut buf = vec![0u8; READ_CHUNK];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => on_output(&buf[..n]),
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        // EIO is how Linux reports "child closed the pty".
                        Err(_) => break,
                    }
                }
                let code = child.wait().ok().map(|s| s.exit_code());
                on_exit(code);
            })?;

        Ok(Arc::new(Self {
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            killer: Mutex::new(killer),
            pid,
            reader: Mutex::new(Some(handle)),
        }))
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Write raw bytes (keystrokes, pasted text) to the program.
    pub fn write(&self, data: &[u8]) -> Result<()> {
        let mut w = self.writer.lock().expect("pty writer poisoned");
        w.write_all(data)?;
        w.flush()?;
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        // A zero size makes some programs divide by zero; clamp.
        let size = PtySize { rows: rows.max(1), cols: cols.max(1), pixel_width: 0, pixel_height: 0 };
        self.master
            .lock()
            .expect("pty master poisoned")
            .resize(size)
            .map_err(|e| PtyError::Other(e.to_string()))
    }

    /// Kill the child. Idempotent.
    pub fn kill(&self) {
        let _ = self.killer.lock().expect("pty killer poisoned").kill();
    }

    /// Block until the reader thread has delivered all output and `on_exit`
    /// has run. Mostly useful in tests.
    pub fn wait(&self) {
        if let Some(h) = self.reader.lock().expect("pty reader poisoned").take() {
            let _ = h.join();
        }
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.kill();
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}
