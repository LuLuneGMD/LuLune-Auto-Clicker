//! Key <-> PC scan code (set 1) mapping. Scan codes name physical positions,
//! so injected keys and captured hotkeys do not depend on the keyboard layout,
//! and DirectInput/raw-input games see the same codes as from a keyboard.

use clicker_core::keys::Key;

/// (key, scan code, extended prefix E0)
const TABLE: &[(Key, u16, bool)] = &[
    (Key::Escape, 0x01, false),
    (Key::Digit1, 0x02, false),
    (Key::Digit2, 0x03, false),
    (Key::Digit3, 0x04, false),
    (Key::Digit4, 0x05, false),
    (Key::Digit5, 0x06, false),
    (Key::Digit6, 0x07, false),
    (Key::Digit7, 0x08, false),
    (Key::Digit8, 0x09, false),
    (Key::Digit9, 0x0A, false),
    (Key::Digit0, 0x0B, false),
    (Key::Minus, 0x0C, false),
    (Key::Equal, 0x0D, false),
    (Key::Backspace, 0x0E, false),
    (Key::Tab, 0x0F, false),
    (Key::KeyQ, 0x10, false),
    (Key::KeyW, 0x11, false),
    (Key::KeyE, 0x12, false),
    (Key::KeyR, 0x13, false),
    (Key::KeyT, 0x14, false),
    (Key::KeyY, 0x15, false),
    (Key::KeyU, 0x16, false),
    (Key::KeyI, 0x17, false),
    (Key::KeyO, 0x18, false),
    (Key::KeyP, 0x19, false),
    (Key::BracketLeft, 0x1A, false),
    (Key::BracketRight, 0x1B, false),
    (Key::Enter, 0x1C, false),
    (Key::ControlLeft, 0x1D, false),
    (Key::KeyA, 0x1E, false),
    (Key::KeyS, 0x1F, false),
    (Key::KeyD, 0x20, false),
    (Key::KeyF, 0x21, false),
    (Key::KeyG, 0x22, false),
    (Key::KeyH, 0x23, false),
    (Key::KeyJ, 0x24, false),
    (Key::KeyK, 0x25, false),
    (Key::KeyL, 0x26, false),
    (Key::Semicolon, 0x27, false),
    (Key::Quote, 0x28, false),
    (Key::Backquote, 0x29, false),
    (Key::ShiftLeft, 0x2A, false),
    (Key::Backslash, 0x2B, false),
    (Key::KeyZ, 0x2C, false),
    (Key::KeyX, 0x2D, false),
    (Key::KeyC, 0x2E, false),
    (Key::KeyV, 0x2F, false),
    (Key::KeyB, 0x30, false),
    (Key::KeyN, 0x31, false),
    (Key::KeyM, 0x32, false),
    (Key::Comma, 0x33, false),
    (Key::Period, 0x34, false),
    (Key::Slash, 0x35, false),
    (Key::ShiftRight, 0x36, false),
    (Key::NumpadMultiply, 0x37, false),
    (Key::AltLeft, 0x38, false),
    (Key::Space, 0x39, false),
    (Key::CapsLock, 0x3A, false),
    (Key::F1, 0x3B, false),
    (Key::F2, 0x3C, false),
    (Key::F3, 0x3D, false),
    (Key::F4, 0x3E, false),
    (Key::F5, 0x3F, false),
    (Key::F6, 0x40, false),
    (Key::F7, 0x41, false),
    (Key::F8, 0x42, false),
    (Key::F9, 0x43, false),
    (Key::F10, 0x44, false),
    (Key::NumLock, 0x45, true),
    (Key::Pause, 0x45, false),
    (Key::ScrollLock, 0x46, false),
    (Key::Numpad7, 0x47, false),
    (Key::Numpad8, 0x48, false),
    (Key::Numpad9, 0x49, false),
    (Key::NumpadSubtract, 0x4A, false),
    (Key::Numpad4, 0x4B, false),
    (Key::Numpad5, 0x4C, false),
    (Key::Numpad6, 0x4D, false),
    (Key::NumpadAdd, 0x4E, false),
    (Key::Numpad1, 0x4F, false),
    (Key::Numpad2, 0x50, false),
    (Key::Numpad3, 0x51, false),
    (Key::Numpad0, 0x52, false),
    (Key::NumpadDecimal, 0x53, false),
    (Key::IntlBackslash, 0x56, false),
    (Key::F11, 0x57, false),
    (Key::F12, 0x58, false),
    (Key::F13, 0x64, false),
    (Key::F14, 0x65, false),
    (Key::F15, 0x66, false),
    (Key::F16, 0x67, false),
    (Key::F17, 0x68, false),
    (Key::F18, 0x69, false),
    (Key::F19, 0x6A, false),
    (Key::F20, 0x6B, false),
    (Key::F21, 0x6C, false),
    (Key::F22, 0x6D, false),
    (Key::F23, 0x6E, false),
    (Key::F24, 0x76, false),
    (Key::NumpadEnter, 0x1C, true),
    (Key::ControlRight, 0x1D, true),
    (Key::NumpadDivide, 0x35, true),
    (Key::PrintScreen, 0x37, true),
    (Key::AltRight, 0x38, true),
    (Key::Home, 0x47, true),
    (Key::ArrowUp, 0x48, true),
    (Key::PageUp, 0x49, true),
    (Key::ArrowLeft, 0x4B, true),
    (Key::ArrowRight, 0x4D, true),
    (Key::End, 0x4F, true),
    (Key::ArrowDown, 0x50, true),
    (Key::PageDown, 0x51, true),
    (Key::Insert, 0x52, true),
    (Key::Delete, 0x53, true),
    (Key::MetaLeft, 0x5B, true),
    (Key::MetaRight, 0x5C, true),
    (Key::ContextMenu, 0x5D, true),
];

pub fn scan_code(key: Key) -> Option<(u16, bool)> {
    TABLE.iter().find(|(k, _, _)| *k == key).map(|(_, code, ext)| (*code, *ext))
}

pub fn key_from_scan(code: u16, extended: bool) -> Option<Key> {
    TABLE.iter().find(|(_, c, e)| *c == code && *e == extended).map(|(k, _, _)| *k)
}

/// Fallback for events that carry no scan code (some injected input).
pub fn key_from_vk(vk: u32) -> Option<Key> {
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x13 => Key::Pause,
        0x14 => Key::CapsLock,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::ArrowLeft,
        0x26 => Key::ArrowUp,
        0x27 => Key::ArrowRight,
        0x28 => Key::ArrowDown,
        0x2C => Key::PrintScreen,
        0x2D => Key::Insert,
        0x2E => Key::Delete,
        0x30..=0x39 => Key::ALL[Key::Digit0.index() + (vk - 0x30) as usize],
        0x41..=0x5A => Key::ALL[Key::KeyA.index() + (vk - 0x41) as usize],
        0x5B => Key::MetaLeft,
        0x5C => Key::MetaRight,
        0x5D => Key::ContextMenu,
        0x60..=0x69 => Key::ALL[Key::Numpad0.index() + (vk - 0x60) as usize],
        0x6A => Key::NumpadMultiply,
        0x6B => Key::NumpadAdd,
        0x6D => Key::NumpadSubtract,
        0x6E => Key::NumpadDecimal,
        0x6F => Key::NumpadDivide,
        0x70..=0x87 => Key::ALL[Key::F1.index() + (vk - 0x70) as usize],
        0x90 => Key::NumLock,
        0x91 => Key::ScrollLock,
        0xA0 => Key::ShiftLeft,
        0xA1 => Key::ShiftRight,
        0xA2 => Key::ControlLeft,
        0xA3 => Key::ControlRight,
        0xA4 => Key::AltLeft,
        0xA5 => Key::AltRight,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_keyboard_key_has_a_unique_scan_code() {
        let mut seen = std::collections::HashSet::new();
        for key in Key::ALL.iter().filter(|k| !k.is_mouse()) {
            let code = scan_code(*key).unwrap_or_else(|| panic!("{key} has no scan code"));
            assert!(seen.insert(code), "{key} duplicates {code:?}");
            assert_eq!(key_from_scan(code.0, code.1), Some(*key));
        }
    }

    #[test]
    fn virtual_key_fallback_covers_ranges() {
        assert_eq!(key_from_vk(0x41), Some(Key::KeyA));
        assert_eq!(key_from_vk(0x5A), Some(Key::KeyZ));
        assert_eq!(key_from_vk(0x35), Some(Key::Digit5));
        assert_eq!(key_from_vk(0x7B), Some(Key::F12));
        assert_eq!(key_from_vk(0x87), Some(Key::F24));
        assert_eq!(key_from_vk(0x64), Some(Key::Numpad4));
        assert_eq!(key_from_vk(0xFF), None);
    }
}
