//! Shortcut yang bisa diganti pengguna dan disimpan di settings.json.
use eframe::egui::{Key, Modifiers};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Chord {
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Chord {
    pub(crate) const fn new(command: bool, shift: bool, alt: bool, key: Key) -> Self {
        Self { command, shift, alt, key }
    }
    pub(crate) fn modifiers(self) -> Modifiers {
        let mut m = Modifiers::NONE;
        if self.command { m |= Modifiers::COMMAND; }
        if self.shift { m |= Modifiers::SHIFT; }
        if self.alt { m |= Modifiers::ALT; }
        m
    }
    pub(crate) fn label(self) -> String {
        let mut parts = Vec::new();
        if self.command { parts.push("Ctrl".to_string()); }
        if self.alt { parts.push("Alt".to_string()); }
        if self.shift { parts.push("Shift".to_string()); }
        parts.push(match self.key {
            Key::Space => "Spasi".into(),
            Key::Delete => "Delete".into(),
            Key::Backspace => "Backspace".into(),
            Key::ArrowLeft => "←".into(),
            Key::ArrowRight => "→".into(),
            Key::ArrowUp => "↑".into(),
            Key::ArrowDown => "↓".into(),
            Key::Plus => "=".into(),
            Key::Minus => "-".into(),
            k => format!("{k:?}"),
        });
        parts.join("+")
    }
    pub(crate) fn encode(self) -> String {
        let mut parts = Vec::new();
        if self.command { parts.push("Ctrl"); }
        if self.alt { parts.push("Alt"); }
        if self.shift { parts.push("Shift"); }
        let key = format!("{:?}", self.key);
        parts.push(&key);
        parts.join("+")
    }
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let mut command = false;
        let mut shift = false;
        let mut alt = false;
        let mut key = None;
        for part in s.split('+') {
            match part.trim() {
                "Ctrl" | "Command" | "Cmd" => command = true,
                "Shift" => shift = true,
                "Alt" => alt = true,
                name => key = key_from_name(name),
            }
        }
        key.map(|key| Self::new(command, shift, alt, key))
    }
    pub(crate) fn from_event(modifiers: Modifiers, key: Key) -> Self {
        Self::new(modifiers.command, modifiers.shift, modifiers.alt, key)
    }
}

fn key_from_name(name: &str) -> Option<Key> {
    use Key::*;
    Some(match name {
        "A" => A, "B" => B, "C" => C, "D" => D, "E" => E, "F" => F, "G" => G,
        "H" => H, "I" => I, "J" => J, "K" => K, "L" => L, "M" => M, "N" => N,
        "O" => O, "P" => P, "Q" => Q, "R" => R, "S" => S, "T" => T, "U" => U,
        "V" => V, "W" => W, "X" => X, "Y" => Y, "Z" => Z,
        "Num0" | "0" => Num0, "Num1" | "1" => Num1, "Num2" | "2" => Num2,
        "Num3" | "3" => Num3, "Num4" | "4" => Num4, "Num5" | "5" => Num5,
        "Num6" | "6" => Num6, "Num7" | "7" => Num7, "Num8" | "8" => Num8,
        "Num9" | "9" => Num9,
        "Space" | "Spasi" => Space, "Enter" => Enter, "Tab" => Tab,
        "Delete" => Delete, "Backspace" => Backspace, "Escape" => Escape,
        "ArrowLeft" => ArrowLeft, "ArrowRight" => ArrowRight,
        "ArrowUp" => ArrowUp, "ArrowDown" => ArrowDown,
        "Home" => Home, "End" => End, "PageUp" => PageUp, "PageDown" => PageDown,
        "F1" => F1, "F2" => F2, "F3" => F3, "F4" => F4, "F5" => F5, "F6" => F6,
        "F7" => F7, "F8" => F8, "F9" => F9, "F10" => F10, "F11" => F11, "F12" => F12,
        "Minus" | "-" => Minus, "Plus" | "=" => Plus,
        "Comma" | "," => Comma, "Period" | "." => Period,
        "Slash" | "/" => Slash, "Backslash" | "\\" => Backslash,
        "Semicolon" | ";" => Semicolon, "Quote" | "'" => Quote,
        "OpenBracket" | "[" => OpenBracket, "CloseBracket" | "]" => CloseBracket,
        "Backtick" | "`" => Backtick,
        _ => return None,
    })
}

pub(crate) struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub default: Chord,
    pub aliases: &'static [Chord],
}

const fn plain(key: Key) -> Chord { Chord::new(false, false, false, key) }
const fn ctrl(key: Key) -> Chord { Chord::new(true, false, false, key) }

pub(crate) const ACTIONS: &[Action] = &[
    Action { id: "play", label: "Putar / jeda", default: plain(Key::Space), aliases: &[] },
    Action { id: "split", label: "Cut / potong klip", default: plain(Key::C), aliases: &[plain(Key::S), ctrl(Key::B)] },
    Action { id: "split_all", label: "Potong semua track", default: Chord::new(true, true, false, Key::B), aliases: &[] },
    Action { id: "blade", label: "Mode pisau / blade", default: plain(Key::B), aliases: &[] },
    Action { id: "select_mode", label: "Mode pilih", default: plain(Key::A), aliases: &[] },
    Action { id: "delete", label: "Hapus klip", default: plain(Key::D), aliases: &[plain(Key::Delete), plain(Key::Backspace)] },
    Action { id: "ripple_delete", label: "Hapus dan rapatkan", default: Chord::new(false, true, false, Key::Delete), aliases: &[Chord::new(true, true, false, Key::D)] },
    Action { id: "trim_start", label: "Buang kiri / ripple trim awal", default: plain(Key::Q), aliases: &[] },
    Action { id: "trim_end", label: "Buang kanan / ripple trim akhir", default: plain(Key::W), aliases: &[] },
    Action { id: "range_start", label: "Awal blok / titik masuk (in)", default: plain(Key::I), aliases: &[] },
    Action { id: "range_end", label: "Akhir blok / titik keluar (out)", default: plain(Key::O), aliases: &[Chord::new(false, true, false, Key::B)] },
    Action { id: "marker", label: "Penanda", default: plain(Key::M), aliases: &[] },
    Action { id: "pack", label: "Magnet track utama", default: plain(Key::P), aliases: &[] },
    Action { id: "snap", label: "Snap / tempel otomatis", default: plain(Key::N), aliases: &[] },
    Action { id: "text", label: "Tambah teks", default: plain(Key::T), aliases: &[ctrl(Key::T)] },
    Action { id: "duplicate", label: "Duplikat klip", default: ctrl(Key::D), aliases: &[] },
    Action { id: "group", label: "Klip gabungan", default: ctrl(Key::G), aliases: &[] },
    Action { id: "ungroup", label: "Pisah klip gabungan", default: Chord::new(true, true, false, Key::G), aliases: &[] },
    Action { id: "select_all", label: "Pilih semua klip", default: ctrl(Key::A), aliases: &[] },
    Action { id: "save", label: "Simpan proyek", default: ctrl(Key::S), aliases: &[] },
    Action { id: "import", label: "Impor media", default: ctrl(Key::I), aliases: &[] },
    Action { id: "export", label: "Ekspor video", default: ctrl(Key::E), aliases: &[] },
    Action { id: "undo", label: "Urungkan", default: ctrl(Key::Z), aliases: &[] },
    Action { id: "redo", label: "Ulangi", default: Chord::new(true, true, false, Key::Z), aliases: &[ctrl(Key::Y)] },
    Action { id: "frame_back", label: "Mundur satu frame", default: plain(Key::ArrowLeft), aliases: &[] },
    Action { id: "frame_forward", label: "Maju satu frame", default: plain(Key::ArrowRight), aliases: &[] },
    Action { id: "second_back", label: "Mundur satu detik", default: Chord::new(false, true, false, Key::ArrowLeft), aliases: &[] },
    Action { id: "second_forward", label: "Maju satu detik", default: Chord::new(false, true, false, Key::ArrowRight), aliases: &[] },
    Action { id: "home", label: "Ke awal proyek", default: plain(Key::Home), aliases: &[] },
    Action { id: "end", label: "Ke akhir proyek", default: plain(Key::End), aliases: &[] },
    Action { id: "zoom_in", label: "Perbesar timeline", default: ctrl(Key::Plus), aliases: &[] },
    Action { id: "zoom_out", label: "Perkecil timeline", default: ctrl(Key::Minus), aliases: &[] },
];

const RESERVED: &[(Chord, &str)] = &[
    (plain(Key::Escape), "Batal / lepas pilihan"),
];

pub(crate) fn chord_for(saved: &BTreeMap<String, String>, id: &str) -> Chord {
    let action = ACTIONS.iter().find(|a| a.id == id).expect("aksi shortcut dikenal");
    saved.get(id).and_then(|s| Chord::parse(s)).unwrap_or(action.default)
}

pub(crate) fn conflict(saved: &BTreeMap<String, String>, id: &str, chord: Chord) -> Option<&'static str> {
    if let Some(action) = ACTIONS.iter().find(|a| a.id != id && chord_for(saved, a.id) == chord) {
        return Some(action.label);
    }
    RESERVED.iter().find(|(c, _)| *c == chord).map(|(_, label)| *label)
}

pub(crate) fn alias_free(saved: &BTreeMap<String, String>, id: &str, chord: Chord) -> bool {
    conflict(saved, id, chord).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_aliases() {
        let saved = BTreeMap::new();
        assert_eq!(chord_for(&saved, "split"), plain(Key::C));
        assert_eq!(chord_for(&saved, "delete"), plain(Key::D));
        assert!(alias_free(&saved, "split", plain(Key::S)));
        assert!(alias_free(&saved, "delete", plain(Key::Delete)));
    }

    #[test]
    fn parse_round_trip_and_conflict() {
        let chord = Chord::parse("Ctrl+Shift+Z").unwrap();
        assert_eq!(chord.encode(), "Ctrl+Shift+Z");
        let saved = BTreeMap::new();
        assert_eq!(conflict(&saved, "undo", plain(Key::C)), Some("Cut / potong klip"));
        assert_eq!(conflict(&saved, "undo", plain(Key::P)), Some("Magnet track utama"));
        assert_eq!(chord_for(&saved, "blade"), plain(Key::B));
        assert_eq!(chord_for(&saved, "range_start"), plain(Key::I));
        assert_eq!(chord_for(&saved, "range_end"), plain(Key::O));
    }
}
