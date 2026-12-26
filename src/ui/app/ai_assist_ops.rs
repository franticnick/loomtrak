//! In-app AI Assist panel actions + live MCP bridge polling.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Instant;

use super::*;
use crate::agent_api::AgentSession;
use crate::ai_assist::{self, AiConfig, AiProgress, AiTurnResult, DiscoveredModel};
use crate::json::Json;

pub const AI_LOG_VISIBLE: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiTab {
    Chat,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiField {
    Prompt,
    BaseUrl,
    Model,
    ApiKey,
}

#[derive(Clone, Debug)]
pub struct AiChatEntry {
    pub role: &'static str, // "YOU", "AI", "TOOL", "ERR"
    pub text: String,
}

pub enum AiWorkerEvent {
    Progress(Box<AiProgress>),
    Turn(Box<Result<AiTurnResult, String>>),
    Discovered(Vec<DiscoveredModel>),
}

#[derive(Clone, Debug)]
pub struct AiAssistState {
    pub tab: AiTab,
    pub focus: AiField,
    pub prompt: String,
    pub scroll: usize,
    pub config: AiConfig,
    pub configured: bool,
    pub discovered: Vec<DiscoveredModel>,
    pub busy: bool,
    pub scanning: bool,
    pub started_at: Option<Instant>,
    pub progress: Option<AiProgress>,
    pub last_stats: Option<String>,
    pub live_tools_logged: bool,
    pub log: Vec<AiChatEntry>,
}

const AI_INTRO_CONFIGURED: &str = "Ask me to compose, edit patterns, switch scales, add LOOM3 acid, or analyze your mix. Every edit is 1-click undoable (Ctrl+Z).";
const AI_INTRO_SETUP: &str = "No AI is configured yet (LoomTrak works fully without it). Open SETTINGS to scan local AI (Ollama / llama.cpp / LM Studio) or enter a URL + API key. External agents can also use 'loomtrak mcp --live'.";

impl Default for AiAssistState {
    fn default() -> Self {
        let configured = AiConfig::is_configured_default();
        Self {
            tab: AiTab::Chat,
            focus: AiField::Prompt,
            prompt: String::new(),
            scroll: 0,
            config: AiConfig::load_default(),
            configured,
            discovered: Vec::new(),
            busy: false,
            scanning: false,
            started_at: None,
            progress: None,
            last_stats: None,
            live_tools_logged: false,
            log: vec![AiChatEntry {
                role: "AI",
                text: if configured {
                    AI_INTRO_CONFIGURED
                } else {
                    AI_INTRO_SETUP
                }
                .into(),
            }],
        }
    }
}

pub const AI_PROVIDER_PRESETS: [(&str, &str, &str); 4] = [
    ("Ollama", "http://127.0.0.1:11434/v1", "qwen2.5:7b"),
    ("llama.cpp", "http://127.0.0.1:8080/v1", "local-model"),
    ("LM Studio", "http://127.0.0.1:1234/v1", "local-model"),
    ("OpenAI", "https://api.openai.com/v1", "gpt-4o-mini"),
];

pub const AI_STARTER_PROMPTS: [&str; 3] = [
    "Create a 126 BPM C Minor acid bassline with drums",
    "Analyze my mix levels and suggest fixes",
    "Add a custom dark pentatonic scale and lock it",
];

impl App {
    /// Poll pending live MCP requests from `loomtrak mcp --live`.
    pub fn poll_mcp_bridge(&mut self) -> bool {
        let mut pending = Vec::new();
        if let Some(bridge) = self.mcp_bridge.as_ref() {
            while let Ok(req) = bridge.rx.try_recv() {
                pending.push(req);
            }
        }
        if pending.is_empty() {
            return false;
        }
        let mut changed = false;
        for req in pending {
            let reply = match req.method.as_str() {
                "ping" => Ok(Json::obj(vec![("pong", Json::Bool(true))])),
                "tools/call" => {
                    let name = req.tool_name.unwrap_or_default();
                    let is_read = matches!(
                        name.as_str(),
                        "get_song_summary"
                            | "list_scales"
                            | "list_instruments"
                            | "list_presets"
                            | "get_pattern"
                            | "get_matrix_orders"
                            | "get_master_fx"
                            | "analyze_audio"
                    );
                    let (before, res) = {
                        let eng = self.lock();
                        let before = eng.module.clone();
                        let mut session = AgentSession::new(before.clone());
                        let res = session.call_tool(&name, &req.arguments);
                        (before, res.map(|v| (v, session.module)))
                    };
                    match res {
                        Ok((val, updated)) => {
                            if !is_read {
                                {
                                    let mut eng = self.lock();
                                    eng.set_module(updated);
                                }
                                self.record_module_undo_labeled(before, "MCP edit");
                                self.clamp_all();
                                self.set_status(format!("MCP live: {name}"));
                                changed = true;
                            }
                            Ok(val)
                        }
                        Err(e) => Err(e),
                    }
                }
                other => Err(format!("unknown live MCP method: {other}")),
            };
            let _ = req.reply.send(reply);
        }
        changed
    }

    pub fn open_ai_assist(&mut self) {
        if matches!(self.dialog, Some(Dialog::AiAssist)) {
            self.dialog = None;
            return;
        }
        if !self.ai_state.config.base_url.starts_with("http") {
            self.ai_state.config = AiConfig::load_default();
        }
        if !self.ai_state.configured && AiConfig::is_configured_default() {
            self.ai_state.configured = true;
        }
        self.dialog = Some(Dialog::AiAssist);
        self.set_status(if self.ai_state.configured {
            "AI Assist (Ctrl+Shift+I) - Tab switches fields, Esc closes"
        } else {
            "AI Assist not configured - open SETTINGS to scan local AI or add an API key"
        });
    }

    pub fn ai_set_tab(&mut self, tab: AiTab) {
        self.ai_state.tab = tab;
        self.ai_state.focus = match tab {
            AiTab::Chat => AiField::Prompt,
            AiTab::Settings => AiField::BaseUrl,
        };
    }

    pub fn ai_focus_field(&mut self, field: AiField) {
        self.ai_state.focus = field;
    }

    pub fn ai_cycle_field(&mut self) {
        self.ai_state.focus = match self.ai_state.tab {
            AiTab::Chat => AiField::Prompt,
            AiTab::Settings => match self.ai_state.focus {
                AiField::BaseUrl => AiField::Model,
                AiField::Model => AiField::ApiKey,
                _ => AiField::BaseUrl,
            },
        };
    }

    pub(crate) fn ai_text_push(&mut self, ch: char) {
        match self.ai_state.focus {
            AiField::Prompt => {
                if self.ai_state.prompt.chars().count() < 240 {
                    self.ai_state.prompt.push(ch);
                }
            }
            AiField::BaseUrl => {
                if self.ai_state.config.base_url.chars().count() < 128 {
                    self.ai_state.config.base_url.push(ch);
                }
            }
            AiField::Model => {
                if self.ai_state.config.model.chars().count() < 80 {
                    self.ai_state.config.model.push(ch);
                }
            }
            AiField::ApiKey => {
                if self.ai_state.config.api_key.chars().count() < 160 {
                    self.ai_state.config.api_key.push(ch);
                }
            }
        }
    }

    pub(crate) fn ai_text_backspace(&mut self) {
        match self.ai_state.focus {
            AiField::Prompt => {
                self.ai_state.prompt.pop();
            }
            AiField::BaseUrl => {
                self.ai_state.config.base_url.pop();
            }
            AiField::Model => {
                self.ai_state.config.model.pop();
            }
            AiField::ApiKey => {
                self.ai_state.config.api_key.pop();
            }
        }
    }

    pub fn ai_apply_preset(&mut self, idx: usize) {
        if let Some((name, url, model)) = AI_PROVIDER_PRESETS.get(idx) {
            self.ai_state.config.base_url = (*url).to_string();
            self.ai_state.config.model = (*model).to_string();
            self.set_status(format!("AI preset: {name} ({url})"));
        }
    }

    pub fn ai_save_config(&mut self) {
        if let Some(path) = AiConfig::default_path() {
            match self.ai_state.config.save(&path) {
                Ok(()) => {
                    self.ai_state.configured = true;
                    self.set_status(format!("Saved AI settings to {}", path.display()));
                }
                Err(e) => self.set_status(format!("Failed to save AI settings: {e}")),
            }
        } else {
            self.set_status("No OS config directory available for AI settings");
        }
    }

    pub fn ai_clear_chat(&mut self) {
        self.ai_state.log.clear();
        self.ai_state.scroll = 0;
        self.ai_state.last_stats = None;
        self.ai_state.log.push(AiChatEntry {
            role: "AI",
            text: if self.ai_state.configured {
                "Chat cleared.".into()
            } else {
                AI_INTRO_SETUP.into()
            },
        });
    }

    pub fn ai_use_starter(&mut self, idx: usize) {
        if let Some(&prompt) = AI_STARTER_PROMPTS.get(idx) {
            self.ai_state.prompt = prompt.to_string();
            self.ai_state.focus = AiField::Prompt;
        }
    }

    pub fn ai_scan_local(&mut self) {
        if self.ai_state.scanning || self.ai_state.busy {
            return;
        }
        let (tx, rx): (mpsc::Sender<AiWorkerEvent>, Receiver<AiWorkerEvent>) = mpsc::channel();
        self.ai_rx = Some(rx);
        self.ai_state.scanning = true;
        self.set_status("Scanning local AI servers (Ollama, llama.cpp, LM Studio)...");
        thread::spawn(move || {
            let found = ai_assist::discover_local_models();
            let _ = tx.send(AiWorkerEvent::Discovered(found));
        });
    }

    pub fn ai_select_discovered(&mut self, idx: usize) {
        if let Some(m) = self.ai_state.discovered.get(idx).cloned() {
            self.ai_state.config.base_url = m.base_url;
            self.ai_state.config.model = m.model.clone();
            self.ai_state.configured = true;
            self.set_status(format!("Selected {} model: {}", m.provider, m.model));
        }
    }

    pub fn ai_send_prompt(&mut self) {
        if self.ai_state.busy {
            return;
        }
        let prompt = self.ai_state.prompt.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        let cfg = self.ai_state.config.clone();
        let module_snapshot = self.lock().module.clone();
        self.ai_state.log.push(AiChatEntry {
            role: "YOU",
            text: prompt.clone(),
        });
        self.ai_state.prompt.clear();
        self.ai_state.busy = true;
        self.ai_state.started_at = Some(Instant::now());
        self.ai_state.progress = Some(AiProgress {
            round: 1,
            max_rounds: ai_assist::MAX_TOOL_ROUNDS,
            phase: format!("Connecting to {}...", cfg.model.trim()),
            tokens: 0,
            tok_per_sec: 0.0,
            stream_text: String::new(),
            tool_entry: None,
        });
        self.ai_state.last_stats = None;
        self.ai_state.live_tools_logged = false;
        let (tx, rx) = mpsc::channel();
        self.ai_rx = Some(rx);
        thread::spawn(move || {
            let tx_prog = tx.clone();
            let res = ai_assist::run_prompt_with_progress(&cfg, module_snapshot, &prompt, |p| {
                let _ = tx_prog.send(AiWorkerEvent::Progress(Box::new(p)));
            });
            let _ = tx.send(AiWorkerEvent::Turn(Box::new(res)));
        });
        self.set_status("AI Assist working...");
    }

    /// Poll background AI Assist worker. Returns `true` when UI state changed.
    pub fn poll_ai_assist(&mut self) -> bool {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = self.ai_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        } else {
            return false;
        }
        if events.is_empty() && !disconnected {
            return false;
        }
        let mut clear_rx = disconnected;
        for ev in events {
            match ev {
                AiWorkerEvent::Progress(p) => {
                    if let Some(line) = p.tool_entry.clone() {
                        self.ai_state.live_tools_logged = true;
                        self.ai_state.log.push(AiChatEntry {
                            role: "TOOL",
                            text: line,
                        });
                    }
                    self.ai_state.progress = Some(*p);
                }
                AiWorkerEvent::Discovered(models) => {
                    clear_rx = true;
                    self.ai_state.scanning = false;
                    let count = models.len();
                    self.ai_state.discovered = models;
                    self.set_status(if count == 0 {
                        "No local AI servers found on :11434, :8080, or :1234"
                    } else {
                        "Found local AI model(s) - click one to select"
                    });
                }
                AiWorkerEvent::Turn(boxed) => {
                    clear_rx = true;
                    self.ai_state.busy = false;
                    self.ai_state.started_at = None;
                    self.ai_state.progress = None;
                    match *boxed {
                        Ok(turn) => {
                            if !self.ai_state.live_tools_logged {
                                for line in turn.tool_log {
                                    self.ai_state.log.push(AiChatEntry {
                                        role: "TOOL",
                                        text: line,
                                    });
                                }
                            }
                            self.ai_state.last_stats = Some(if turn.tokens > 0 {
                                if turn.tok_per_sec > 0.0 {
                                    format!(
                                        "{} tok | {:.1} tok/s | {:.1}s",
                                        turn.tokens, turn.tok_per_sec, turn.elapsed_secs
                                    )
                                } else {
                                    format!("{} tok | {:.1}s", turn.tokens, turn.elapsed_secs)
                                }
                            } else {
                                format!("{:.1}s", turn.elapsed_secs)
                            });
                            if let Some(updated) = turn.updated_module {
                                let before = {
                                    let mut eng = self.lock();
                                    let before = eng.module.clone();
                                    eng.set_module(updated);
                                    before
                                };
                                self.record_module_undo_labeled(before, "AI Assist");
                                self.clamp_all();
                            }
                            self.ai_state.log.push(AiChatEntry {
                                role: "AI",
                                text: turn.reply,
                            });
                            self.set_status("AI Assist finished (Ctrl+Z to undo edits)");
                        }
                        Err(e) => {
                            self.ai_state.log.push(AiChatEntry {
                                role: "ERR",
                                text: e.clone(),
                            });
                            self.set_status(format!("AI Assist error: {e}"));
                        }
                    }
                }
            }
        }
        if clear_rx {
            self.ai_rx = None;
            if self.ai_state.busy {
                self.ai_state.busy = false;
                self.ai_state.started_at = None;
                self.ai_state.progress = None;
                self.ai_state.log.push(AiChatEntry {
                    role: "ERR",
                    text: "AI worker stopped unexpectedly.".into(),
                });
            }
            self.ai_state.scanning = false;
        }
        true
    }
}
