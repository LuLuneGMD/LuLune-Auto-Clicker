//! Key <-> macOS virtual key codes (`kVK_*` from Carbon's Events.h). These
//! codes name physical positions, like the W3C codes we store.

use clicker_core::keys::Key;

const TABLE: &[(Key, u16)] = &[
    (Key::KeyA, 0x00),
    (Key::KeyS, 0x01),
    (Key::KeyD, 0x02),
    (Key::KeyF, 0x03),
    (Key::KeyH, 0x04),
    (Key::KeyG, 0x05),
    (Key::KeyZ, 0x06),
    (Key::KeyX, 0x07),
    (Key::KeyC, 0x08),
    (Key::KeyV, 0x09),
    (Key::IntlBackslash, 0x0A),
    (Key::KeyB, 0x0B),
    (Key::KeyQ, 0x0C),
    (Key::KeyW, 0x0D),
    (Key::KeyE, 0x0E),
    (Key::KeyR, 0x0F),
    (Key::KeyY, 0x10),
    (Key::KeyT, 0x11),
    (Key::Digit1, 0x12),
    (Key::Digit2, 0x13),
    (Key::Digit3, 0x14),
    (Key::Digit4, 0x15),
    (Key::Digit6, 0x16),
    (Key::Digit5, 0x17),
    (Key::Equal, 0x18),
    (Key::Digit9, 0x19),
    (Key::Digit7, 0x1A),
    (Key::Minus, 0x1B),
    (Key::Digit8, 0x1C),
    (Key::Digit0, 0x1D),
    (Key::BracketRight, 0x1E),
    (Key::KeyO, 0x1F),
    (Key::KeyU, 0x20),
    (Key::BracketLeft, 0x21),
    (Key::KeyI, 0x22),
    (Key::KeyP, 0x23),
    (Key::Enter, 0x24),
    (Key::KeyL, 0x25),
    (Key::KeyJ, 0x26),
    (Key::Quote, 0x27),
    (Key::KeyK, 0x28),
    (Key::Semicolon, 0x29),
    (Key::Backslash, 0x2A),
    (Key::Comma, 0x2B),
    (Key::Slash, 0x2C),
    (Key::KeyN, 0x2D),
    (Key::KeyM, 0x2E),
    (Key::Period, 0x2F),
    (Key::Tab, 0x30),
    (Key::Space, 0x31),
    (Key::Backquote, 0x32),
    (Key::Backspace, 0x33),
    (Key::Escape, 0x35),
    (Key::MetaRight, 0x36),
    (Key::MetaLeft, 0x37),
    (Key::ShiftLeft, 0x38),
    (Key::CapsLock, 0x39),
    (Key::AltLeft, 0x3A),
    (Key::ControlLeft, 0x3B),
    (Key::ShiftRight, 0x3C),
    (Key::AltRight, 0x3D),
    (Key::ControlRight, 0x3E),
    (Key::F17, 0x40),
    (Key::NumpadDecimal, 0x41),
    (Key::NumpadMultiply, 0x43),
    (Key::NumpadAdd, 0x45),
    (Key::NumLock, 0x47),
    (Key::NumpadDivide, 0x4B),
    (Key::NumpadEnter, 0x4C),
    (Key::NumpadSubtract, 0x4E),
    (Key::F18, 0x4F),
    (Key::F19, 0x50),
    (Key::Numpad0, 0x52),
    (Key::Numpad1, 0x53),
    (Key::Numpad2, 0x54),
    (Key::Numpad3, 0x55),
    (Key::Numpad4, 0x56),
    (Key::Numpad5, 0x57),
    (Key::Numpad6, 0x58),
    (Key::Numpad7, 0x59),
    (Key::F20, 0x5A),
    (Key::Numpad8, 0x5B),
    (Key::Numpad9, 0x5C),
    (Key::F5, 0x60),
    (Key::F6, 0x61),
    (Key::F7, 0x62),
    (Key::F3, 0x63),
    (Key::F8, 0x64),
    (Key::F9, 0x65),
    (Key::F11, 0x67),
    (Key::F13, 0x69),
    (Key::F16, 0x6A),
    (Key::F14, 0x6B),
    (Key::F10, 0x6D),
    (Key::ContextMenu, 0x6E),
    (Key::F12, 0x6F),
    (Key::F15, 0x71),
    (Key::Insert, 0x72),
    (Key::Home, 0x73),
    (Key::PageUp, 0x74),
    (Key::Delete, 0x75),
    (Key::F4, 0x76),
    (Key::End, 0x77),
    (Key::F2, 0x78),
    (Key::PageDown, 0x79),
    (Key::F1, 0x7A),
    (Key::ArrowLeft, 0x7B),
    (Key::ArrowRight, 0x7C),
    (Key::ArrowDown, 0x7D),
    (Key::ArrowUp, 0x7E),
];

pub fn key_code(key: Key) -> Option<u16> {
    TABLE.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
}

pub fn key_from_code(code: u16) -> Option<Key> {
    TABLE.iter().find(|(_, c)| *c == code).map(|(k, _)| *k)
}

/// Whether a modifier is down according to the flags of a flags-changed event,
/// or `None` if the key is not a modifier.
///
/// Keyboards set device bits (IOLLEvent.h `NX_DEVICE*KEYMASK`) that tell left
/// from right. Virtual keyboards and remote desktops may only set the general
/// flag, which then stands for the key that changed.
pub fn modifier_is_down(key: Key, flags: u64) -> Option<bool> {
    let (own, pair, general) = match key {
        Key::ControlLeft => (0x0001, 0x2001, 0x0004_0000),
        Key::ControlRight => (0x2000, 0x2001, 0x0004_0000),
        Key::ShiftLeft => (0x0002, 0x0006, 0x0002_0000),
        Key::ShiftRight => (0x0004, 0x0006, 0x0002_0000),
        Key::MetaLeft => (0x0008, 0x0018, 0x0010_0000),
        Key::MetaRight => (0x0010, 0x0018, 0x0010_0000),
        Key::AltLeft => (0x0020, 0x0060, 0x0008_0000),
        Key::AltRight => (0x0040, 0x0060, 0x0008_0000),
        Key::CapsLock => (0x0001_0000, 0x0001_0000, 0x0001_0000),
        _ => return None,
    };
    Some(if flags & pair != 0 { flags & own != 0 } else { flags & general != 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (key, code) in TABLE {
            assert!(seen.insert(*code), "{key} reuses {code:#x}");
            assert_eq!(key_from_code(*code), Some(*key));
        }
    }

    #[test]
    fn modifiers_are_read_from_device_bits_or_from_the_general_flag() {
        use Key::*;
        // A keyboard: both bits. Releasing left while right is held is a release.
        assert_eq!(modifier_is_down(ControlLeft, 0x0004_0001), Some(true));
        assert_eq!(modifier_is_down(ControlLeft, 0x0004_2000), Some(false));
        assert_eq!(modifier_is_down(ControlLeft, 0), Some(false));
        // A virtual keyboard: the general flag only.
        assert_eq!(modifier_is_down(ControlLeft, 0x0004_0000), Some(true));
        assert_eq!(modifier_is_down(ShiftRight, 0x0002_0000), Some(true));
        assert_eq!(modifier_is_down(KeyY, 0x0004_0000), None);
    }
}
