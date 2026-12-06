//! Reading an append-only JSON Lines file a piece at a time.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    offset: u64,
    /// Bytes after the last newline, waiting for the rest of their line.
    partial: Vec<u8>,
}

impl Tail {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, partial: Vec::new() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The complete lines appended since the last call. `Restarted` when the
    /// file shrank: it was rewritten, and the caller should forget its state.
    pub fn read(&mut self) -> std::io::Result<Chunk> {
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        let restarted = len < self.offset;
        if restarted {
            self.offset = 0;
            self.partial.clear();
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);
        let lines = match self.partial.iter().rposition(|&b| b == b'\n') {
            Some(end) => {
                let complete: Vec<u8> = self.partial.drain(..=end).collect();
                complete.split(|&b| b == b'\n').filter(|l| !l.is_empty()).map(<[u8]>::to_vec).collect()
            }
            None => Vec::new(),
        };
        Ok(Chunk { restarted, lines })
    }
}

pub struct Chunk {
    pub restarted: bool,
    pub lines: Vec<Vec<u8>>,
}
