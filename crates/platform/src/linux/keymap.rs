//! Key <-> Linux evdev codes (`linux/input-event-codes.h`). X11 keycodes are
//! the evdev code plus 8 on every modern X server (evdev and libinput drivers),
//! so one table serves X11 and Wayland, independent of the keyboard layout.

use clicker_core::keys::Key;
use clicker_core::settings::MouseButton;

pub const BTN_LEFT: u16 = 0x110;
pub const BTN_RIGHT: u16 = 0x111;
pub const BTN_MIDDLE: u16 = 0x112;
pub const BTN_SIDE: u16 = 0x113;
pub const BTN_EXTRA: u16 = 0x114;

const TABLE: &[(Key, u16)] = &[
    (Key::Escape, 1),
    (Key::Digit1, 2),
    (Key::Digit2, 3),
    (Key::Digit3, 4),
    (Key::Digit4, 5),
    (Key::Digit5, 6),
    (Key::Digit6, 7),
    (Key::Digit7, 8),
    (Key::Digit8, 9),
    (Key::Digit9, 10),
    (Key::Digit0, 11),
    (Key::Minus, 12),
    (Key::Equal, 13),
    (Key::Backspace, 14),
    (Key::Tab, 15),
    (Key::KeyQ, 16),
    (Key::KeyW, 17),
    (Key::KeyE, 18),
    (Key::KeyR, 19),
    (Key::KeyT, 20),
    (Key::KeyY, 21),
    (Key::KeyU, 22),
    (Key::KeyI, 23),
    (Key::KeyO, 24),
    (Key::KeyP, 25),
    (Key::BracketLeft, 26),
    (Key::BracketRight, 27),
    (Key::Enter, 28),
    (Key::ControlLeft, 29),
    (Key::KeyA, 30),
    (Key::KeyS, 31),
    (Key::KeyD, 32),
    (Key::KeyF, 33),
    (Key::KeyG, 34),
    (Key::KeyH, 35),
    (Key::KeyJ, 36),
    (Key::KeyK, 37),
    (Key::KeyL, 38),
    (Key::Semicolon, 39),
    (Key::Quote, 40),
    (Key::Backquote, 41),
    (Key::ShiftLeft, 42),
    (Key::Backslash, 43),
    (Key::KeyZ, 44),
    (Key::KeyX, 45),
    (Key::KeyC, 46),
    (Key::KeyV, 47),
    (Key::KeyB, 48),
    (Key::KeyN, 49),
    (Key::KeyM, 50),
    (Key::Comma, 51),
    (Key::Period, 52),
    (Key::Slash, 53),
    (Key::ShiftRight, 54),
    (Key::NumpadMultiply, 55),
    (Key::AltLeft, 56),
    (Key::Space, 57),
    (Key::CapsLock, 58),
    (Key::F1, 59),
    (Key::F2, 60),
    (Key::F3, 61),
    (Key::F4, 62),
    (Key::F5, 63),
    (Key::F6, 64),
    (Key::F7, 65),
    (Key::F8, 66),
    (Key::F9, 67),
    (Key::F10, 68),
    (Key::NumLock, 69),
    (Key::ScrollLock, 70),
    (Key::Numpad7, 71),
    (Key::Numpad8, 72),
    (Key::Numpad9, 73),
    (Key::NumpadSubtract, 74),
    (Key::Numpad4, 75),
    (Key::Numpad5, 76),
    (Key::Numpad6, 77),
    (Key::NumpadAdd, 78),
    (Key::Numpad1, 79),
    (Key::Numpad2, 80),
    (Key::Numpad3, 81),
    (Key::Numpad0, 82),
    (Key::NumpadDecimal, 83),
    (Key::IntlBackslash, 86),
    (Key::F11, 87),
    (Key::F12, 88),
    (Key::NumpadEnter, 96),
    (Key::ControlRight, 97),
    (Key::NumpadDivide, 98),
    (Key::PrintScreen, 99),
    (Key::AltRight, 100),
    (Key::Home, 102),
    (Key::ArrowUp, 103),
    (Key::PageUp, 104),
    (Key::ArrowLeft, 105),
    (Key::ArrowRight, 106),
    (Key::End, 107),
    (Key::ArrowDown, 108),
    (Key::PageDown, 109),
    (Key::Insert, 110),
    (Key::Delete, 111),
    (Key::Pause, 119),
    (Key::MetaLeft, 125),
    (Key::MetaRight, 126),
    (Key::ContextMenu, 127),
    (Key::F13, 183),
    (Key::F14, 184),
    (Key::F15, 185),
    (Key::F16, 186),
    (Key::F17, 187),
    (Key::F18, 188),
    (Key::F19, 189),
    (Key::F20, 190),
    (Key::F21, 191),
    (Key::F22, 192),
    (Key::F23, 193),
    (Key::F24, 194),
    (Key::MouseLeft, BTN_LEFT),
    (Key::MouseRight, BTN_RIGHT),
    (Key::MouseMiddle, BTN_MIDDLE),
    (Key::MouseBack, BTN_SIDE),
    (Key::MouseForward, BTN_EXTRA),
];

pub fn evdev_code(key: Key) -> Option<u16> {
    TABLE.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
}

pub fn key_from_evdev(code: u16) -> Option<Key> {
    TABLE.iter().find(|(_, c)| *c == code).map(|(k, _)| *k)
}

pub fn all_codes() -> impl Iterator<Item = u16> {
    TABLE.iter().map(|(_, c)| *c)
}

pub fn button_code(button: MouseButton) -> u16 {
    match button {
        MouseButton::Left => BTN_LEFT,
        MouseButton::Right => BTN_RIGHT,
        MouseButton::Middle => BTN_MIDDLE,
    }
}

/// X11 core pointer button numbers.
pub fn x11_button(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 1,
        MouseButton::Middle => 2,
        MouseButton::Right => 3,
    }
}

pub fn key_from_x11_button(button: u32) -> Option<Key> {
    Some(match button {
        1 => Key::MouseLeft,
        2 => Key::MouseMiddle,
        3 => Key::MouseRight,
        8 => Key::MouseBack,
        9 => Key::MouseForward,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_one_unique_code() {
        let mut seen = std::collections::HashSet::new();
        for key in Key::ALL {
            let code = evdev_code(*key).unwrap_or_else(|| panic!("{key} has no evdev code"));
            assert!(seen.insert(code));
            assert_eq!(key_from_evdev(code), Some(*key));
        }
        assert_eq!(key_from_x11_button(8), Some(Key::MouseBack));
        assert_eq!(key_from_x11_button(4), None, "wheel");
    }
}
