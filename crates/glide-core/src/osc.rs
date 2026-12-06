//! Streaming parser for the OSC sequences Glide's shell integration emits.
//!
//! It splits a PTY byte stream into plain terminal bytes and the few OSC
//! sequences Glide understands (see docs/ARCHITECTURE.md §3.2):
//!
//! - `OSC 133 ; A|B|C|D[;exit]`: prompt and command marks
//! - `OSC 7 ; file://host/path`: the current working directory
//! - `OSC 6973 ; key=value`: Glide-private metadata, such as the git branch
//!
//! Everything else, including OSC sequences it does not recognise, passes
//! through unchanged as [`Token::Text`] so xterm.js still sees it. A sequence
//! split across reads is held back until it is complete.

use std::path::PathBuf;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;

/// An escape sequence still incomplete after this many bytes is not one of
/// ours; it is flushed as text so a stray ESC cannot swallow output.
const MAX_HELD: usize = 4096;

/// A Glide-private OSC number, for metadata the standard marks don't carry.
const GLIDE_OSC: &str = "6973";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// `133;A`: the shell is about to draw its prompt.
    PromptStart,
    /// `133;B`: the prompt is drawn and the shell reads input.
    CommandStart,
    /// `133;C`: the command was accepted and its output follows.
    CommandExecuted,
    /// `133;D[;exit]`: the command finished.
    CommandFinished(Option<i32>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Text(Vec<u8>),
    Mark(Mark),
    Cwd(PathBuf),
    Meta { key: String, value: String },
}

#[derive(Debug, Default)]
pub struct OscParser {
    held: Vec<u8>,
}

impl OscParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse the next chunk of PTY output.
    pub fn feed(&mut self, input: &[u8]) -> Vec<Token> {
        let mut buf = std::mem::take(&mut self.held);
        buf.extend_from_slice(input);

        let mut tokens = Vec::new();
        let mut text_start = 0;
        let mut i = 0;
        while i < buf.len() {
            if buf[i] != ESC {
                i += 1;
                continue;
            }
            // Need the byte after ESC to know what this is.
            let Some(&next) = buf.get(i + 1) else {
                self.hold(&buf, text_start, i, &mut tokens);
                return tokens;
            };
            if next != b']' {
                i += 1;
                continue;
            }
            let body = i + 2;
            match find_terminator(&buf[body..]) {
                Some((len, term_len)) => {
                    let end = body + len + term_len;
                    if let Some(tok) = parse_osc(&buf[body..body + len]) {
                        push_text(&mut tokens, &buf[text_start..i]);
                        tokens.push(tok);
                        text_start = end;
                    }
                    i = end;
                }
                None => {
                    self.hold(&buf, text_start, i, &mut tokens);
                    return tokens;
                }
            }
        }
        push_text(&mut tokens, &buf[text_start..]);
        tokens
    }

    /// Emit text up to `esc` and keep the incomplete sequence from `esc` on,
    /// unless it has grown too long to be one of ours.
    fn hold(&mut self, buf: &[u8], text_start: usize, esc: usize, tokens: &mut Vec<Token>) {
        if buf.len() - esc > MAX_HELD {
            push_text(tokens, &buf[text_start..]);
        } else {
            push_text(tokens, &buf[text_start..esc]);
            self.held = buf[esc..].to_vec();
        }
    }
}

/// Find the end of an OSC body: BEL, or ST (`ESC \`). Returns the body length
/// and the terminator length.
fn find_terminator(body: &[u8]) -> Option<(usize, usize)> {
    let mut j = 0;
    while j < body.len() {
        match body[j] {
            BEL => return Some((j, 1)),
            ESC => {
                // `ESC \` ends it; an ESC followed by anything else aborts the
                // OSC, which we treat as "not ours" by ending it there too.
                return match body.get(j + 1) {
                    Some(b'\\') => Some((j, 2)),
                    Some(_) => Some((j, 0)),
                    None => None,
                };
            }
            _ => j += 1,
        }
    }
    None
}

fn push_text(tokens: &mut Vec<Token>, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if let Some(Token::Text(prev)) = tokens.last_mut() {
        prev.extend_from_slice(bytes);
    } else {
        tokens.push(Token::Text(bytes.to_vec()));
    }
}

fn parse_osc(body: &[u8]) -> Option<Token> {
    let body = std::str::from_utf8(body).ok()?;
    let (num, rest) = body.split_once(';')?;
    match num {
        "133" => {
            let mut parts = rest.split(';');
            let mark = match parts.next()? {
                "A" => Mark::PromptStart,
                "B" => Mark::CommandStart,
                "C" => Mark::CommandExecuted,
                "D" => Mark::CommandFinished(parts.next().and_then(|c| c.parse().ok())),
                _ => return None,
            };
            Some(Token::Mark(mark))
        }
        "7" => {
            let after_scheme = rest.strip_prefix("file://")?;
            // Skip the host part: everything up to the first '/'.
            let path = &after_scheme[after_scheme.find('/')?..];
            Some(Token::Cwd(PathBuf::from(percent_decode(path)?)))
        }
        GLIDE_OSC => {
            let (key, value) = rest.split_once('=')?;
            Some(Token::Meta { key: key.to_string(), value: value.to_string() })
        }
        _ => None,
    }
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Token {
        Token::Text(s.as_bytes().to_vec())
    }

    /// Feed `input` split at every possible point and check the merged result
    /// is the same as feeding it whole.
    fn assert_split_invariant(input: &[u8]) {
        let whole = merge(OscParser::new().feed(input));
        for cut in 0..=input.len() {
            let mut p = OscParser::new();
            let mut toks = p.feed(&input[..cut]);
            toks.extend(p.feed(&input[cut..]));
            assert_eq!(merge(toks), whole, "cut at {cut}");
        }
    }

    fn merge(tokens: Vec<Token>) -> Vec<Token> {
        let mut out = Vec::new();
        for t in tokens {
            match t {
                Token::Text(b) => push_text(&mut out, &b),
                t => out.push(t),
            }
        }
        out
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(OscParser::new().feed(b"hello\r\n"), vec![text("hello\r\n")]);
    }

    #[test]
    fn marks_with_bel_and_st() {
        let toks = OscParser::new().feed(b"a\x1b]133;A\x07b\x1b]133;B\x1b\\c\x1b]133;D;127\x07");
        assert_eq!(
            toks,
            vec![
                text("a"),
                Token::Mark(Mark::PromptStart),
                text("b"),
                Token::Mark(Mark::CommandStart),
                text("c"),
                Token::Mark(Mark::CommandFinished(Some(127))),
            ]
        );
    }

    #[test]
    fn finished_without_code() {
        assert_eq!(OscParser::new().feed(b"\x1b]133;D\x07"), vec![Token::Mark(Mark::CommandFinished(None))]);
    }

    #[test]
    fn cwd_is_percent_decoded() {
        let toks = OscParser::new().feed(b"\x1b]7;file://my-mac/Users/me/My%20Dir/caf%C3%A9\x07");
        assert_eq!(toks, vec![Token::Cwd(PathBuf::from("/Users/me/My Dir/café"))]);
    }

    #[test]
    fn glide_meta() {
        let toks = OscParser::new().feed(b"\x1b]6973;git=main\x07");
        assert_eq!(toks, vec![Token::Meta { key: "git".into(), value: "main".into() }]);
    }

    #[test]
    fn unknown_sequences_pass_through() {
        let input = b"\x1b]0;window title\x07\x1b[31mred\x1b[0m\x1b]133;Z\x07";
        assert_eq!(OscParser::new().feed(input), vec![Token::Text(input.to_vec())]);
    }

    #[test]
    fn every_split_point() {
        assert_split_invariant(b"out\x1b]133;D;0\x07\x1b]7;file://h/tmp\x07\x1b]133;A\x07$ \x1b]133;B\x1b\\ls\x1b]133;C\x07x\x1b[1m");
    }

    #[test]
    fn trailing_escape_is_held() {
        let mut p = OscParser::new();
        assert_eq!(p.feed(b"ab\x1b"), vec![text("ab")]);
        assert_eq!(p.feed(b"]133;C\x07z"), vec![Token::Mark(Mark::CommandExecuted), text("z")]);
    }

    #[test]
    fn hold_is_capped() {
        let mut p = OscParser::new();
        let mut input = b"\x1b]999;".to_vec();
        input.extend(std::iter::repeat_n(b'x', MAX_HELD + 10));
        assert_eq!(p.feed(&input), vec![Token::Text(input.clone())]);
        assert_eq!(p.feed(b"y"), vec![text("y")]);
    }
}
