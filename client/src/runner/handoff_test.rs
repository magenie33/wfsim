// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
};

fn read_request(stream: &TcpStream) -> Result<(String, Value)> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream);
    let mut header = String::new();
    reader.read_line(&mut header)?;
    let path = header
        .split_whitespace()
        .nth(1)
        .ok_or("missing path")?
        .to_owned();
    let mut length = 0;
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 {
            return Err("truncated request".into());
        }
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse()?;
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok((
        path,
        if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body)?
        },
    ))
}

struct FixtureEngine {
    delayed: AtomicBool,
    finished: mpsc::Sender<(String, Instant)>,
}

#[test]
fn next_pack_runs_and_is_saved_during_a_ten_second_sync() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("wfsim-sync-handoff-{}", state::random_hex(8)?));
    state::directory(&dir)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let mut config = Config {
        server: format!("http://{}", listener.local_addr()?),
        range: state::Range { min: 80, max: 80 },
        consent: Some(state::Consent {
            v: state::CONSENT_VERSION,
            at: state::timestamp(),
        }),
        ..Config::default()
    };
    config.save(&dir)?;
    let (finished, events) = mpsc::channel();
    let fixture = Arc::new(FixtureEngine {
        delayed: AtomicBool::new(false),
        finished,
    });
    let quit = Arc::new(AtomicBool::new(false));
    let worker = {
        let engine = fixture.clone();
        let quit = quit.clone();
        let dir = dir.clone();
        std::thread::spawn(move || {
            run_device(
                &dir,
                "0123456789abcdef01234567",
                quit,
                |_, _, _| Ok(engine.clone()),
                |engine, _, task, _| {
                    let deadline = Instant::now() + Duration::from_secs(20);
                    while !engine.delayed.load(Ordering::Acquire) {
                        if Instant::now() >= deadline {
                            return Err("refill never started".into());
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    let id = task["question"].as_str().unwrap().to_owned();
                    engine.finished.send((id, Instant::now()))?;
                    Ok(json!({"question":task["question"],"work":1,"score":1,"metric":"kpm"}))
                },
                || (0.0, 0.0, None),
            )
        })
    };
    let deadline = Instant::now() + Duration::from_secs(35);
    let mut grants = 0;
    let mut acknowledged = false;
    while !worker.is_finished() {
        assert!(Instant::now() < deadline, "runner did not finish");
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let (path, body) = read_request(&stream)?;
        let reply = match path.as_str() {
            "/release.json" => json!({"engine":"fixture"}),
            "/work.json" => json!({"open":1,"jitter_ms":0}),
            "/api/board/sync" => {
                let mut reply = json!({"ok":true,"pack_slots":3,"next_ms":0});
                if body["want_ms"].as_u64().unwrap() > 0 {
                    grants += 1;
                    let id = match grants {
                        1 => "a",
                        2 => "b",
                        3 => "c",
                        _ => panic!("unexpected grant request"),
                    };
                    if grants == 3 {
                        assert_eq!(body["held"].as_array().unwrap().len(), 2);
                        let began = Instant::now();
                        fixture.delayed.store(true, Ordering::Release);
                        let (a, done) = events.recv_timeout(Duration::from_secs(4))?;
                        let (b, next) = events.recv_timeout(Duration::from_secs(4))?;
                        assert_eq!((a.as_str(), b.as_str()), ("a", "b"));
                        assert!(next.duration_since(done) < Duration::from_secs(2));
                        let saved_until = Instant::now() + Duration::from_secs(2);
                        while pending(&dir)?.len() != 2 {
                            assert!(
                                Instant::now() < saved_until,
                                "both answers must be durable before the reply"
                            );
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        config.paused = true;
                        config.save(&dir)?;
                        std::thread::sleep(Duration::from_secs(10).saturating_sub(began.elapsed()));
                        // Only answers in this request can be acknowledged.
                        reply["taken"] = json!(["a"]);
                        eprintln!(
                            "buffered pack handoff {:?} during {:?} refill",
                            next.duration_since(done),
                            began.elapsed()
                        );
                    }
                    reply["pack"] = json!({"lease":id,"lease_ms":300000,"tasks":[{"question":id}]});
                } else {
                    assert!(
                        body["held"].as_array().unwrap().is_empty(),
                        "paused client retained a late grant"
                    );
                    let results = body["results"].as_array().unwrap();
                    if !results.is_empty() {
                        let ids: Vec<_> = results.iter().map(|r| r["question"].clone()).collect();
                        assert_eq!(ids, vec![json!("a"), json!("b")]);
                        assert!(results[0].get("pack_gap_ms").is_none());
                        assert!(results[1]["pack_gap_ms"].as_u64().unwrap() < 2000);
                        assert_eq!(results[1]["pack_slots"], 3);
                        reply["taken"] = json!(ids);
                        acknowledged = true;
                        quit.store(true, Ordering::Release);
                    }
                }
                reply
            }
            _ => panic!("unexpected path {path}"),
        };
        let bytes = serde_json::to_vec(&reply)?;
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len())?;
        stream.write_all(&bytes)?;
    }
    worker.join().expect("runner panicked")?;
    assert!(acknowledged && grants == 3);
    assert!(pending(&dir)?.is_empty());
    assert!(events.try_recv().is_err(), "late grant ran after pause");
    fs::remove_dir_all(dir)?;
    Ok(())
}
