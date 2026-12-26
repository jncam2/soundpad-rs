/// Hardware Media Keys poller (Next, Previous, Play/Pause, Stop) — ONLY active while the app window is focused!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKeyEvent {
    Next,
    Previous,
    PlayPause,
    Stop,
}

pub struct MediaKeysPoller {
    prev_down: [bool; 4],
}

impl MediaKeysPoller {
    pub fn new() -> Self {
        Self {
            prev_down: [false; 4],
        }
    }

    /// Polls hardware media keys with edge-detection so presses in other apps never leak into SoundPad RS.
    /// Returns events ONLY when `window_focused == true`.
    pub fn poll(&mut self, window_focused: bool) -> Vec<MediaKeyEvent> {
        let now = read_hardware_media_keys();
        let mut out = Vec::new();
        let mapping = [
            MediaKeyEvent::Next,
            MediaKeyEvent::Previous,
            MediaKeyEvent::Stop,
            MediaKeyEvent::PlayPause,
        ];
        for i in 0..4 {
            if now[i] && !self.prev_down[i] && window_focused {
                out.push(mapping[i]);
            }
            self.prev_down[i] = now[i];
        }
        out
    }
}

#[cfg(target_os = "windows")]
fn read_hardware_media_keys() -> [bool; 4] {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }
    const VK_MEDIA_NEXT_TRACK: i32 = 0xB0;
    const VK_MEDIA_PREV_TRACK: i32 = 0xB1;
    const VK_MEDIA_STOP: i32 = 0xB2;
    const VK_MEDIA_PLAY_PAUSE: i32 = 0xB3;

    // High bit (0x8000) indicates the key is currently held down.
    unsafe {
        [
            (GetAsyncKeyState(VK_MEDIA_NEXT_TRACK) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_MEDIA_PREV_TRACK) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_MEDIA_STOP) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_MEDIA_PLAY_PAUSE) as u16 & 0x8000) != 0,
        ]
    }
}

#[cfg(not(target_os = "windows"))]
fn read_hardware_media_keys() -> [bool; 4] {
    [false; 4]
}
