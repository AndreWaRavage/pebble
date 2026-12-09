use serde::{Deserialize, Serialize};
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::{accept, Message};

pub const BRIDGE_PORT: u16 = 47291;

const EXT_MANIFEST: &str = include_str!("../extension/manifest.json");
const EXT_CONTENT_JS: &str = include_str!("../extension/content.js");
const EXT_ICON_SVG: &str = include_str!("../extension/icon.svg");

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BrowserPageState {
    pub site: String,
    pub focused: bool,
    pub video_page: bool,
    pub over_video: bool,
    pub typing: bool,
}

#[derive(Debug, Clone)]
pub struct BridgeSnapshot {
    pub connected: bool,
    pub state: BrowserPageState,
    pub last_seen: Option<Instant>,
}

impl Default for BridgeSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            state: BrowserPageState::default(),
            last_seen: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum BridgeCommand {
    Seek {
        direction: i32,
        custom_step: Option<f32>,
    },
    Fullscreen,
}

pub struct VideoBridge {
    snapshot: Arc<Mutex<BridgeSnapshot>>,
    cmd_tx: Arc<Mutex<Option<Sender<BridgeCommand>>>>,
}

impl VideoBridge {
    pub fn start() -> Arc<Self> {
        let snapshot = Arc::new(Mutex::new(BridgeSnapshot::default()));
        let cmd_tx: Arc<Mutex<Option<Sender<BridgeCommand>>>> = Arc::new(Mutex::new(None));

        let snap_clone = Arc::clone(&snapshot);
        let tx_clone = Arc::clone(&cmd_tx);

        thread::spawn(move || {
            let addr = format!("127.0.0.1:{}", BRIDGE_PORT);
            let Ok(listener) = TcpListener::bind(&addr) else {
                return;
            };

            for stream in listener.incoming().flatten() {
                let s_snap = Arc::clone(&snap_clone);
                let s_tx = Arc::clone(&tx_clone);
                thread::spawn(move || {
                    handle_client(stream, s_snap, s_tx);
                });
            }
        });

        Arc::new(Self { snapshot, cmd_tx })
    }

    pub fn is_connected(&self) -> bool {
        let guard = self.snapshot.lock().unwrap();
        if !guard.connected {
            return false;
        }
        guard
            .last_seen
            .map(|t| t.elapsed() < Duration::from_secs(5))
            .unwrap_or(false)
    }

    pub fn snapshot(&self) -> BridgeSnapshot {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn send_command(&self, cmd: BridgeCommand) {
        if let Some(tx) = self.cmd_tx.lock().unwrap().as_ref() {
            let _ = tx.send(cmd);
        }
    }

    /// Exports the embedded Chromium extension to Desktop/Pebble-Browser-Extension and returns its path.
    pub fn export_extension_folder() -> Result<PathBuf, String> {
        let base = dirs::desktop_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let target = base.join("Pebble-Browser-Extension");
        fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        fs::write(target.join("manifest.json"), EXT_MANIFEST).map_err(|e| e.to_string())?;
        fs::write(target.join("content.js"), EXT_CONTENT_JS).map_err(|e| e.to_string())?;
        fs::write(target.join("icon.svg"), EXT_ICON_SVG).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("explorer.exe")
            .arg(&target)
            .spawn();
        Ok(target)
    }
}

fn handle_client(
    stream: TcpStream,
    snapshot: Arc<Mutex<BridgeSnapshot>>,
    global_tx: Arc<Mutex<Option<Sender<BridgeCommand>>>>,
) {
    let Ok(mut ws) = accept(stream) else {
        return;
    };
    let _ = ws.get_mut().set_nonblocking(true);

    let (tx, rx): (Sender<BridgeCommand>, Receiver<BridgeCommand>) = mpsc::channel();
    *global_tx.lock().unwrap() = Some(tx);

    {
        let mut guard = snapshot.lock().unwrap();
        guard.connected = true;
        guard.last_seen = Some(Instant::now());
    }

    loop {
        // Flush outgoing commands
        while let Ok(cmd) = rx.try_recv() {
            if let Ok(json) = serde_json::to_string(&cmd) {
                if ws.send(Message::Text(json)).is_err() {
                    break;
                }
            }
        }

        match ws.read() {
            Ok(Message::Text(txt)) => {
                if let Ok(state) = serde_json::from_str::<BrowserPageState>(&txt) {
                    let mut guard = snapshot.lock().unwrap();
                    guard.connected = true;
                    guard.state = state;
                    guard.last_seen = Some(Instant::now());
                }
            }
            Ok(Message::Ping(p)) => {
                let _ = ws.send(Message::Pong(p));
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                thread::sleep(Duration::from_millis(8));
            }
            Err(_) => break,
        }
    }

    let mut guard = snapshot.lock().unwrap();
    guard.connected = false;
}
