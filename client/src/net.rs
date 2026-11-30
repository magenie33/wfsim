// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::state::Result;

#[derive(Debug)]
pub struct ExpiredAppraisal;
impl std::fmt::Display for ExpiredAppraisal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no such appraisal")
    }
}
impl std::error::Error for ExpiredAppraisal {}
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// A lossy link (a campus network, a busy NAT) drops connections and stalls
/// reads. Calls give up on a stalled connection quickly instead of holding the
/// loop, and requests the protocol makes safe to repeat are tried again at once.
const CONNECT: Duration = Duration::from_secs(10);
const STALL: Duration = Duration::from_secs(20);
const CALL: Duration = Duration::from_secs(30);
/// Downloads have no overall clock: a large engine on a slow link may take
/// minutes. A read that stalls this long resumes from the bytes already held.
const DOWNLOAD_STALL: Duration = Duration::from_secs(60);
const ATTEMPTS: u32 = 3;
const DOWNLOAD_ATTEMPTS: u32 = 8;

#[derive(Clone)]
pub struct Net {
    pub base: String,
    agent: ureq::Agent,
    download: ureq::Agent,
    clock: Arc<Mutex<Option<(Instant, SystemTime)>>>,
}

/// Protocol 8 syncs, renewals and answers are idempotent by contract
/// (docs/CLIENTS.md): a repeated request after a lost reply is one request.
fn repeatable(path: &str) -> bool {
    path.starts_with("/api/board/") || path.starts_with("/api/appraise/")
}

/// A dropped connection, or an edge reporting its origin unreachable.
fn transient(error: &ureq::Error) -> bool {
    match error {
        ureq::Error::Transport(_) => true,
        ureq::Error::Status(code, _) => matches!(code, 502 | 503 | 504 | 520..=524),
    }
}

fn pause(attempt: u32) {
    std::thread::sleep(Duration::from_millis(1000 * 3u64.pow(attempt)));
}

impl Net {
    pub fn new(base: &str) -> Self {
        let agent = |overall: Option<Duration>, stall: Duration| {
            let builder = ureq::AgentBuilder::new()
                .timeout_connect(CONNECT)
                .timeout_read(stall)
                .timeout_write(stall)
                .redirects(0)
                .user_agent(&format!("WFSim-CLI/{}", crate::BUILD));
            match overall {
                Some(t) => builder.timeout(t),
                None => builder,
            }
            .build()
        };
        Self {
            base: base.trim_end_matches('/').into(),
            clock: Arc::new(Mutex::new(None)),
            agent: agent(Some(CALL), STALL),
            download: agent(None, DOWNLOAD_STALL),
        }
    }
    pub fn get(&self, url: &str) -> Result<(Value, Option<SystemTime>)> {
        let mut attempt = 0;
        let r = loop {
            match self.agent.get(url).call() {
                Ok(r) => break r,
                Err(e) if transient(&e) && attempt + 1 < ATTEMPTS => {
                    pause(attempt);
                    attempt += 1;
                }
                Err(e) => return Err(e.into()),
            }
        };
        let date = r
            .header("Date")
            .and_then(|s| httpdate::parse_http_date(s).ok());
        Ok((
            serde_json::from_slice(&read_bytes(r, 4 * 1024 * 1024)?)?,
            date,
        ))
    }
    pub fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let text = serde_json::to_string(body)?;
        if text.len() > 262_144 {
            return Err("request exceeds the compute protocol's body limit".into());
        }
        let url = format!("{}{path}", self.base);
        let tries = if repeatable(path) { ATTEMPTS } else { 1 };
        let mut attempt = 0;
        let r = loop {
            let sent = self
                .agent
                .post(&url)
                .set("Content-Type", "application/json")
                .send_string(&text);
            match sent {
                Ok(r) => match read_reply(r) {
                    Ok(reply) => break reply,
                    Err(e) if attempt + 1 < tries => {
                        eprintln!("Reply lost ({e}); asking again");
                        pause(attempt);
                        attempt += 1;
                    }
                    Err(e) => return Err(e),
                },
                Err(ureq::Error::Status(404, response))
                    if path.starts_with("/api/appraise/") && path.ends_with("/result") =>
                {
                    let error: Value =
                        serde_json::from_slice(&read_bytes(response, 4 * 1024 * 1024)?)?;
                    if error["error"] == "no such appraisal" {
                        return Err(ExpiredAppraisal.into());
                    }
                    return Err(format!("HTTP 404: {error}").into());
                }
                Err(error) if transient(&error) && attempt + 1 < tries => {
                    pause(attempt);
                    attempt += 1;
                }
                Err(error) => return Err(error.into()),
            }
        };
        if let Some(date) = r.1 {
            *self.clock.lock().expect("server clock") = Some((Instant::now(), date));
        }
        Ok(r.0)
    }
    pub fn device_points(&self, verifier: &str) -> Result<Value> {
        self.post("/api/board/points", &json!({"verifier":verifier}))
    }
    pub fn until(&self, iso: &str) -> Option<Duration> {
        let at = time::OffsetDateTime::parse(iso, &time::format_description::well_known::Rfc3339)
            .ok()?;
        let target =
            SystemTime::UNIX_EPOCH + Duration::from_secs(at.unix_timestamp().max(0) as u64);
        let now = self
            .clock
            .lock()
            .ok()?
            .map(|(seen, date)| date + seen.elapsed())
            .unwrap_or_else(SystemTime::now);
        Some(target.duration_since(now).unwrap_or(Duration::ZERO))
    }
    /// A download resumes from the bytes it already holds when the link drops,
    /// and starts over only when the server does not honour the range.
    pub fn bytes(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        let mut held: Vec<u8> = Vec::new();
        let mut last: Option<Box<dyn std::error::Error + Send + Sync>> = None;
        for attempt in 0..DOWNLOAD_ATTEMPTS {
            if attempt > 0 {
                pause(attempt.min(3));
            }
            let mut request = self.download.get(url);
            if !held.is_empty() {
                request = request.set("Range", &format!("bytes={}-", held.len()));
            }
            let r = match request.call() {
                Ok(r) => r,
                Err(e) if transient(&e) => {
                    last = Some(e.into());
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if r.status() != 206 {
                held.clear();
            }
            let room = (limit + 1).saturating_sub(held.len() as u64);
            match r.into_reader().take(room).read_to_end(&mut held) {
                Ok(_) => {
                    if held.len() as u64 > limit {
                        return Err("response exceeds its size limit".into());
                    }
                    return Ok(held);
                }
                Err(e) => {
                    eprintln!(
                        "Download interrupted at {} bytes ({e}); resuming",
                        held.len()
                    );
                    last = Some(e.into());
                }
            }
        }
        Err(last.unwrap_or_else(|| "download failed".into()))
    }
}

type Reply = (Value, Option<SystemTime>);

fn read_reply(r: ureq::Response) -> Result<Reply> {
    let date = r
        .header("Date")
        .and_then(|s| httpdate::parse_http_date(s).ok());
    Ok((
        serde_json::from_slice(&read_bytes(r, 4 * 1024 * 1024)?)?,
        date,
    ))
}

fn read_bytes(r: ureq::Response, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    r.into_reader().take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("response exceeds its size limit".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_protocol_requests_safe_to_repeat_are_retried() {
        assert!(repeatable("/api/board/sync"));
        assert!(repeatable("/api/appraise/abc/renew"));
        assert!(!repeatable("/api/account/devices/link/start"));
    }
}
