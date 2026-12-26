use crate::model::config::StreamerBotConfig;
use crossbeam_channel::{unbounded, Receiver, Sender};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A Streamer.bot Action fetched live via `GetActions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SbAction {
    pub id: String,
    pub name: String,
    pub group: String,
}

/// Commands received by SoundPad RS from the Local HTTP API (e.g., Streamer.bot "Fetch URL").
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteApiCommand {
    TriggerPad { page: usize, slot: usize },
    StopPad { page: usize, slot: usize },
    StopAllPads,
    StopAllPlaylists,
    StopAll,
    PlaylistPlay(usize),
    PlaylistTogglePause(usize),
    PlaylistStop(usize),
    PlaylistNext(usize),
    SetMainVolumeDb(f32),
    SetCueVolumeDb(f32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SbConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

enum WsWorkerCmd {
    Connect {
        host: String,
        port: u16,
        password: String,
    },
    Disconnect,
    FetchActions,
    DoAction {
        action_name: String,
        action_id: Option<String>,
        pad_name: String,
        page: usize,
        slot: usize,
        event: String,
    },
}

enum WsWorkerEvent {
    State(SbConnectionState),
    Actions(Vec<SbAction>),
}

pub struct StreamerBotController {
    // WebSocket client (SoundPad RS -> Streamer.bot)
    ws_cmd_tx: Sender<WsWorkerCmd>,
    ws_ev_rx: Receiver<WsWorkerEvent>,
    pub ws_state: SbConnectionState,
    pub actions: Vec<SbAction>,

    // Local HTTP API server (Streamer.bot -> SoundPad RS)
    http_stop: Option<Arc<AtomicBool>>,
    http_cmd_rx: Receiver<RemoteApiCommand>,
    http_cmd_tx: Sender<RemoteApiCommand>,
    pub http_running: bool,
    pub http_bound_port: u16,
    pub http_error: Option<String>,
}

impl StreamerBotController {
    pub fn new(cfg: &StreamerBotConfig) -> Self {
        let (ws_cmd_tx, ws_cmd_rx) = unbounded::<WsWorkerCmd>();
        let (ws_ev_tx, ws_ev_rx) = unbounded::<WsWorkerEvent>();
        let (http_cmd_tx, http_cmd_rx) = unbounded::<RemoteApiCommand>();

        thread::spawn(move || ws_client_loop(ws_cmd_rx, ws_ev_tx));

        let mut ctrl = Self {
            ws_cmd_tx,
            ws_ev_rx,
            ws_state: SbConnectionState::Disconnected,
            actions: Vec::new(),
            http_stop: None,
            http_cmd_rx,
            http_cmd_tx,
            http_running: false,
            http_bound_port: cfg.http_api_port,
            http_error: None,
        };

        if cfg.ws_enabled {
            ctrl.connect_ws(&cfg.ws_host, cfg.ws_port, &cfg.ws_password);
        }
        if cfg.http_api_enabled {
            ctrl.start_http_server(cfg.http_api_port);
        }
        ctrl
    }

    pub fn connect_ws(&mut self, host: &str, port: u16, password: &str) {
        self.ws_state = SbConnectionState::Connecting;
        let _ = self.ws_cmd_tx.send(WsWorkerCmd::Connect {
            host: host.trim().to_string(),
            port,
            password: password.to_string(),
        });
    }

    pub fn disconnect_ws(&mut self) {
        let _ = self.ws_cmd_tx.send(WsWorkerCmd::Disconnect);
        self.ws_state = SbConnectionState::Disconnected;
    }

    pub fn fetch_actions(&self) {
        let _ = self.ws_cmd_tx.send(WsWorkerCmd::FetchActions);
    }

    pub fn trigger_action(
        &self,
        action_name: &str,
        pad_name: &str,
        page: usize,
        slot: usize,
        event: &str,
    ) {
        if self.ws_state != SbConnectionState::Connected {
            return;
        }
        let action_id = self
            .actions
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(action_name) || a.id == action_name)
            .map(|a| a.id.clone());
        let resolved_name = self
            .actions
            .iter()
            .find(|a| a.id == action_name)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| action_name.to_string());
        let _ = self.ws_cmd_tx.send(WsWorkerCmd::DoAction {
            action_name: resolved_name,
            action_id,
            pad_name: pad_name.to_string(),
            page: page + 1,
            slot: slot + 1,
            event: event.to_string(),
        });
    }

    pub fn start_http_server(&mut self, port: u16) {
        self.stop_http_server();
        let addr = format!("127.0.0.1:{}", port);
        match TcpListener::bind(&addr) {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                let stop = Arc::new(AtomicBool::new(false));
                let stop_flag = stop.clone();
                let tx = self.http_cmd_tx.clone();
                thread::spawn(move || {
                    while !stop_flag.load(Ordering::Relaxed) {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                handle_http_connection(stream, &tx);
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(25));
                            }
                            Err(_) => {
                                thread::sleep(Duration::from_millis(50));
                            }
                        }
                    }
                });
                self.http_stop = Some(stop);
                self.http_running = true;
                self.http_bound_port = port;
                self.http_error = None;
            }
            Err(e) => {
                self.http_running = false;
                self.http_error = Some(format!("Puerto {} ocupado: {}", port, e));
            }
        }
    }

    pub fn stop_http_server(&mut self) {
        if let Some(flag) = self.http_stop.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.http_running = false;
        self.http_error = None;
    }

    /// Polls WebSocket status updates and incoming HTTP API commands.
    pub fn poll(&mut self) -> Vec<RemoteApiCommand> {
        while let Ok(ev) = self.ws_ev_rx.try_recv() {
            match ev {
                WsWorkerEvent::State(st) => self.ws_state = st,
                WsWorkerEvent::Actions(list) => self.actions = list,
            }
        }
        let mut cmds = Vec::new();
        while let Ok(c) = self.http_cmd_rx.try_recv() {
            cmds.push(c);
        }
        cmds
    }
}

impl Drop for StreamerBotController {
    fn drop(&mut self) {
        self.stop_http_server();
        let _ = self.ws_cmd_tx.send(WsWorkerCmd::Disconnect);
    }
}

// ==================== LOCAL HTTP API SERVER ====================

fn handle_http_connection(mut stream: TcpStream, tx: &Sender<RemoteApiCommand>) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    let mut buf = [0u8; 2048];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let path = first_line.split_whitespace().nth(1).unwrap_or("/");
    let clean_path = path.split('?').next().unwrap_or("/");

    let (status, body) = if clean_path == "/api/status" || clean_path == "/" {
        (
            "200 OK",
            format!(
                "{{\"ok\":true,\"app\":\"SoundPad RS\",\"version\":\"{}\"}}",
                env!("CARGO_PKG_VERSION")
            ),
        )
    } else if let Some(cmd) = parse_api_route(clean_path) {
        let _ = tx.send(cmd);
        ("200 OK", "{\"ok\":true}".to_string())
    } else {
        (
            "404 Not Found",
            "{\"ok\":false,\"error\":\"Unknown endpoint\"}".to_string(),
        )
    };

    let resp = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
}

/// Parses clean REST routes (1-based page/slot/playlist numbers for human-friendly Streamer.bot URLs!).
pub fn parse_api_route(path: &str) -> Option<RemoteApiCommand> {
    let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
    let s = if segs.first().copied() == Some("api") {
        &segs[1..]
    } else {
        &segs[..]
    };

    match s {
        ["pad", page_s, slot_s, "trigger"] => {
            let p = page_s.parse::<usize>().ok()?.saturating_sub(1);
            let sl = slot_s.parse::<usize>().ok()?.saturating_sub(1);
            Some(RemoteApiCommand::TriggerPad { page: p, slot: sl })
        }
        ["pad", page_s, slot_s, "stop"] => {
            let p = page_s.parse::<usize>().ok()?.saturating_sub(1);
            let sl = slot_s.parse::<usize>().ok()?.saturating_sub(1);
            Some(RemoteApiCommand::StopPad { page: p, slot: sl })
        }
        ["stop", "pads"] => Some(RemoteApiCommand::StopAllPads),
        ["stop", "playlists"] => Some(RemoteApiCommand::StopAllPlaylists),
        ["stop", "all"] => Some(RemoteApiCommand::StopAll),
        ["playlist", pl_s, "play"] => {
            let idx = pl_s.parse::<usize>().ok()?.saturating_sub(1).min(1);
            Some(RemoteApiCommand::PlaylistPlay(idx))
        }
        ["playlist", pl_s, "pause"] => {
            let idx = pl_s.parse::<usize>().ok()?.saturating_sub(1).min(1);
            Some(RemoteApiCommand::PlaylistTogglePause(idx))
        }
        ["playlist", pl_s, "stop"] => {
            let idx = pl_s.parse::<usize>().ok()?.saturating_sub(1).min(1);
            Some(RemoteApiCommand::PlaylistStop(idx))
        }
        ["playlist", pl_s, "next"] => {
            let idx = pl_s.parse::<usize>().ok()?.saturating_sub(1).min(1);
            Some(RemoteApiCommand::PlaylistNext(idx))
        }
        ["volume", "main", db_s] => {
            let db = db_s.parse::<f32>().ok()?.clamp(-60.0, 3.5);
            Some(RemoteApiCommand::SetMainVolumeDb(db))
        }
        ["volume", "cue", db_s] => {
            let db = db_s.parse::<f32>().ok()?.clamp(-60.0, 3.5);
            Some(RemoteApiCommand::SetCueVolumeDb(db))
        }
        _ => None,
    }
}

// ==================== PURE-RUST RFC 6455 WEBSOCKET CLIENT (STREAMER.BOT) ====================

fn ws_client_loop(cmd_rx: Receiver<WsWorkerCmd>, ev_tx: Sender<WsWorkerEvent>) {
    let mut stream: Option<TcpStream> = None;
    let mut saved_password = String::new();
    let mut read_buf: Vec<u8> = Vec::with_capacity(8192);

    loop {
        // 1. Drain commands from UI
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WsWorkerCmd::Connect {
                    host,
                    port,
                    password,
                } => {
                    stream = None;
                    read_buf.clear();
                    saved_password = password;
                    let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Connecting));
                    match ws_handshake(&host, port) {
                        Ok(s) => {
                            let _ = s.set_nonblocking(true);
                            stream = Some(s);
                            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Connected));
                            // Immediately request Actions list (works right away if no auth; re-requested after auth too)
                            if let Some(st) = &mut stream {
                                let _ = ws_send_text(
                                    st,
                                    "{\"request\":\"GetActions\",\"id\":\"sp_get_actions\"}",
                                );
                            }
                        }
                        Err(e) => {
                            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Error(e)));
                        }
                    }
                }
                WsWorkerCmd::Disconnect => {
                    if let Some(mut s) = stream.take() {
                        let _ = ws_send_frame(&mut s, 0x88, &[]);
                    }
                    read_buf.clear();
                    let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Disconnected));
                }
                WsWorkerCmd::FetchActions => {
                    if let Some(s) = &mut stream {
                        let _ = ws_send_text(
                            s,
                            "{\"request\":\"GetActions\",\"id\":\"sp_get_actions\"}",
                        );
                    }
                }
                WsWorkerCmd::DoAction {
                    action_name,
                    action_id,
                    pad_name,
                    page,
                    slot,
                    event,
                } => {
                    if let Some(s) = &mut stream {
                        let action_obj = if let Some(id) = action_id {
                            serde_json::json!({ "id": id, "name": action_name })
                        } else {
                            serde_json::json!({ "name": action_name })
                        };
                        let payload = serde_json::json!({
                            "request": "DoAction",
                            "id": "sp_do_action",
                            "action": action_obj,
                            "args": {
                                "padName": pad_name,
                                "page": page,
                                "slot": slot,
                                "event": event
                            }
                        });
                        if ws_send_text(s, &payload.to_string()).is_err() {
                            stream = None;
                            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Error(
                                "Conexión perdida con Streamer.bot".to_string(),
                            )));
                        }
                    }
                }
            }
        }

        // 2. Read incoming WebSocket frames from Streamer.bot
        let mut disconnect_err: Option<String> = None;
        if let Some(s) = &mut stream {
            let mut tmp = [0u8; 4096];
            loop {
                match s.read(&mut tmp) {
                    Ok(0) => {
                        disconnect_err = Some("Streamer.bot cerró la conexión".to_string());
                        break;
                    }
                    Ok(n) => read_buf.extend_from_slice(&tmp[..n]),
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => {
                        disconnect_err = Some(format!("Error WS: {}", e));
                        break;
                    }
                }
            }

            while let Some((opcode, payload)) = ws_try_parse_frame(&mut read_buf) {
                match opcode {
                    0x01 => {
                        if let Ok(txt) = String::from_utf8(payload) {
                            handle_sb_json_message(&txt, s, &saved_password, &ev_tx);
                        }
                    }
                    0x09 => {
                        // Ping -> Reply with Pong!
                        let _ = ws_send_frame(s, 0x8A, &payload);
                    }
                    0x08 => {
                        disconnect_err = Some("Desconectado por Streamer.bot".to_string());
                        break;
                    }
                    _ => {}
                }
            }
        }

        if let Some(err) = disconnect_err {
            stream = None;
            read_buf.clear();
            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Error(err)));
        }

        thread::sleep(Duration::from_millis(20));
    }
}

fn handle_sb_json_message(
    txt: &str,
    stream: &mut TcpStream,
    password: &str,
    ev_tx: &Sender<WsWorkerEvent>,
) {
    let Ok(val) = serde_json::from_str::<Value>(txt) else {
        return;
    };

    // Streamer.bot Hello with optional Challenge/Salt authentication
    if val.get("request").and_then(|v| v.as_str()) == Some("Hello") {
        if let Some(auth) = val.get("authentication") {
            let salt = auth.get("salt").and_then(|v| v.as_str()).unwrap_or("");
            let challenge = auth.get("challenge").and_then(|v| v.as_str()).unwrap_or("");
            if !salt.is_empty() && !challenge.is_empty() {
                let auth_str = compute_sb_auth(password, salt, challenge);
                let msg = serde_json::json!({
                    "request": "Authenticate",
                    "id": "sp_auth",
                    "authentication": auth_str
                });
                let _ = ws_send_text(stream, &msg.to_string());
                return;
            }
        }
        let _ = ws_send_text(stream, "{\"request\":\"GetActions\",\"id\":\"sp_get_actions\"}");
        return;
    }

    // Auth response
    if val.get("id").and_then(|v| v.as_str()) == Some("sp_auth") {
        if val.get("status").and_then(|v| v.as_str()) == Some("ok") {
            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Connected));
            let _ = ws_send_text(stream, "{\"request\":\"GetActions\",\"id\":\"sp_get_actions\"}");
        } else {
            let err = val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("Contraseña incorrecta")
                .to_string();
            let _ = ev_tx.send(WsWorkerEvent::State(SbConnectionState::Error(err)));
        }
        return;
    }

    // Actions list response
    if let Some(arr) = val.get("actions").and_then(|v| v.as_array()) {
        let mut list = Vec::with_capacity(arr.len());
        for a in arr {
            let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let group = a.get("group").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !name.is_empty() {
                list.push(SbAction { id, name, group });
            }
        }
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let _ = ev_tx.send(WsWorkerEvent::Actions(list));
    }
}

fn ws_handshake(host: &str, port: u16) -> Result<TcpStream, String> {
    let addr = format!("{}:{}", host, port);
    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| format!("No se pudo conectar a {}: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let key_b64 = base64_encode(b"SoundPadRS_WSKey");
    let req = format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        addr, key_b64
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Error enviando handshake: {}", e))?;

    let mut resp_bytes = Vec::new();
    let mut byte = [0u8; 1];
    while resp_bytes.len() < 4096 {
        stream
            .read_exact(&mut byte)
            .map_err(|e| format!("Error leyendo respuesta WS: {}", e))?;
        resp_bytes.push(byte[0]);
        if resp_bytes.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let resp_str = String::from_utf8_lossy(&resp_bytes);
    if !resp_str.contains("101") {
        return Err("El servidor no aceptó WebSocket (¿Streamer.bot WS está encendido?)".into());
    }
    Ok(stream)
}

fn ws_send_text(stream: &mut TcpStream, text: &str) -> std::io::Result<()> {
    ws_send_frame(stream, 0x81, text.as_bytes())
}

fn ws_send_frame(stream: &mut TcpStream, first_byte: u8, payload: &[u8]) -> std::io::Result<()> {
    let frame = ws_encode_client_frame(first_byte, payload);
    stream.write_all(&frame)
}

pub fn ws_encode_client_frame(first_byte: u8, payload: &[u8]) -> Vec<u8> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0xA55A_1234);
    let mask = nanos.to_be_bytes();
    let len = payload.len();
    let mut out = Vec::with_capacity(len + 14);
    out.push(first_byte);
    if len < 126 {
        out.push(0x80 | (len as u8));
    } else if len <= 65_535 {
        out.push(0x80 | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    for (i, &b) in payload.iter().enumerate() {
        out.push(b ^ mask[i % 4]);
    }
    out
}

fn ws_try_parse_frame(buf: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    if buf.len() < 2 {
        return None;
    }
    let opcode = buf[0] & 0x0F;
    let masked = (buf[1] & 0x80) != 0;
    let mut len = (buf[1] & 0x7F) as usize;
    let mut pos = 2usize;

    if len == 126 {
        if buf.len() < pos + 2 {
            return None;
        }
        len = u16::from_be_bytes([buf[pos], buf[pos + 1]]) as usize;
        pos += 2;
    } else if len == 127 {
        if buf.len() < pos + 8 {
            return None;
        }
        len = u64::from_be_bytes([
            buf[pos],
            buf[pos + 1],
            buf[pos + 2],
            buf[pos + 3],
            buf[pos + 4],
            buf[pos + 5],
            buf[pos + 6],
            buf[pos + 7],
        ]) as usize;
        pos += 8;
    }

    let mask = if masked {
        if buf.len() < pos + 4 {
            return None;
        }
        let m = [buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]];
        pos += 4;
        Some(m)
    } else {
        None
    };

    if buf.len() < pos + len {
        return None;
    }
    let mut payload = buf[pos..pos + len].to_vec();
    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }
    buf.drain(..pos + len);
    Some((opcode, payload))
}

// ==================== PURE-RUST SHA-256 & BASE64 (ZERO DEPS) ====================

pub fn compute_sb_auth(password: &str, salt: &str, challenge: &str) -> String {
    let secret = base64_encode(&sha256(format!("{}{}", password, salt).as_bytes()));
    base64_encode(&sha256(format!("{}{}", secret, challenge).as_bytes()))
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut digest = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_and_base64() {
        // Standard SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
        assert_eq!(base64_encode(b"SoundPad"), "U291bmRQYWQ=");
    }

    #[test]
    fn test_ws_frame_roundtrip() {
        let mut frame = ws_encode_client_frame(0x81, b"{\"request\":\"GetActions\"}");
        let (op, payload) = ws_try_parse_frame(&mut frame).unwrap();
        assert_eq!(op, 0x01);
        assert_eq!(payload, b"{\"request\":\"GetActions\"}");
        assert!(frame.is_empty());
    }

    #[test]
    fn test_parse_api_routes() {
        assert_eq!(
            parse_api_route("/api/pad/1/3/trigger"),
            Some(RemoteApiCommand::TriggerPad { page: 0, slot: 2 })
        );
        assert_eq!(
            parse_api_route("/api/stop/pads"),
            Some(RemoteApiCommand::StopAllPads)
        );
        assert_eq!(
            parse_api_route("/api/playlist/2/play"),
            Some(RemoteApiCommand::PlaylistPlay(1))
        );
        assert_eq!(
            parse_api_route("/api/volume/main/-12"),
            Some(RemoteApiCommand::SetMainVolumeDb(-12.0))
        );
        assert_eq!(parse_api_route("/api/invalid"), None);
    }
}
