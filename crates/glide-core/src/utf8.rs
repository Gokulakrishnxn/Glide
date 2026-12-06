//! Incremental UTF-8 decoding for PTY output.
//!
//! A PTY read can end in the middle of a multi-byte character. Decoding each
//! chunk on its own would turn the split character into two U+FFFD
//! replacement characters. `Utf8Decoder` keeps the incomplete tail of one
//! chunk and prepends it to the next.

#[derive(Debug, Default)]
pub struct Utf8Decoder {
    carry: Vec<u8>,
}

impl Utf8Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode `input`, returning every complete character. Invalid sequences
    /// become U+FFFD; an incomplete sequence at the very end is held back.
    pub fn decode(&mut self, input: &[u8]) -> String {
        let mut bytes = std::mem::take(&mut self.carry);
        bytes.extend_from_slice(input);

        let mut out = String::with_capacity(bytes.len());
        let mut rest: &[u8] = &bytes;
        loop {
            match std::str::from_utf8(rest) {
                Ok(s) => {
                    out.push_str(s);
                    break;
                }
                Err(e) => {
                    let valid = e.valid_up_to();
                    // SAFETY: from_utf8 guarantees rest[..valid] is valid UTF-8.
                    out.push_str(unsafe { std::str::from_utf8_unchecked(&rest[..valid]) });
                    match e.error_len() {
                        // Truly invalid bytes: replace and keep going.
                        Some(len) => {
                            out.push('\u{FFFD}');
                            rest = &rest[valid + len..];
                        }
                        // Unexpected end of input: keep the tail for next time.
                        None => {
                            self.carry.extend_from_slice(&rest[valid..]);
                            break;
                        }
                    }
                }
            }
        }
        out
    }

    /// Flush whatever is held back (used when the stream ends).
    pub fn finish(&mut self) -> String {
        let tail = std::mem::take(&mut self.carry);
        String::from_utf8_lossy(&tail).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_ascii_through() {
        let mut d = Utf8Decoder::new();
        assert_eq!(d.decode(b"hello"), "hello");
    }

    #[test]
    fn joins_character_split_across_chunks() {
        let s = "→é🚀";
        let bytes = s.as_bytes();
        let mut d = Utf8Decoder::new();
        let mut out = String::new();
        // Feed one byte at a time: the worst case.
        for b in bytes {
            out.push_str(&d.decode(&[*b]));
        }
        assert_eq!(out, s);
        assert_eq!(d.finish(), "");
    }

    #[test]
    fn replaces_invalid_bytes() {
        let mut d = Utf8Decoder::new();
        assert_eq!(d.decode(b"a\xffb"), "a\u{FFFD}b");
    }

    #[test]
    fn finish_flushes_incomplete_tail() {
        let mut d = Utf8Decoder::new();
        assert_eq!(d.decode(&[b'x', 0xE2, 0x86]), "x");
        assert_eq!(d.finish(), "\u{FFFD}");
    }
}
