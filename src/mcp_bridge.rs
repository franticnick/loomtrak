//! Loopback TCP bridge letting `loomtrak mcp --live` drive a running GUI session.
//!
//! Security model:
//! - Binds strictly to `127.0.0.1:0` (never exposed on LAN/network).
//! - Generates a per-session token stored in `<state_dir>/loomtrak/live-mcp.json`
//!   (mode `0600` on Unix) and rejects any request without a matching token.
//! - Removes the discovery file cleanly on shutdown.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::json::Json;

/// How long the bridge waits for the GUI worker to finish one tool call.
/// Heavy offline renders/exports can legitimately take much longer than the
/// old 15-second cap.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(180);

pub struct LiveMcpRequest {
    pub method: String,
    pub tool_name: Option<String>,
    pub arguments: Json,
    pub reply: Sender<Result<Json, String>>,
}

pub struct McpBridgeHandle {
    pub port: u16,
    pub token: String,
    pub discovery_path: Option<PathBuf>,
    pub rx: Receiver<LiveMcpRequest>,
    stop: Arc<AtomicBool>,
}

impl McpBridgeHandle {
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(p) = self.discovery_path.take() {
            let _ = fs::remove_file(p);
        }
    }

    /// Test-only handle fed through a plain channel (no sockets or discovery file).
    #[cfg(test)]
    pub(crate) fn test_pair() -> (Self, Sender<LiveMcpRequest>) {
        let (tx, rx) = mpsc::channel();
        (
            McpBridgeHandle {
                port: 0,
                token: String::new(),
                discovery_path: None,
                rx,
                stop: Arc::new(AtomicBool::new(false)),
            },
            tx,
        )
    }
}

impl Drop for McpBridgeHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn discovery_path() -> Option<PathBuf> {
    Some(crate::project::autosave_dir()?.join("live-mcp.json"))
}

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let mut x: u64 = (nanos as u64)
        ^ ((nanos >> 64) as u64).rotate_left(17)
        ^ pid.wrapping_mul(0x9E37_79B9_7F4A_7C15) as u64;
    let stack_addr = (&x as *const u64) as u64;
    x ^= stack_addr.rotate_left(29);
    // SplitMix64 to emit 32 hex chars of session entropy.
    let next = |s: &mut u64| -> u64 {
        *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let a = next(&mut x);
    let b = next(&mut x);
    format!("{a:016x}{b:016x}")
}

/// Start the loopback live MCP bridge and write its `live-mcp.json` discovery file.
pub fn start_bridge() -> Result<McpBridgeHandle, String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("live MCP bind failed: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("live MCP nonblocking failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("live MCP addr failed: {e}"))?
        .port();
    let token = generate_token();
    let disc_path = discovery_path();
    if let Some(p) = &disc_path {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = Json::obj(vec![
            ("port", Json::int(port as i64)),
            ("token", Json::str(&token)),
            ("pid", Json::int(std::process::id() as i64)),
        ])
        .to_json_string();
        let _ = crate::write_file_atomic_private(p, body.as_bytes());
    }

    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    let token_bg = token.clone();
    thread::spawn(move || {
        while !stop_bg.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let tx_c = tx.clone();
                    let tok_c = token_bg.clone();
                    thread::spawn(move || handle_client(stream, &tok_c, tx_c));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(_) => break,
            }
        }
    });

    Ok(McpBridgeHandle {
        port,
        token,
        discovery_path: disc_path,
        rx,
        stop,
    })
}

fn handle_client(stream: TcpStream, expected_token: &str, tx: Sender<LiveMcpRequest>) {
    // Keep the connection open while the agent is idle: `loomtrak mcp --live`
    // holds one persistent socket for the whole client session.
    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let Ok(writer_stream) = stream.try_clone() else {
        return;
    };
    let mut writer = writer_stream;
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let Ok(line) = line else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match Json::parse(trimmed) {
            Err(e) => Json::obj(vec![
                ("ok", Json::Bool(false)),
                ("error", Json::str(format!("invalid JSON: {e}"))),
            ]),
            Ok(req) => {
                let tok = req.get("token").and_then(Json::as_str).unwrap_or("");
                if tok != expected_token {
                    Json::obj(vec![
                        ("ok", Json::Bool(false)),
                        ("error", Json::str("unauthorized")),
                    ])
                } else {
                    let method = req
                        .get("method")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let tool_name = req.get("name").and_then(Json::as_str).map(str::to_string);
                    let arguments = req
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| Json::obj(vec![]));
                    let (reply_tx, reply_rx) = mpsc::channel();
                    if tx
                        .send(LiveMcpRequest {
                            method,
                            tool_name,
                            arguments,
                            reply: reply_tx,
                        })
                        .is_err()
                    {
                        Json::obj(vec![
                            ("ok", Json::Bool(false)),
                            ("error", Json::str("GUI closed")),
                        ])
                    } else {
                        match reply_rx.recv_timeout(REQUEST_TIMEOUT) {
                            Ok(Ok(val)) => {
                                Json::obj(vec![("ok", Json::Bool(true)), ("result", val)])
                            }
                            Ok(Err(e)) => {
                                Json::obj(vec![("ok", Json::Bool(false)), ("error", Json::str(e))])
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => Json::obj(vec![
                                ("ok", Json::Bool(false)),
                                ("error", Json::str("GUI timed out waiting for tool reply")),
                            ]),
                            Err(mpsc::RecvTimeoutError::Disconnected) => Json::obj(vec![
                                ("ok", Json::Bool(false)),
                                ("error", Json::str("GUI closed")),
                            ]),
                        }
                    }
                }
            }
        };
        if writeln!(writer, "{}", resp.to_json_string()).is_err() || writer.flush().is_err() {
            break;
        }
    }
}

/// Client used by `loomtrak mcp --live` to forward calls to the running GUI.
pub struct LiveMcpClient {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
    token: String,
}

impl LiveMcpClient {
    pub fn connect_default() -> Result<Self, String> {
        let p = discovery_path().ok_or("no OS state directory available")?;
        let text = fs::read_to_string(&p)
            .map_err(|_| "no running LoomTrak GUI found (missing live-mcp.json)".to_string())?;
        let info = Json::parse(&text).map_err(|e| format!("corrupt live-mcp.json: {e}"))?;
        let port = info
            .get("port")
            .and_then(Json::as_u64)
            .ok_or("missing port in live-mcp.json")? as u16;
        let token = info
            .get("token")
            .and_then(Json::as_str)
            .ok_or("missing token in live-mcp.json")?
            .to_string();
        Self::connect(port, token)
    }

    pub fn connect(port: u16, token: String) -> Result<Self, String> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .map_err(|e| format!("could not connect to running LoomTrak on :{port}: {e}"))?;
        let _ = stream.set_read_timeout(Some(REQUEST_TIMEOUT + Duration::from_secs(15)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
        let read_clone = stream
            .try_clone()
            .map_err(|e| format!("tcp clone failed: {e}"))?;
        Ok(Self {
            stream,
            reader: BufReader::new(read_clone),
            token,
        })
    }

    pub fn call(&mut self, method: &str, name: Option<&str>, args: Json) -> Result<Json, String> {
        let mut fields = vec![
            ("token", Json::str(&self.token)),
            ("method", Json::str(method)),
            ("arguments", args),
        ];
        if let Some(n) = name {
            fields.push(("name", Json::str(n)));
        }
        writeln!(self.stream, "{}", Json::obj(fields).to_json_string())
            .map_err(|e| format!("live MCP send failed: {e}"))?;
        self.stream
            .flush()
            .map_err(|e| format!("live MCP flush failed: {e}"))?;
        let mut line = String::new();
        let n = self
            .reader
            .read_line(&mut line)
            .map_err(|e| format!("live MCP recv failed: {e}"))?;
        if n == 0 {
            return Err("live LoomTrak GUI disconnected".into());
        }
        let resp = Json::parse(line.trim()).map_err(|e| format!("invalid live reply: {e}"))?;
        if resp.get("ok").and_then(Json::as_bool) == Some(true) {
            Ok(resp.get("result").cloned().unwrap_or(Json::Null))
        } else {
            Err(resp
                .get("error")
                .and_then(Json::as_str)
                .unwrap_or("live MCP error")
                .to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_roundtrips_authorized_request_and_rejects_bad_token() {
        let mut bridge = McpBridgeHandle {
            port: 0,
            token: String::new(),
            discovery_path: None,
            rx: mpsc::channel().1,
            stop: Arc::new(AtomicBool::new(false)),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = generate_token();
        assert_eq!(token.len(), 32);
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let tok_bg = token.clone();
        thread::spawn(move || {
            for _ in 0..2 {
                let (s, _) = listener.accept().unwrap();
                let _ = stop_bg.load(Ordering::Relaxed);
                let tx_c = tx.clone();
                let tok_c = tok_bg.clone();
                thread::spawn(move || handle_client(s, &tok_c, tx_c));
            }
        });
        bridge.port = port;
        bridge.token = token.clone();
        bridge.rx = rx;
        bridge.stop = stop;

        let mut bad = LiveMcpClient::connect(port, "wrong".into()).unwrap();
        assert!(bad.call("ping", None, Json::obj(vec![])).is_err());

        let worker = thread::spawn(move || {
            let mut client = LiveMcpClient::connect(port, token).unwrap();
            client.call("ping", None, Json::obj(vec![])).unwrap()
        });
        let req = bridge.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(req.method, "ping");
        req.reply
            .send(Ok(Json::obj(vec![("pong", Json::Bool(true))])))
            .unwrap();
        assert_eq!(
            worker.join().unwrap().get("pong").and_then(Json::as_bool),
            Some(true)
        );
        bridge.shutdown();
    }
}
