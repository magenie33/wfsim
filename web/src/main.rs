// SPDX-License-Identifier: AGPL-3.0-or-later
//! wfsim-web: a tiny, dependency-light web UI for the engine.
//!
//! A std-only HTTP server (no web framework) that serves a static frontend
//! and routes the JSON endpoints to `wfsim-webapi` — the transport-free API
//! layer shared with the wasm build (docs/WASM.md phase 2). This file keeps
//! only: sockets, routing, static assets, and the background-job registry
//! wrapping `run_optimize` (jobs + status/cancel endpoints).
//!
//! The compute is the SAME engine the CLI and optimizer use — this is just a
//! different front door. Static assets are embedded via `include_str!`, so
//! the binary is self-contained (no cwd assumptions).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Value};
use wfsim_optimizer::FunnelState;
use wfsim_webapi::{err_json, funnel_status_json, parse_optimize, run_optimize, BuildStream};

// ---- Embedded static assets (self-contained binary) --------------------

const INDEX_HTML: &str = include_str!("static/index.html");
// `APP_JS`, joined from `static/app/*.js` by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/app_js.rs"));
const STYLE_CSS: &str = include_str!("static/style.css");
const LOGO_SVG: &str = include_str!("static/logo.svg");
const DICTIONARY_JSON: &[u8] = include_bytes!("static/warframe-dictionary.json");
const DROPS_JSON: &[u8] = include_bytes!("static/warframe-drops.json");
const DROPS_PLANNER_JS: &str = include_str!("static/drops-planner.js");
const NONA_SVG: &str = include_str!("static/nona.svg");

/// NONA'S MODULES, served at `/nona/<path>`. Every file under `static/nona/` is
/// listed here and in no other way; `check_nona_boundary` fails on one missing.
const NONA_FILES: &[(&str, &str)] = &[
    ("index.js", include_str!("static/nona/index.js")),
    ("core/budget.js", include_str!("static/nona/core/budget.js")),
    ("core/calc.js", include_str!("static/nona/core/calc.js")),
    ("core/measure.js", include_str!("static/nona/core/measure.js")),
    ("core/memory.js", include_str!("static/nona/core/memory.js")),
    ("core/prompt.js", include_str!("static/nona/core/prompt.js")),
    ("core/record.js", include_str!("static/nona/core/record.js")),
    ("core/size.js", include_str!("static/nona/core/size.js")),
    ("core/skills.js", include_str!("static/nona/core/skills.js")),
    ("core/summary.js", include_str!("static/nona/core/summary.js")),
    ("core/tools.js", include_str!("static/nona/core/tools.js")),
    ("core/view.js", include_str!("static/nona/core/view.js")),
    ("core/protocols/anthropic.js", include_str!("static/nona/core/protocols/anthropic.js")),
    ("core/protocols/openai.js", include_str!("static/nona/core/protocols/openai.js")),
    ("core/protocols/sse.js", include_str!("static/nona/core/protocols/sse.js")),
    ("runtime/agent.js", include_str!("static/nona/runtime/agent.js")),
    ("runtime/policy.js", include_str!("static/nona/runtime/policy.js")),
    ("runtime/store.js", include_str!("static/nona/runtime/store.js")),
    ("runtime/transport.js", include_str!("static/nona/runtime/transport.js")),
    ("ui/cards.js", include_str!("static/nona/ui/cards.js")),
    ("ui/chips.js", include_str!("static/nona/ui/chips.js")),
    ("ui/kit.js", include_str!("static/nona/ui/kit.js")),
    ("ui/launcher.js", include_str!("static/nona/ui/launcher.js")),
    ("ui/panel.js", include_str!("static/nona/ui/panel.js")),
    ("ui/settings.js", include_str!("static/nona/ui/settings.js")),
];

// ---- main / server loop ------------------------------------------------

fn main() {
    let port: u16 = std::env::var("WFSIM_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8787);
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
        eprintln!("wfsim-web: cannot bind {addr}: {e}");
        std::process::exit(1);
    });
    println!("wfsim-web listening on http://{addr}  (Ctrl-C to stop)");

    let connections = Arc::new(());
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                if Arc::strong_count(&connections) > 64 {
                    s.set_write_timeout(Some(std::time::Duration::from_millis(100))).ok();
                    let _ = respond(&mut s, "503 Service Unavailable", "text/plain", b"server busy");
                    continue;
                }
                let slot = Arc::clone(&connections);
                std::thread::spawn(move || {
                    if let Err(e) = handle(s) {
                        eprintln!("connection error: {e}");
                    }
                    drop(slot);
                });
            }
            Err(e) => eprintln!("accept error: {e}"),
        }
    }
}

// ---- minimal HTTP ------------------------------------------------------

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> std::io::Result<Option<Request>> {
    const HEADER_LIMIT: u64 = 32 * 1024;
    let mut reader = BufReader::new(stream).take(HEADER_LIMIT);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(None); // connection closed
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let invalid = |msg| std::io::Error::new(std::io::ErrorKind::InvalidData, msg);
    let mut length = None;
    let mut host = None;
    let mut origin = None;
    let mut cross_site = false;
    let mut content_type = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || !line.ends_with('\n') {
            return Err(invalid("incomplete or oversized headers"));
        }
        let line = line.trim_end();
        if line.is_empty() { break; }
        let (key, value) = line.split_once(':').ok_or_else(|| invalid("invalid header"))?;
        let value = value.trim();
        match key.to_ascii_lowercase().as_str() {
            "host" if host.replace(value.to_ascii_lowercase()).is_some() => return Err(invalid("duplicate host")),
            "origin" if origin.replace(value.to_ascii_lowercase()).is_some() => return Err(invalid("duplicate origin")),
            "content-length" => {
                let n = value.parse::<usize>().map_err(|_| invalid("invalid content length"))?;
                if n > 8 * 1024 * 1024 || length.replace(n).is_some() {
                    return Err(invalid("invalid or oversized body"));
                }
            }
            "content-type" => content_type = value.split(';').next().map(|s| s.trim().to_ascii_lowercase()),
            "transfer-encoding" => return Err(invalid("unsupported transfer encoding")),
            "sec-fetch-site" if value.eq_ignore_ascii_case("cross-site") => cross_site = true,
            _ => {}
        }
    }
    let port = stream.local_addr()?.port();
    let host = host.ok_or_else(|| invalid("missing host"))?;
    let local = ["localhost", "127.0.0.1"].iter().any(|name|
        host == format!("{name}:{port}") || (port == 80 && host == *name));
    if method == "POST" && origin.is_some() && content_type.as_deref() != Some("application/json") {
        return Err(invalid("expected JSON"));
    }
    if !local || origin.is_some_and(|value| value != format!("http://{host}"))
        || (cross_site && method != "GET") {
        return Err(invalid("local requests only"));
    }
    let mut body = vec![0; length.unwrap_or(0)];
    reader.into_inner().read_exact(&mut body)?;
    Ok(Some(Request { method, path, body }))
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn respond_json(stream: &mut TcpStream, value: &Value) -> std::io::Result<()> {
    respond(
        stream,
        if value.get("ok") == Some(&Value::Bool(false)) { "400 Bad Request" } else { "200 OK" },
        "application/json; charset=utf-8",
        value.to_string().as_bytes(),
    )
}

/// Serve a static asset (icon/image) with a long cache lifetime.
fn respond_asset(stream: &mut TcpStream, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: public, max-age=604800\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// 302 redirect (used as the /img wiki fallback when the local cache misses).
fn respond_redirect(stream: &mut TcpStream, location: &str) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(header.as_bytes())?;
    stream.flush()
}

// Polarity/damage icons are vendored (tiny, stable) so they load instantly —
// no more slow wiki `Special:FilePath` 302 redirects.
const POL_MADURAI: &[u8] = include_bytes!("static/pol/Madurai_Pol.svg");
const POL_NARAMON: &[u8] = include_bytes!("static/pol/Naramon_Pol.svg");
const POL_VAZARIN: &[u8] = include_bytes!("static/pol/Vazarin_Pol.svg");
const POL_UMBRA: &[u8] = include_bytes!("static/pol/Umbra_Pol.svg");
const POL_ZENURIK: &[u8] = include_bytes!("static/pol/Zenurik_Pol.svg");
const POL_UNAIRU: &[u8] = include_bytes!("static/pol/Unairu_Pol.svg");
const POL_PENJAGA: &[u8] = include_bytes!("static/pol/Penjaga_Pol.svg");
const POL_ANY: &[u8] = include_bytes!("static/pol/Any_Pol.png");
const PARTNER_BIUBIU: &[u8] = include_bytes!("static/partners/biubiu.png");

/// Serve a vendored polarity icon by filename.
fn pol_icon(file: &str) -> Option<(&'static [u8], &'static str)> {
    Some(match file {
        "Madurai_Pol.svg" => (POL_MADURAI, "image/svg+xml"),
        "Naramon_Pol.svg" => (POL_NARAMON, "image/svg+xml"),
        "Vazarin_Pol.svg" => (POL_VAZARIN, "image/svg+xml"),
        "Zenurik_Pol.svg" => (POL_ZENURIK, "image/svg+xml"),
        "Unairu_Pol.svg" => (POL_UNAIRU, "image/svg+xml"),
        "Penjaga_Pol.svg" => (POL_PENJAGA, "image/svg+xml"),
        "Umbra_Pol.svg" => (POL_UMBRA, "image/svg+xml"),
        "Any_Pol.png" => (POL_ANY, "image/png"),
        _ => return None,
    })
}

/// Serve a vendored partner icon by filename.
fn partner_icon(file: &str) -> Option<(&'static [u8], &'static str)> {
    Some(match file {
        "biubiu.png" => (PARTNER_BIUBIU, "image/png"),
        _ => return None,
    })
}

/// THE PUBLISHED BOARD, READ OFF DISK — `site/board*`, written by the scoring
/// bot and by `build_site_app.py`, never by this server.
///
/// SERVING THEM IS WHAT MAKES THE DEV SERVER THE SAME PAGE. Without these
/// paths a weapon page says nobody has submitted a build, the finder has
/// nothing to find and a board row cannot be opened — and the worse half is
/// silent: a board-dependent browser check pointed here PASSES, on a page
/// where the feature it checks was never drawn.
///
/// Read per request rather than embedded, because the bot rewrites these files
/// between builds and a stale copy compiled into the binary would be a second
/// source for rows that already have one.
fn board_response(stream: &mut TcpStream, path: &str) -> std::io::Result<()> {
    let rel = path.trim_start_matches('/');
    // One directory deep, `.json` only, and no segment that could climb: this
    // reads from the working tree, so the name decides which file is opened.
    let safe = rel.len() < 128
        && rel.ends_with(".json")
        && !rel.contains("..")
        && rel.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'));
    // A repo whose `site/` has never been generated is the ordinary case for a
    // fresh clone, and an empty board is a state the page already handles.
    let miss = |s: &mut TcpStream| respond(s, "404 Not Found", "text/plain; charset=utf-8", b"not found");
    if !safe {
        return miss(stream);
    }
    let file = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../site")).join(rel);
    match std::fs::read(&file) {
        Ok(bytes) => respond_asset(stream, "application/json; charset=utf-8", &bytes),
        Err(_) => miss(stream),
    }
}

/// Weapon/mod/arcane art: served from a local on-disk cache (web/cache/img/,
/// gitignored, pre-warmed by scripts/fetch_images.py) so it loads locally and
/// works offline, and DE art never has to be committed to the repo. A miss is
/// a 404: the name is our cache key, not a path any CDN knows, so the fix is
/// `python scripts/fetch_images.py`. `name` is a bare filename
/// (traversal-guarded).
fn img_response(stream: &mut TcpStream, name: &str) -> std::io::Result<()> {
    // Parentheses admit the wiki's evolution-icon names ("…(xWhite).png").
    let safe = !name.is_empty()
        && name.len() < 128
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '(' | ')'));
    // `IMG()` asks for `<cached name>.webp` — the form `ship_art` derives for
    // the static deployment. THE CACHE HOLDS WHAT WAS DOWNLOADED, so strip the
    // suffix to get the cached name back exactly, and let the header carry the
    // format: a browser reads Content-Type, not the extension, so the original
    // bytes render under the derived name and dev needs no derived files.
    let name = name.strip_suffix(".webp").unwrap_or(name);
    if safe {
        let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/cache/img"))
            .join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            let ct = if name.ends_with(".png") { "image/png" } else { "image/jpeg" };
            return respond_asset(stream, ct, &bytes);
        }
    }
    // Cache miss: wiki-hosted art (evolution icons) redirects to the wiki
    // file path, whose names are the wiki's own.
    if name.contains('(') {
        return respond_redirect(
            stream,
            &format!("https://wiki.warframe.com/w/Special:FilePath/{name}"),
        );
    }
    respond(stream, "404 Not Found", "text/plain; charset=utf-8", b"not cached: run scripts/fetch_images.py")
}

/// The pinned third-party files: the OCR runtime and models (`/ocr/`) and the
/// page's own libraries (`/lib/`), served from web/cache/<kind>/ (gitignored,
/// filled by scripts/fetch_ocr.py). Only a name its `web/<kind>/pins.json`
/// lists, or the licenses beside them, is ever read — the pin file is the allowlist.
const OCR_PINS: &str = include_str!("../ocr/pins.json");
const LIB_PINS: &str = include_str!("../lib/pins.json");

fn pinned_response(stream: &mut TcpStream, kind: &str, pins: &str, name: &str) -> std::io::Result<()> {
    let pinned = serde_json::from_str::<Value>(pins).ok().and_then(|v| {
        v["files"].as_array().map(|a| a.iter().any(|f| f["name"].as_str() == Some(name)))
    });
    if pinned == Some(true) || name == "LICENSES.txt" {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cache").join(kind).join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            let ct = match name.rsplit('.').next() {
                Some("js" | "mjs") => "text/javascript; charset=utf-8",
                Some("wasm") => "application/wasm",
                Some("txt") => "text/plain; charset=utf-8",
                _ => "application/octet-stream",
            };
            return respond_asset(stream, ct, &bytes);
        }
    }
    respond(stream, "404 Not Found", "text/plain; charset=utf-8", b"not cached: run scripts/fetch_ocr.py")
}

/// THE METHOD A PURE ENDPOINT ANSWERS, which `api()` in app.js matches: these
/// two are GET and every other one is a POST. `wfsim_webapi::route` owns the
/// paths; the method is this transport's, and a wrong one falls through.
const GET_ENDPOINTS: &[&str] = &["/api/meta", "/api/i18n"];

/// The same public release pointer as the deployed gateway; no caller input travels upstream.
fn cli_release_response(stream: &mut TcpStream) -> std::io::Result<()> {
    let fetched = std::process::Command::new("curl").args([
        "-q", "--fail", "--silent", "--max-time", "10", "--max-filesize", "65536",
        "https://wfsim-1388973035.cos.ap-shanghai.myqcloud.com/cli/latest.json",
    ]).output();
    if let Ok(out) = fetched {
        if out.status.success() && out.stdout.len() <= 65536
            && serde_json::from_slice::<Value>(&out.stdout).is_ok_and(|v| v["v"] == 1 && v["files"].is_object()) {
            return respond(stream, "200 OK", "application/json; charset=utf-8", &out.stdout);
        }
    }
    respond(stream, "502 Bad Gateway", "application/json", b"{\"ok\":false,\"error\":\"cli_manifest_unavailable\"}")
}

fn endpoint_method(path: &str) -> &'static str {
    if GET_ENDPOINTS.contains(&path) || path.starts_with("/api/i18n/") {
        "GET"
    } else {
        "POST"
    }
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let timeout = Some(std::time::Duration::from_secs(10));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    let req = match read_request(&stream) {
        Ok(Some(req)) => req,
        Ok(None) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData =>
            return respond(&mut stream, "400 Bad Request", "application/json", br#"{"ok":false,"error":"invalid request"}"#),
        Err(e) => return Err(e),
    };
    // Strip any query string.
    let path = req.path.split('?').next().unwrap_or("/");
    let body = if req.body.is_empty() { Value::Null } else {
        match serde_json::from_slice::<Value>(&req.body) {
            Ok(value) => value,
            Err(_) => return respond(&mut stream, "400 Bad Request", "application/json", br#"{"ok":false,"error":"invalid JSON"}"#),
        }
    };
    if req.method == endpoint_method(path) {
        if let Some(out) = wfsim_webapi::route(path, &body) {
            return respond_json(&mut stream, &out);
        }
    }

    match (req.method.as_str(), path) {
        ("GET", "/api/cli/latest") => cli_release_response(&mut stream),
        (_, "/api/cli/latest") => respond(&mut stream, "405 Method Not Allowed", "application/json", b"{\"ok\":false,\"error\":\"method\"}"),
        ("GET", "/api/region") => {
            let country = std::env::var("WFSIM_COUNTRY")
                .ok()
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()));
            let body = serde_json::json!({ "ok": true, "country": country });
            respond_json(&mut stream, &body)
        }
        (_, "/api/region") => respond(&mut stream, "405 Method Not Allowed", "application/json", b"{\"ok\":false,\"error\":\"method\"}"),
        ("GET", "/") => respond(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        ("GET", "/app.js") => respond(
            &mut stream,
            "200 OK",
            "text/javascript; charset=utf-8",
            APP_JS.as_bytes(),
        ),
        ("GET", "/warframe-dictionary.json") => respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            DICTIONARY_JSON,
        ),
        ("GET", "/warframe-drops.json") => respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            DROPS_JSON,
        ),
        ("GET", "/drops-planner.js") => respond(
            &mut stream,
            "200 OK",
            "text/javascript; charset=utf-8",
            DROPS_PLANNER_JS.as_bytes(),
        ),
        ("GET", "/style.css") => respond(&mut stream, "200 OK", "text/css; charset=utf-8", STYLE_CSS.as_bytes()),
        ("GET", "/logo.svg") => respond(&mut stream, "200 OK", "image/svg+xml", LOGO_SVG.as_bytes()),
        ("GET", "/nona.svg") => respond(&mut stream, "200 OK", "image/svg+xml", NONA_SVG.as_bytes()),
        ("POST", "/api/optimize") => respond_json(&mut stream, &optimize_start(&body)),
        ("POST", "/api/optimize/status") => respond_json(&mut stream, &optimize_status(&body)),
        ("POST", "/api/optimize/cancel") => respond_json(&mut stream, &optimize_cancel(&body)),
        ("GET", p) if p.starts_with("/nona/") => match NONA_FILES.iter().find(|(f, _)| *f == &p[6..]) {
            Some((_, body)) => respond(&mut stream, "200 OK", "text/javascript; charset=utf-8", body.as_bytes()),
            None => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found"),
        },
        ("GET", p) if p.starts_with("/pol/") => match pol_icon(&p[5..]) {
            Some((bytes, ct)) => respond_asset(&mut stream, ct, bytes),
            None => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found"),
        },
        ("GET", p) if p.starts_with("/partners/") => match partner_icon(&p[10..]) {
            Some((bytes, ct)) => respond_asset(&mut stream, ct, bytes),
            None => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found"),
        },
        ("GET", p) if p.starts_with("/img/") => img_response(&mut stream, &p[5..]),
        ("GET", p) if p.starts_with("/ocr/") => pinned_response(&mut stream, "ocr", OCR_PINS, &p[5..]),
        ("GET", p) if p.starts_with("/lib/") => pinned_response(&mut stream, "lib", LIB_PINS, &p[5..]),
        ("GET", p) if p == "/board.json" || p == "/board.meta.json" || p.starts_with("/board/") => {
            board_response(&mut stream, p)
        }
        (_, p) if p.starts_with("/api/") => {
            let known = wfsim_webapi::route_known(p)
                || matches!(p, "/api/optimize" | "/api/optimize/status" | "/api/optimize/cancel");
            if known {
                respond(&mut stream, "405 Method Not Allowed", "application/json", br#"{"ok":false,"error":"method"}"#)
            } else {
                respond(&mut stream, "404 Not Found", "application/json", br#"{"ok":false,"error":"unknown endpoint"}"#)
            }
        }
        // SPA fallback, DERIVED RATHER THAN LISTED. Every page path is a
        // client-side route, so serve the shell and let app.js's router
        // resolve it — which is what the static deployment does
        // (not_found_handling = single-page-application). Naming the routes
        // here instead makes each new shell page 404 until someone adds it,
        // on the server that is the only thing anyone develops against.
        //
        // A DOT MEANS A FILE. An asset this server does not have must still
        // 404, or a mistyped script tag arrives as HTML and fails somewhere
        // else entirely; a page path has no extension.
        ("GET", p) if !p.rsplit('/').next().unwrap_or("").contains('.') => {
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes())
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", b"not found"),
    }
}

// ---- /api/optimize job registry ----------------------------------------
//
// The search runs as a BACKGROUND JOB: POST /api/optimize validates the scope
// synchronously (bad input still fails fast — `parse_optimize`) and returns a
// `job_id`; a worker thread runs `run_optimize`, publishing live progress
// through the optimizer lib's `FunnelState`; the frontend polls POST
// /api/optimize/status and can POST /api/optimize/cancel. One job runs at a
// time — a single run already saturates every core via `evaluate_batch`, so a
// second concurrent run would only slow both down.

struct OptJob {
    id: u64,
    token: String,
    started: std::time::Instant,
    state: Arc<FunnelState>,
    /// "enumerating" → "running" → "done" | "cancelled" | "error".
    phase: Mutex<&'static str>,
    /// (candidates, jobs) — known once enumeration finishes.
    counts: Mutex<Option<(usize, usize)>>,
    /// The finished payload (exactly the old synchronous endpoint's JSON).
    /// A cancelled job still carries the last COMPLETED round's top-10 when
    /// at least one funnel round finished before the cancel.
    result: Mutex<Option<Value>>,
    builds: BuildStream,
}

impl OptJob {
    fn active(&self) -> bool {
        matches!(*self.phase.lock().unwrap(), "enumerating" | "running")
    }
}

fn opt_job_token(id: u64) -> String {
    static GENERATION: OnceLock<String> = OnceLock::new();
    let generation = GENERATION.get_or_init(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("system clock").as_nanos();
        format!("{:x}-{now:x}", std::process::id())
    });
    format!("{generation}-{id:x}")
}

fn opt_token_matches(expected: &str, request: &Value, required: bool) -> bool {
    match request.get("job_token") {
        Some(Value::String(given)) => given == expected,
        Some(_) => false,
        None => !required,
    }
}

fn opt_jobs() -> &'static Mutex<Vec<Arc<OptJob>>> {
    static J: OnceLock<Mutex<Vec<Arc<OptJob>>>> = OnceLock::new();
    J.get_or_init(|| Mutex::new(Vec::new()))
}

fn prune_opt_jobs(jobs: &mut Vec<Arc<OptJob>>) {
    while jobs.len() > 6 {
        match jobs.iter().position(|j| !j.active() && !j.builds.has_pending()) {
            Some(pos) => drop(jobs.remove(pos)),
            None => break,
        }
    }
}

/// Find a job by `id`, defaulting to the most recent one (lets the frontend
/// reattach after a page reload without persisting the id).
fn opt_job(v: &Value) -> Option<Arc<OptJob>> {
    let jobs = opt_jobs().lock().unwrap();
    match v.get("id").and_then(|x| x.as_u64()) {
        Some(id) => jobs.iter().find(|j| j.id == id).cloned(),
        None => jobs.last().cloned(),
    }
}

fn optimize_status(v: &Value) -> Value {
    let Some(j) = opt_job(v) else {
        return err_json("no such optimize job");
    };
    if !opt_token_matches(&j.token, v, v.get("builds_after").is_some()) {
        return err_json("optimization job no longer matches its captured token");
    }
    let phase = *j.phase.lock().unwrap();
    let counts = *j.counts.lock().unwrap();
    let mut out = funnel_status_json(&j.state, phase, counts, j.started.elapsed().as_secs_f64());
    out["job_id"] = json!(j.id);
    out["job_token"] = json!(j.token);
    if let Some(after) = v.get("builds_after").and_then(Value::as_u64) {
        out.as_object_mut().expect("status object").extend(j.builds.batch(after).as_object().expect("build batch").clone());
    }
    if let Some(r) = j.result.lock().unwrap().clone() {
        out["result"] = r;
    }
    out
}

fn optimize_cancel(v: &Value) -> Value {
    let Some(j) = opt_job(v) else {
        return err_json("no such optimize job");
    };
    if !opt_token_matches(&j.token, v, false) {
        return err_json("optimization job no longer matches its captured token");
    }
    // The flag is checked between funnel jobs AND inside enumeration (a
    // huge scope must stay cancellable); the worker flips the phase.
    j.state.cancel.store(true, Ordering::Relaxed);
    json!({ "ok": true, "job_id": j.id })
}

fn native_optimize_plan(v: &Value) -> Result<(wfsim_webapi::OptimizePlan, BuildStream), Value> {
    let mut request = v.clone();
    let collect = request.as_object_mut().and_then(|o| o.remove("__collect_builds"))
        .is_some_and(|value| value.as_bool() == Some(true));
    let plan = parse_optimize(&request)?;
    let builds = if collect { plan.build_stream() } else { BuildStream::default() };
    Ok((plan, builds))
}

fn optimize_start(v: &Value) -> Value {
    {
        let jobs = opt_jobs().lock().unwrap();
        if let Some(j) = jobs.iter().find(|j| j.active()) {
            return json!({
                "ok": false,
                "error": "an optimization is already running — cancel it or wait",
                "job_id": j.id,
            });
        }
    }
    let (plan, builds) = match native_optimize_plan(v) {
        Ok(p) => p,
        Err(e) => return e,
    };

    // ---- register the job and hand the heavy work to a worker thread ----
    static NEXT_JOB_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT_JOB_ID.fetch_add(1, Ordering::Relaxed);
    let job = Arc::new(OptJob {
        id,
        token: opt_job_token(id),
        started: std::time::Instant::now(),
        state: Arc::new(FunnelState::default()),
        phase: Mutex::new("enumerating"),
        counts: Mutex::new(None),
        result: Mutex::new(None),
        builds,
    });
    {
        let mut jobs = opt_jobs().lock().unwrap();
        jobs.push(job.clone());
        prune_opt_jobs(&mut jobs);
    }

    let worker = job.clone();
    std::thread::spawn(move || {
        // The enumeration/producer runs on THIS thread — it must yield to
        // interactive work just like the evaluation workers do.
        wfsim_optimizer::deprioritize_current_thread();
        let result = run_optimize(
            plan,
            &worker.state,
            |cands, jobs| {
                *worker.counts.lock().unwrap() = Some((cands, jobs));
                *worker.phase.lock().unwrap() = "running";
            },
            None, // native: the status endpoint polls FunnelState instead
        );
        let ok = result.get("ok").and_then(|x| x.as_bool()).unwrap_or(false);
        let cancelled = result.get("cancelled").and_then(|x| x.as_bool()).unwrap_or(false);
        *worker.result.lock().unwrap() = Some(result);
        *worker.phase.lock().unwrap() = if !ok {
            "error"
        } else if cancelled {
            "cancelled"
        } else {
            "done"
        };
    });

    json!({ "ok": true, "job_id": id, "job_token": job.token })
}

#[cfg(test)]
mod optimization_token_tests {
    use super::*;

    fn request() -> Value {
        let mods = ["serration", "split_chamber", "point_strike", "vital_sense",
            "infected_clip", "cryo_rounds", "fast_hands", "speed_trigger"];
        let marks: serde_json::Map<String, Value> = mods.iter().map(|id| ((*id).to_string(), json!("fixed"))).collect();
        json!({ "weapon": "acceltra_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 0.1, "runs": 1, "candidate_runs": 1, "finalists": 1,
            "strategy": "quick", "build_size": 8, "build_min": 8, "threads": 1,
            "mods": marks, "arcanes": { "primary_deadhead": "fixed" }, "modes": { "base": "fixed" } })
    }

    #[test]
    fn build_acknowledgements_require_the_captured_job_token() {
        assert!(opt_token_matches("current", &json!({ "job_token": "current", "builds_after": 128 }), true));
        assert!(!opt_token_matches("current", &json!({ "job_token": "previous", "builds_after": 128 }), true));
        assert!(!opt_token_matches("current", &json!({ "builds_after": 128 }), true));
        assert!(!opt_token_matches("current", &json!({ "job_token": null }), true));
    }

    #[test]
    fn legacy_status_is_read_only_and_explicit_tokens_still_match() {
        assert!(opt_token_matches("current", &json!({}), false));
        assert!(!opt_token_matches("current", &json!({ "job_token": "previous" }), false));
        assert_ne!(opt_job_token(1), opt_job_token(2));
    }

    #[test]
    fn native_capture_requires_an_explicit_transport_subscription() {
        let input = request();
        let expected = run_optimize(parse_optimize(&input).unwrap(), &FunnelState::default(), |_, _| {}, None);
        for flag in [None, Some(json!(false)), Some(json!("true")), Some(json!(true))] {
            let mut request = input.clone();
            let subscribed = flag.as_ref().is_some_and(|value| value.as_bool() == Some(true));
            if let Some(flag) = flag { request["__collect_builds"] = flag; }
            let (plan, builds) = native_optimize_plan(&request).unwrap();
            let result = run_optimize(plan, &FunnelState::default(), |_, _| {}, None);
            assert_eq!(result, expected, "subscription is not a fight input or a replay field");
            assert_eq!(builds.has_pending(), subscribed, "read-only callers owe no stream acknowledgement");
            assert!(result["results"].as_array().unwrap().iter().all(|row| row["replay"].get("__collect_builds").is_none()));
        }
    }

    #[test]
    fn finished_jobs_keep_pending_builds_until_they_are_acknowledged() {
        let mut request = request();
        request["__collect_builds"] = json!(true);
        let mut jobs = Vec::new();
        for id in 1..=7 {
            let (plan, builds) = native_optimize_plan(&request).unwrap();
            let state = Arc::new(FunnelState::default());
            let result = run_optimize(plan, &state, |_, _| {}, None);
            assert_eq!(result["ok"], true, "{result}");
            assert!(builds.has_pending(), "each completed search has a build to deliver");
            jobs.push(Arc::new(OptJob { id, token: opt_job_token(id), started: std::time::Instant::now(),
                state, phase: Mutex::new("done"), counts: Mutex::new(None),
                result: Mutex::new(Some(result)), builds }));
        }
        prune_opt_jobs(&mut jobs);
        assert_eq!(jobs.len(), 7, "the display history limit cannot discard unacknowledged builds");
        let first_id = jobs[0].id;
        let delivered = jobs[0].builds.batch(0);
        let cursor = delivered["builds_next"].as_u64().unwrap();
        jobs[0].builds.batch(cursor);
        assert!(!jobs[0].builds.has_pending());
        prune_opt_jobs(&mut jobs);
        assert_eq!(jobs.len(), 6);
        assert!(jobs.iter().all(|job| job.id != first_id && job.builds.has_pending()));

        jobs.push(Arc::new(OptJob { id: 99, token: opt_job_token(99), started: std::time::Instant::now(),
            state: Arc::new(FunnelState::default()), phase: Mutex::new("running"), counts: Mutex::new(None),
            result: Mutex::new(None), builds: BuildStream::default() }));
        prune_opt_jobs(&mut jobs);
        assert_eq!(jobs.len(), 7, "an active job remains even when its stream is empty");
    }
}
