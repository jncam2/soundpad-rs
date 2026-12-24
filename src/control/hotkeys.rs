use crate::model::pad::HotkeyBinding;
use crate::model::project::Project;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyAction {
    Pad { page: usize, slot: usize },
    StopAllPads,
    StopAllPlaylists,
}

pub struct HotkeyController {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    id_map: HashMap<u32, HotkeyAction>,
    pub last_error: Option<String>,
}

impl HotkeyController {
    pub fn new() -> Self {
        let (manager, last_error) = match GlobalHotKeyManager::new() {
            Ok(m) => (Some(m), None),
            Err(e) => (None, Some(format!("Global hotkeys no disponibles: {}", e))),
        };
        Self {
            manager,
            registered: Vec::new(),
            id_map: HashMap::new(),
            last_error,
        }
    }

    pub fn rebuild_from_project(&mut self, project: &Project, enabled: bool) {
        let Some(mgr) = &self.manager else {
            return;
        };

        for hk in self.registered.drain(..) {
            let _ = mgr.unregister(hk);
        }
        self.id_map.clear();
        self.last_error = None;

        if !enabled {
            return;
        }

        let mut register_one = |binding: &HotkeyBinding, action: HotkeyAction| {
            if let Some(hk) = to_global_hotkey(binding) {
                if mgr.register(hk).is_ok() {
                    self.id_map.insert(hk.id(), action);
                    self.registered.push(hk);
                }
            }
        };

        for (p_idx, page) in project.pages.iter().enumerate() {
            for (s_idx, pad) in page.pads.iter().enumerate() {
                if let Some(hk) = &pad.hotkey {
                    register_one(
                        hk,
                        HotkeyAction::Pad {
                            page: p_idx,
                            slot: s_idx,
                        },
                    );
                }
            }
        }

        if let Some(hk) = &project.stop_all_hotkey {
            register_one(hk, HotkeyAction::StopAllPads);
        }
        if let Some(hk) = &project.stop_playlists_hotkey {
            register_one(hk, HotkeyAction::StopAllPlaylists);
        }
    }

    pub fn poll_events(&self) -> Vec<(HotkeyAction, bool)> {
        let mut out = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if let Some(action) = self.id_map.get(&ev.id) {
                let pressed = ev.state == HotKeyState::Pressed;
                out.push((action.clone(), pressed));
            }
        }
        out
    }
}

pub const AVAILABLE_HOTKEY_KEYS: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Digit1", "Digit2",
    "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Numpad1",
    "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9",
    "Numpad0", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyA", "KeyS", "KeyD", "KeyF", "KeyZ", "KeyX",
    "KeyC", "KeyV", "Space", "Escape",
];

fn to_global_hotkey(binding: &HotkeyBinding) -> Option<HotKey> {
    let code = parse_code(&binding.key)?;
    let mut mods = Modifiers::empty();
    if binding.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if binding.alt {
        mods |= Modifiers::ALT;
    }
    if binding.shift {
        mods |= Modifiers::SHIFT;
    }
    let opt_mods = if mods.is_empty() { None } else { Some(mods) };
    Some(HotKey::new(opt_mods, code))
}

fn parse_code(name: &str) -> Option<Code> {
    Some(match name {
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "Digit0" => Code::Digit0,
        "Digit1" => Code::Digit1,
        "Digit2" => Code::Digit2,
        "Digit3" => Code::Digit3,
        "Digit4" => Code::Digit4,
        "Digit5" => Code::Digit5,
        "Digit6" => Code::Digit6,
        "Digit7" => Code::Digit7,
        "Digit8" => Code::Digit8,
        "Digit9" => Code::Digit9,
        "Numpad0" => Code::Numpad0,
        "Numpad1" => Code::Numpad1,
        "Numpad2" => Code::Numpad2,
        "Numpad3" => Code::Numpad3,
        "Numpad4" => Code::Numpad4,
        "Numpad5" => Code::Numpad5,
        "Numpad6" => Code::Numpad6,
        "Numpad7" => Code::Numpad7,
        "Numpad8" => Code::Numpad8,
        "Numpad9" => Code::Numpad9,
        "KeyA" => Code::KeyA,
        "KeyB" => Code::KeyB,
        "KeyC" => Code::KeyC,
        "KeyD" => Code::KeyD,
        "KeyE" => Code::KeyE,
        "KeyF" => Code::KeyF,
        "KeyG" => Code::KeyG,
        "KeyH" => Code::KeyH,
        "KeyI" => Code::KeyI,
        "KeyJ" => Code::KeyJ,
        "KeyK" => Code::KeyK,
        "KeyL" => Code::KeyL,
        "KeyM" => Code::KeyM,
        "KeyN" => Code::KeyN,
        "KeyO" => Code::KeyO,
        "KeyP" => Code::KeyP,
        "KeyQ" => Code::KeyQ,
        "KeyR" => Code::KeyR,
        "KeyS" => Code::KeyS,
        "KeyT" => Code::KeyT,
        "KeyU" => Code::KeyU,
        "KeyV" => Code::KeyV,
        "KeyW" => Code::KeyW,
        "KeyX" => Code::KeyX,
        "KeyY" => Code::KeyY,
        "KeyZ" => Code::KeyZ,
        "Space" => Code::Space,
        "Escape" => Code::Escape,
        _ => return None,
    })
}
