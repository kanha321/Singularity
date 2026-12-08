/// Resolved USB HID Usage Page `0x07` mapping from a Linux evdev keycode (`KEY_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidKey {
    /// Standard HID key usage code (`0x04..=0x65`).
    Usage(u8),
    /// HID modifier bitmask (`bit0=LCtrl..bit7=RGui`).
    ModifierBit(u8),
}

/// Maps a Linux `<linux/input-event-codes.h>` keycode into its USB HID Usage Page `0x07` representation.
pub fn evdev_to_hid_usage(code: u32) -> Option<HidKey> {
    let usage = match code {
        29 => return Some(HidKey::ModifierBit(1 << 0)), // KEY_LEFTCTRL
        42 => return Some(HidKey::ModifierBit(1 << 1)), // KEY_LEFTSHIFT
        56 => return Some(HidKey::ModifierBit(1 << 2)), // KEY_LEFTALT
        125 => return Some(HidKey::ModifierBit(1 << 3)), // KEY_LEFTMETA
        97 => return Some(HidKey::ModifierBit(1 << 4)), // KEY_RIGHTCTRL
        54 => return Some(HidKey::ModifierBit(1 << 5)), // KEY_RIGHTSHIFT
        100 => return Some(HidKey::ModifierBit(1 << 6)), // KEY_RIGHTALT
        126 => return Some(HidKey::ModifierBit(1 << 7)), // KEY_RIGHTMETA
        30 => 0x04, 48 => 0x05, 46 => 0x06, 32 => 0x07, 18 => 0x08, 33 => 0x09, // A..F
        34 => 0x0A, 35 => 0x0B, 23 => 0x0C, 36 => 0x0D, 37 => 0x0E, 38 => 0x0F, // G..L
        50 => 0x10, 49 => 0x11, 24 => 0x12, 25 => 0x13, 16 => 0x14, 19 => 0x15, // M..R
        31 => 0x16, 20 => 0x17, 22 => 0x18, 47 => 0x19, 17 => 0x1A, 45 => 0x1B, // S..X
        21 => 0x1C, 44 => 0x1D, // Y..Z
        2 => 0x1E, 3 => 0x1F, 4 => 0x20, 5 => 0x21, 6 => 0x22, // 1..5
        7 => 0x23, 8 => 0x24, 9 => 0x25, 10 => 0x26, 11 => 0x27, // 6..0
        28 => 0x28, 1 => 0x29, 14 => 0x2A, 15 => 0x2B, 57 => 0x2C, // Enter, Esc, Bksp, Tab, Space
        12 => 0x2D, 13 => 0x2E, 26 => 0x2F, 27 => 0x30, 43 => 0x31, // -, =, [, ], \
        39 => 0x33, 40 => 0x34, 41 => 0x35, 51 => 0x36, 52 => 0x37, 53 => 0x38, // ;, ', `, ,, ., /
        58 => 0x39, // CapsLock
        59 => 0x3A, 60 => 0x3B, 61 => 0x3C, 62 => 0x3D, 63 => 0x3E, 64 => 0x3F, // F1..F6
        65 => 0x40, 66 => 0x41, 67 => 0x42, 68 => 0x43, 87 => 0x44, 88 => 0x45, // F7..F12
        99 => 0x46, 70 => 0x47, 119 => 0x48, 110 => 0x49, 102 => 0x4A, 104 => 0x4B, // SysRq, ScrLk, Pause, Ins, Home, PgUp
        111 => 0x4C, 107 => 0x4D, 109 => 0x4E, 106 => 0x4F, 105 => 0x50, 108 => 0x51, 103 => 0x52, // Del, End, PgDn, Arrows
        69 => 0x53, 98 => 0x54, 55 => 0x55, 74 => 0x56, 78 => 0x57, 96 => 0x58, // NumLk, KP /, *, -, +, Enter
        79 => 0x59, 80 => 0x5A, 81 => 0x5B, 75 => 0x5C, 76 => 0x5D, 77 => 0x5E, // KP 1..6
        71 => 0x5F, 72 => 0x60, 73 => 0x61, 82 => 0x62, 83 => 0x63, // KP 7..0, .
        86 => 0x64, 127 | 139 => 0x65, // 102ND, Compose/Menu
        _ => return None,
    };
    Some(HidKey::Usage(usage))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_alphanumeric_navigation_and_modifier_codes() {
        assert_eq!(evdev_to_hid_usage(30), Some(HidKey::Usage(0x04))); // A
        assert_eq!(evdev_to_hid_usage(23), Some(HidKey::Usage(0x0C))); // I
        assert_eq!(evdev_to_hid_usage(28), Some(HidKey::Usage(0x28))); // Enter
        assert_eq!(evdev_to_hid_usage(103), Some(HidKey::Usage(0x52))); // Up
        assert_eq!(evdev_to_hid_usage(125), Some(HidKey::ModifierBit(0x08))); // LeftMeta
        assert_eq!(evdev_to_hid_usage(56), Some(HidKey::ModifierBit(0x04))); // LeftAlt
        assert_eq!(evdev_to_hid_usage(999), None);
    }
}
