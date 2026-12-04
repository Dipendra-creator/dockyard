//! A tiny, dependency-free HTTP/1.1 client that talks to the Docker engine
//! over its Unix domain socket. It supports plain bodies, `Content-Length`,
//! chunked transfer encoding, raw (hijacked) streams and cancellation of
//! long-running streaming requests (events, stats, logs).

use anyhow::{anyhow, bail, Context as _, Result};
use super::conn::{Conn, Endpoint};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Cancels a streaming request from another thread by shutting the socket down.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<CancelInner>);

#[derive(Default)]
struct CancelInner {
    cancelled: AtomicBool,
    stream: Mutex<Option<Conn>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        if let Some(stream) = self.0.stream.lock().unwrap().take() {
            stream.shutdown();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Registers the stream to shut down on cancel; false if already cancelled.
    pub fn attach(&self, stream: &Conn) -> bool {
        if self.is_cancelled() {
            return false;
        }
        *self.0.stream.lock().unwrap() = stream.try_clone().ok();
        // Re-check to close the race where cancel() ran between the checks.
        !self.is_cancelled()
    }
}

#[derive(Clone, Debug)]
pub struct Http {
    pub endpoint: Endpoint,
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn error_message(&self) -> String {
        error_message(self.status, &self.body)
    }
}

pub fn error_message(status: u16, body: &[u8]) -> String {
    #[derive(serde::Deserialize)]
    struct Msg {
        message: String,
    }
    match serde_json::from_slice::<Msg>(body) {
        Ok(m) => m.message,
        Err(_) => {
            let text = String::from_utf8_lossy(body).trim().to_string();
            if text.is_empty() {
                format!("HTTP {status}")
            } else {
                text
            }
        }
    }
}

struct Head {
    status: u16,
    chunked: bool,
    content_length: Option<usize>,
}

impl Http {
    pub fn new(endpoint: Endpoint) -> Self {
        Self { endpoint }
    }

    fn connect(&self, timeout: Option<Duration>) -> Result<Conn> {
        let stream = self
            .endpoint
            .connect()
            .with_context(|| format!("cannot connect to {}", self.endpoint.display()))?;
        stream.set_read_timeout(timeout)?;
        Ok(stream)
    }

    fn send_request(
        stream: &mut Conn,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<()> {
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: dockyard/0.1\r\nConnection: close\r\n"
        );
        match body {
            Some(b) => {
                req.push_str("Content-Type: application/json\r\n");
                req.push_str(&format!("Content-Length: {}\r\n\r\n", b.len()));
            }
            None => {
                if method == "POST" || method == "PUT" {
                    req.push_str("Content-Length: 0\r\n");
                }
                req.push_str("\r\n");
            }
        }
        stream.write_all(req.as_bytes())?;
        if let Some(b) = body {
            stream.write_all(b)?;
        }
        stream.flush()?;
        Ok(())
    }

    fn read_head(reader: &mut BufReader<Conn>) -> Result<Head> {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.is_empty() {
            bail!("connection closed by engine");
        }
        let status = line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| anyhow!("malformed HTTP status line: {line:?}"))?;
        let mut chunked = false;
        let mut content_length = None;
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            let l = line.trim_end();
            if l.is_empty() {
                break;
            }
            if let Some((k, v)) = l.split_once(':') {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim();
                if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
                    chunked = true;
                } else if k == "content-length" {
                    content_length = v.parse().ok();
                }
            }
        }
        Ok(Head {
            status,
            chunked,
            content_length,
        })
    }

    /// Reads the body, invoking `on_chunk` as data arrives. Returning `false`
    /// from the callback stops reading.
    fn read_body(
        reader: &mut BufReader<Conn>,
        head: &Head,
        mut on_chunk: impl FnMut(&[u8]) -> bool,
    ) -> Result<()> {
        if head.status == 204 || head.status == 304 {
            return Ok(());
        }
        if head.chunked {
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line)? == 0 {
                    return Ok(());
                }
                let size_str = line.trim().split(';').next().unwrap_or("0");
                if size_str.is_empty() {
                    continue;
                }
                let size = usize::from_str_radix(size_str, 16)
                    .map_err(|_| anyhow!("bad chunk size {size_str:?}"))?;
                if size == 0 {
                    // Consume trailers.
                    loop {
                        line.clear();
                        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                            break;
                        }
                    }
                    return Ok(());
                }
                let mut buf = vec![0u8; size];
                reader.read_exact(&mut buf)?;
                let mut crlf = [0u8; 2];
                reader.read_exact(&mut crlf)?;
                if !on_chunk(&buf) {
                    return Ok(());
                }
            }
        } else if let Some(len) = head.content_length {
            let mut remaining = len;
            let mut buf = vec![0u8; 64 * 1024];
            while remaining > 0 {
                let n = reader.read(&mut buf[..remaining.min(64 * 1024)])?;
                if n == 0 {
                    break;
                }
                remaining -= n;
                if !on_chunk(&buf[..n]) {
                    return Ok(());
                }
            }
            Ok(())
        } else {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match reader.read(&mut buf) {
                    Ok(0) => return Ok(()),
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e.into()),
                };
                if !on_chunk(&buf[..n]) {
                    return Ok(());
                }
            }
        }
    }

    /// Performs a request and buffers the full response body.
    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        timeout: Option<Duration>,
    ) -> Result<Response> {
        let mut stream = self.connect(timeout)?;
        Self::send_request(&mut stream, method, path, body)?;
        let mut reader = BufReader::with_capacity(64 * 1024, stream);
        let head = Self::read_head(&mut reader)?;
        let mut out = Vec::new();
        Self::read_body(&mut reader, &head, |c| {
            out.extend_from_slice(c);
            true
        })?;
        Ok(Response {
            status: head.status,
            body: out,
        })
    }

    /// Performs a streaming request. `on_chunk` receives raw body bytes as they
    /// arrive. Ends when the engine closes the stream, the callback returns
    /// `false`, or the token is cancelled.
    pub fn stream(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        cancel: &CancelToken,
        on_chunk: impl FnMut(&[u8]) -> bool,
    ) -> Result<()> {
        let mut stream = self.connect(None)?;
        if !cancel.attach(&stream) {
            return Ok(());
        }
        Self::send_request(&mut stream, method, path, body)?;
        let mut reader = BufReader::with_capacity(64 * 1024, stream);
        let head = match Self::read_head(&mut reader) {
            Ok(h) => h,
            Err(_) if cancel.is_cancelled() => return Ok(()),
            Err(e) => return Err(e),
        };
        if !(200..300).contains(&head.status) {
            let mut out = Vec::new();
            let _ = Self::read_body(&mut reader, &head, |c| {
                out.extend_from_slice(c);
                true
            });
            bail!(error_message(head.status, &out));
        }
        match Self::read_body(&mut reader, &head, on_chunk) {
            Ok(()) => Ok(()),
            Err(_) if cancel.is_cancelled() => Ok(()),
            Err(e) => Err(e),
        }
    }
}

impl Http {
    /// Sends a request asking the engine to hijack the connection (used for
    /// interactive exec). Returns the raw bidirectional stream.
    pub fn upgrade(&self, path: &str, body: &[u8]) -> Result<Conn> {
        let mut stream = self.connect(None)?;
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: dockyard/0.1\r\nContent-Type: application/json\r\nConnection: Upgrade\r\nUpgrade: tcp\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(req.as_bytes())?;
        stream.write_all(body)?;
        stream.flush()?;
        // Read the response head byte by byte so no stream data is swallowed.
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte)? == 0 {
                bail!("engine closed the connection");
            }
            head.push(byte[0]);
            if head.len() > 16 * 1024 {
                bail!("response head too large");
            }
        }
        let text = String::from_utf8_lossy(&head);
        let status = text
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        if status != 101 && status != 200 {
            bail!("exec start failed (HTTP {status})");
        }
        Ok(stream)
    }
}

impl Http {
    /// Streams the response body of `GET src_path` on `self` into the request
    /// body of `method dst_path` on `dst` (chunked), e.g. `docker save` piped
    /// straight into another engine's `docker load`. Returns the target's
    /// response body.
    pub fn pipe_to(
        &self,
        src_path: &str,
        dst: &Http,
        method: &str,
        dst_path: &str,
        content_type: &str,
        mut progress: impl FnMut(u64),
    ) -> Result<Vec<u8>> {
        let mut out = dst.connect(None)?;
        let head = format!(
            "{method} {dst_path} HTTP/1.1\r\nHost: docker\r\nUser-Agent: dockyard\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
        );
        out.write_all(head.as_bytes())?;

        let mut src = self.connect(None)?;
        Self::send_request(&mut src, "GET", src_path, None)?;
        let mut reader = BufReader::with_capacity(256 * 1024, src);
        let src_head = Self::read_head(&mut reader)?;
        if !(200..300).contains(&src_head.status) {
            let mut body = Vec::new();
            let _ = Self::read_body(&mut reader, &src_head, |c| {
                body.extend_from_slice(c);
                true
            });
            bail!(error_message(src_head.status, &body));
        }
        let mut sent: u64 = 0;
        let mut write_err: Option<std::io::Error> = None;
        Self::read_body(&mut reader, &src_head, |chunk| {
            let res = out
                .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                .and_then(|_| out.write_all(chunk))
                .and_then(|_| out.write_all(b"\r\n"));
            match res {
                Ok(()) => {
                    sent += chunk.len() as u64;
                    progress(sent);
                    true
                }
                Err(e) => {
                    write_err = Some(e);
                    false
                }
            }
        })?;
        if write_err.is_none() {
            if let Err(e) = out.write_all(b"0\r\n\r\n").and_then(|_| out.flush()) {
                write_err = Some(e);
            }
        }
        // Read the target's verdict even if the upload broke off early.
        let mut dst_reader = BufReader::new(out);
        let dst_head = match Self::read_head(&mut dst_reader) {
            Ok(h) => h,
            Err(e) => {
                return Err(match write_err {
                    Some(w) => anyhow!("upload failed: {w}"),
                    None => e,
                })
            }
        };
        let mut body = Vec::new();
        let _ = Self::read_body(&mut dst_reader, &dst_head, |c| {
            body.extend_from_slice(c);
            true
        });
        if !(200..300).contains(&dst_head.status) {
            bail!(error_message(dst_head.status, &body));
        }
        if let Some(e) = write_err {
            bail!("upload failed: {e}");
        }
        Ok(body)
    }
}

/// Splits a byte stream into newline-delimited records (JSON lines).
#[derive(Default)]
pub struct LineSplitter {
    buf: Vec<u8>,
}

impl LineSplitter {
    pub fn push(&mut self, data: &[u8], mut on_line: impl FnMut(&[u8])) {
        self.buf.extend_from_slice(data);
        while let Some(pos) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let trimmed = trim_ascii(&line);
            if !trimmed.is_empty() {
                on_line(trimmed);
            }
        }
    }

}

fn trim_ascii(b: &[u8]) -> &[u8] {
    let start = b.iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(b.len());
    let end = b
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map(|p| p + 1)
        .unwrap_or(start);
    &b[start..end.max(start)]
}

/// Demultiplexes Docker's stdout/stderr framed stream (used when a container
/// has no TTY). Each frame: [stream_type, 0, 0, 0, size_be_u32] + payload.
#[derive(Default)]
pub struct Demuxer {
    buf: Vec<u8>,
}

impl Demuxer {
    pub fn push(&mut self, data: &[u8], mut on_frame: impl FnMut(u8, &[u8])) {
        self.buf.extend_from_slice(data);
        loop {
            if self.buf.len() < 8 {
                return;
            }
            let kind = self.buf[0];
            // Not a valid frame header: treat everything as raw output.
            if kind > 2 || self.buf[1] != 0 || self.buf[2] != 0 || self.buf[3] != 0 {
                let all = std::mem::take(&mut self.buf);
                on_frame(1, &all);
                return;
            }
            let size =
                u32::from_be_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]) as usize;
            if self.buf.len() < 8 + size {
                return;
            }
            let frame: Vec<u8> = self.buf.drain(..8 + size).collect();
            on_frame(kind, &frame[8..]);
        }
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
