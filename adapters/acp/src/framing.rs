//! JSON-RPC line framing (C-67, C-70).
//!
//! One message per line, UTF-8, ended by `\n`. A trailing `\r` is stripped
//! and blank lines are skipped. A line over 4 MiB is detected while it is
//! being read. A last line with no `\n` at end of file is a bad line.

use tokio::io::{AsyncRead, AsyncReadExt};

/// Largest accepted line, in bytes, not counting the newline.
pub const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;

const READ_CHUNK: usize = 8 * 1024;

/// One framed item from the agent stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IncomingLine {
    /// A complete, non-blank UTF-8 line with `\r` stripped.
    Text(String),
    /// Invalid UTF-8, or a last line with no newline at end of file.
    Bad,
    /// The line grew past [`MAX_LINE_BYTES`] before a newline arrived.
    TooLong,
    /// Clean end of file with no leftover bytes.
    Eof,
}

/// Bounded reader that yields one [`IncomingLine`] at a time.
pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    chunk: Vec<u8>,
    eof: bool,
    /// Next index to scan for `\n`, so a long line is not rescanned from the start.
    scan_from: usize,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    /// Wraps `inner`. The buffer starts empty and grows only up to the line cap.
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            chunk: vec![0; READ_CHUNK],
            eof: false,
            scan_from: 0,
        }
    }

    /// Reads the next framed line, skipping blanks.
    pub async fn next_line(&mut self) -> std::io::Result<IncomingLine> {
        loop {
            if let Some(line) = self.take_complete_line()? {
                match line {
                    IncomingLine::Text(text) if text.is_empty() => continue,
                    other => return Ok(other),
                }
            }
            if self.eof {
                if self.buf.is_empty() {
                    return Ok(IncomingLine::Eof);
                }
                self.buf.clear();
                return Ok(IncomingLine::Bad);
            }
            let n = self.inner.read(&mut self.chunk).await?;
            if n == 0 {
                self.eof = true;
                continue;
            }
            if self.buf.len().saturating_add(n) > MAX_LINE_BYTES
                && !self.chunk[..n].contains(&b'\n')
            {
                // Keep the cap: do not store more than MAX_LINE_BYTES + one chunk
                // before deciding. If this chunk has no newline and we are already
                // over the cap, fail now.
                if self.buf.len() >= MAX_LINE_BYTES {
                    return Ok(IncomingLine::TooLong);
                }
            }
            let start = self.buf.len();
            self.buf.extend_from_slice(&self.chunk[..n]);
            if self.newline_in(start).is_none() && self.buf.len() > MAX_LINE_BYTES {
                return Ok(IncomingLine::TooLong);
            }
            if let Some(pos) = self.newline_in(start) {
                if pos > MAX_LINE_BYTES {
                    return Ok(IncomingLine::TooLong);
                }
            }
        }
    }

    fn take_complete_line(&mut self) -> std::io::Result<Option<IncomingLine>> {
        let start = self.scan_from.min(self.buf.len());
        let Some(pos) = self.newline_in(start) else {
            self.scan_from = self.buf.len();
            return Ok(None);
        };
        if pos > MAX_LINE_BYTES {
            return Ok(Some(IncomingLine::TooLong));
        }
        let mut raw: Vec<u8> = self.buf.drain(..=pos).collect();
        self.scan_from = 0;
        raw.pop(); // newline
        if raw.last() == Some(&b'\r') {
            raw.pop();
        }
        if raw.len() > MAX_LINE_BYTES {
            return Ok(Some(IncomingLine::TooLong));
        }
        match String::from_utf8(raw) {
            Ok(text) => Ok(Some(IncomingLine::Text(text))),
            Err(_) => Ok(Some(IncomingLine::Bad)),
        }
    }

    fn newline_in(&self, start: usize) -> Option<usize> {
        self.buf[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|i| start + i)
    }
}

/// Writes one JSON-RPC message as a single line. `serde_json` never emits a
/// raw newline inside the payload.
pub fn encode_line(value: &serde_json::Value) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}
