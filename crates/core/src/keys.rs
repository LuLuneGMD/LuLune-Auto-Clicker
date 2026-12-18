//! Physical keys and mouse buttons, named after the W3C `KeyboardEvent.code`
//! values so the web UI can capture them directly (`event.code`).
//!
//! Codes name a *position* on the keyboard, not a character: `KeyQ` is the key
//! right of Tab on every layout (it prints "A" on AZERTY). That is what global
//! hotkeys and game input need.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! keys {
    ($($variant:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Key { $($variant),+ }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$variant),+];

            pub fn code(self) -> &'static str {
                match self { $(Key::$variant => stringify!($variant)),+ }
            }
        }
    };
}

keys! {
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM,
    KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24,
    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide, NumpadDecimal, NumpadEnter, NumLock,
    Escape, Tab, CapsLock, Space, Enter, Backspace, Insert, Delete, Home, End, PageUp, PageDown,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Minus, Equal, BracketLeft, BracketRight, Backslash, Semicolon, Quote, Backquote,
    Comma, Period, Slash, IntlBackslash,
    PrintScreen, ScrollLock, Pause, ContextMenu,
    ControlLeft, ControlRight, ShiftLeft, ShiftRight, AltLeft, AltRight, MetaLeft, MetaRight,
    MouseLeft, MouseRight, MouseMiddle, MouseBack, MouseForward,
}

/// Generic modifier, matching either the left or the right key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [Modifier::Ctrl, Modifier::Alt, Modifier::Shift, Modifier::Meta];

    pub fn bit(self) -> u8 {
        match self {
            Modifier::Ctrl => 1,
            Modifier::Alt => 2,
            Modifier::Shift => 4,
            Modifier::Meta => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Meta => "Meta",
        }
    }

    pub fn keys(self) -> [Key; 2] {
        match self {
            Modifier::Ctrl => [Key::ControlLeft, Key::ControlRight],
            Modifier::Alt => [Key::AltLeft, Key::AltRight],
            Modifier::Shift => [Key::ShiftLeft, Key::ShiftRight],
            Modifier::Meta => [Key::MetaLeft, Key::MetaRight],
        }
    }

    pub fn parse(text: &str) -> Option<Modifier> {
        match text.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "controlleft" | "controlright" => Some(Modifier::Ctrl),
            "alt" | "option" | "altleft" | "altright" => Some(Modifier::Alt),
            "shift" | "shiftleft" | "shiftright" => Some(Modifier::Shift),
            "meta" | "cmd" | "command" | "win" | "super" | "metaleft" | "metaright" => Some(Modifier::Meta),
            _ => None,
        }
    }
}

impl Key {
    pub const COUNT: usize = Key::ALL.len();

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    /// Case-insensitive lookup of a `KeyboardEvent.code` name.
    pub fn from_code(code: &str) -> Option<Key> {
        let code = code.trim();
        Key::ALL.iter().copied().find(|k| k.code().eq_ignore_ascii_case(code))
    }

    pub fn modifier(self) -> Option<Modifier> {
        match self {
            Key::ControlLeft | Key::ControlRight => Some(Modifier::Ctrl),
            Key::AltLeft | Key::AltRight => Some(Modifier::Alt),
            Key::ShiftLeft | Key::ShiftRight => Some(Modifier::Shift),
            Key::MetaLeft | Key::MetaRight => Some(Modifier::Meta),
            _ => None,
        }
    }

    pub fn is_mouse(self) -> bool {
        matches!(self, Key::MouseLeft | Key::MouseRight | Key::MouseMiddle | Key::MouseBack | Key::MouseForward)
    }

    /// Keys that type a letter, used for the "uppercase" option.
    pub fn is_letter(self) -> bool {
        (Key::KeyA as u8..=Key::KeyZ as u8).contains(&(self as u8))
    }

    /// Keys whose code is outside the main block and need the "extended" flag
    /// on Windows scan codes.
    pub fn is_extended(self) -> bool {
        matches!(
            self,
            Key::Insert
                | Key::Delete
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::NumpadEnter
                | Key::NumpadDivide
                | Key::ControlRight
                | Key::AltRight
                | Key::MetaLeft
                | Key::MetaRight
                | Key::ContextMenu
                | Key::PrintScreen
                | Key::NumLock
        )
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Key::from_code(&text).ok_or_else(|| serde::de::Error::custom(format!("unknown key `{text}`")))
    }
}

/// Set of keys currently held, one bit per [`Key`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeySet(u128);

const _: () = assert!(Key::COUNT <= 128);

impl KeySet {
    pub const EMPTY: KeySet = KeySet(0);

    #[inline]
    pub fn insert(&mut self, key: Key) -> bool {
        let bit = 1u128 << key.index();
        let fresh = self.0 & bit == 0;
        self.0 |= bit;
        fresh
    }

    #[inline]
    pub fn remove(&mut self, key: Key) -> bool {
        let bit = 1u128 << key.index();
        let held = self.0 & bit != 0;
        self.0 &= !bit;
        held
    }

    #[inline]
    pub fn contains(&self, key: Key) -> bool {
        self.0 & (1u128 << key.index()) != 0
    }

    pub fn clear(&mut self) {
        self.0 = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// Modifier bits (see [`Modifier::bit`]) held in this set.
    pub fn modifiers(&self) -> u8 {
        Modifier::ALL.iter().filter(|m| m.keys().iter().any(|k| self.contains(*k))).fold(0, |acc, m| acc | m.bit())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_round_trips_and_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for key in Key::ALL {
            assert!(seen.insert(key.code()));
            assert_eq!(Key::from_code(key.code()), Some(*key));
            assert_eq!(Key::from_code(&key.code().to_ascii_lowercase()), Some(*key));
        }
        assert_eq!(Key::from_code("Nope"), None);
    }

    #[test]
    fn key_set_tracks_modifiers_from_either_side() {
        let mut set = KeySet::EMPTY;
        assert!(set.insert(Key::ControlRight));
        assert!(!set.insert(Key::ControlRight));
        set.insert(Key::ShiftLeft);
        set.insert(Key::KeyA);
        assert_eq!(set.modifiers(), Modifier::Ctrl.bit() | Modifier::Shift.bit());
        assert!(set.remove(Key::ControlRight));
        assert!(!set.remove(Key::ControlRight));
        assert_eq!(set.modifiers(), Modifier::Shift.bit());
    }

    #[test]
    fn classification_helpers() {
        assert!(Key::MouseBack.is_mouse());
        assert!(!Key::KeyA.is_mouse());
        assert!(Key::KeyZ.is_letter() && !Key::Digit1.is_letter());
        assert_eq!(Key::AltRight.modifier(), Some(Modifier::Alt));
        assert!(Key::ArrowUp.is_extended() && !Key::KeyA.is_extended());
        assert_eq!(Modifier::parse("Cmd"), Some(Modifier::Meta));
    }
}
