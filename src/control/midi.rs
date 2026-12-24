use crate::model::pad::{MidiBinding, MidiBindingKind};
use crossbeam_channel::{unbounded, Receiver, Sender};
use midir::{Ignore, MidiInput, MidiInputConnection};

#[derive(Debug, Clone, Copy)]
pub struct MidiEvent {
    pub binding: MidiBinding,
    pub pressed: bool,
}

pub struct MidiController {
    _conn: Option<MidiInputConnection<()>>,
    pub connected_port: Option<String>,
    pub available_ports: Vec<String>,
    tx: Sender<MidiEvent>,
    rx: Receiver<MidiEvent>,
    pub last_error: Option<String>,
}

impl MidiController {
    pub fn new(preferred_port: Option<&str>) -> Self {
        let (tx, rx) = unbounded();
        let mut ctrl = Self {
            _conn: None,
            connected_port: None,
            available_ports: Vec::new(),
            tx,
            rx,
            last_error: None,
        };
        ctrl.refresh_ports();
        if let Some(p) = preferred_port {
            ctrl.connect(Some(p));
        }
        ctrl
    }

    pub fn refresh_ports(&mut self) {
        self.available_ports.clear();
        if let Ok(midi_in) = MidiInput::new("soundpad-rs-scan") {
            for port in midi_in.ports() {
                if let Ok(name) = midi_in.port_name(&port) {
                    self.available_ports.push(name);
                }
            }
        }
    }

    pub fn connect(&mut self, port_name: Option<&str>) {
        self._conn = None;
        self.connected_port = None;
        self.last_error = None;

        let Some(target) = port_name else {
            return;
        };

        let mut midi_in = match MidiInput::new("soundpad-rs-in") {
            Ok(m) => m,
            Err(e) => {
                self.last_error = Some(format!("Error MIDI: {}", e));
                return;
            }
        };
        midi_in.ignore(Ignore::Sysex | Ignore::Time | Ignore::ActiveSense);

        let port = midi_in
            .ports()
            .into_iter()
            .find(|p| midi_in.port_name(p).ok().as_deref() == Some(target));

        let Some(port) = port else {
            self.last_error = Some(format!("Puerto MIDI '{}' no encontrado", target));
            return;
        };

        let tx = self.tx.clone();
        match midi_in.connect(
            &port,
            "soundpad-rs-listener",
            move |_stamp, msg, _| {
                if msg.len() < 3 {
                    return;
                }
                let status = msg[0] & 0xF0;
                let channel = msg[0] & 0x0F;
                let data1 = msg[1];
                let data2 = msg[2];

                match status {
                    0x90 => {
                        let _ = tx.send(MidiEvent {
                            binding: MidiBinding {
                                channel,
                                kind: MidiBindingKind::Note(data1),
                            },
                            pressed: data2 > 0,
                        });
                    }
                    0x80 => {
                        let _ = tx.send(MidiEvent {
                            binding: MidiBinding {
                                channel,
                                kind: MidiBindingKind::Note(data1),
                            },
                            pressed: false,
                        });
                    }
                    0xB0 => {
                        let _ = tx.send(MidiEvent {
                            binding: MidiBinding {
                                channel,
                                kind: MidiBindingKind::ControlChange(data1),
                            },
                            pressed: data2 >= 64,
                        });
                    }
                    _ => {}
                }
            },
            (),
        ) {
            Ok(conn) => {
                self._conn = Some(conn);
                self.connected_port = Some(target.to_string());
            }
            Err(e) => {
                self.last_error = Some(format!("Error conectando MIDI: {}", e));
            }
        }
    }

    pub fn poll_events(&self) -> Vec<MidiEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}
