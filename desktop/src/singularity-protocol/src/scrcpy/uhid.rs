use byteorder::{BigEndian, ByteOrder};

pub const TYPE_UHID_CREATE: u8 = 12;
pub const TYPE_UHID_INPUT: u8 = 13;
pub const TYPE_UHID_DESTROY: u8 = 14;

pub const HID_ID_KEYBOARD: u16 = 1;
pub const HID_ID_MOUSE: u16 = 2;

/// Boot-compatible 8-byte keyboard HID report descriptor (from `references/scrcpy/app/src/hid/hid_keyboard.c`).
pub const KEYBOARD_REPORT_DESC: &[u8] = &[
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x06, // Usage (Keyboard)
    0xA1, 0x01, // Collection (Application)
    0x05, 0x07, //   Usage Page (Key Codes)
    0x19, 0xE0, //   Usage Minimum (224)
    0x29, 0xE7, //   Usage Maximum (231)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x01, //   Logical Maximum (1)
    0x75, 0x01, //   Report Size (1)
    0x95, 0x08, //   Report Count (8)
    0x81, 0x02, //   Input (Data, Variable, Absolute): Modifier byte
    0x75, 0x08, //   Report Size (8)
    0x95, 0x01, //   Report Count (1)
    0x81, 0x01, //   Input (Constant): Reserved byte
    0x05, 0x08, //   Usage Page (LEDs)
    0x19, 0x01, //   Usage Minimum (1)
    0x29, 0x05, //   Usage Maximum (5)
    0x75, 0x01, //   Report Size (1)
    0x95, 0x05, //   Report Count (5)
    0x91, 0x02, //   Output (Data, Variable, Absolute): LED report
    0x75, 0x03, //   Report Size (3)
    0x95, 0x01, //   Report Count (1)
    0x91, 0x01, //   Output (Constant): LED report padding
    0x05, 0x07, //   Usage Page (Key Codes)
    0x19, 0x00, //   Usage Minimum (0)
    0x29, 0x65, //   Usage Maximum (101)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x65, //   Logical Maximum (101)
    0x75, 0x08, //   Report Size (8)
    0x95, 0x06, //   Report Count (6)
    0x81, 0x00, //   Input (Data, Array): Keys
    0xC0,       // End Collection
];

/// Relative 5-button + wheel + AC Pan mouse descriptor (from `references/scrcpy/app/src/hid/hid_mouse.c`).
pub const MOUSE_REPORT_DESC: &[u8] = &[
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x02, // Usage (Mouse)
    0xA1, 0x01, // Collection (Application)
    0x09, 0x01, //   Usage (Pointer)
    0xA1, 0x00, //   Collection (Physical)
    0x05, 0x09, //     Usage Page (Buttons)
    0x19, 0x01, //     Usage Minimum (1)
    0x29, 0x05, //     Usage Maximum (5)
    0x15, 0x00, //     Logical Minimum (0)
    0x25, 0x01, //     Logical Maximum (1)
    0x95, 0x05, //     Report Count (5)
    0x75, 0x01, //     Report Size (1)
    0x81, 0x02, //     Input (Data, Variable, Absolute): 5 button bits
    0x95, 0x01, //     Report Count (1)
    0x75, 0x03, //     Report Size (3)
    0x81, 0x01, //     Input (Constant): 3 bits padding
    0x05, 0x01, //     Usage Page (Generic Desktop)
    0x09, 0x30, //     Usage (X)
    0x09, 0x31, //     Usage (Y)
    0x09, 0x38, //     Usage (Wheel)
    0x15, 0x81, //     Logical Minimum (-127)
    0x25, 0x7F, //     Logical Maximum (127)
    0x75, 0x08, //     Report Size (8)
    0x95, 0x03, //     Report Count (3)
    0x81, 0x06, //     Input (Data, Variable, Relative): X, Y, Wheel
    0x05, 0x0C, //     Usage Page (Consumer Page)
    0x0A, 0x38, 0x02, // Usage (AC Pan)
    0x15, 0x81, //     Logical Minimum (-127)
    0x25, 0x7F, //     Logical Maximum (127)
    0x75, 0x08, //     Report Size (8)
    0x95, 0x01, //     Report Count (1)
    0x81, 0x06, //     Input (Data, Variable, Relative): AC Pan
    0xC0,       //   End Collection
    0xC0,       // End Collection
];

/// Encodes `TYPE_UHID_CREATE` (`12`) packet in scrcpy big-endian control format.
pub fn encode_uhid_create(id: u16, vendor_id: u16, product_id: u16, name: &str, report_desc: &[u8]) -> Vec<u8> {
    let name_bytes = &name.as_bytes()[..name.len().min(u8::MAX as usize)];
    let mut buf = vec![0u8; 1 + 2 + 2 + 2 + 1 + name_bytes.len() + 2 + report_desc.len()];
    buf[0] = TYPE_UHID_CREATE;
    BigEndian::write_u16(&mut buf[1..3], id);
    BigEndian::write_u16(&mut buf[3..5], vendor_id);
    BigEndian::write_u16(&mut buf[5..7], product_id);
    buf[7] = name_bytes.len() as u8;
    let desc_offset = 8 + name_bytes.len();
    buf[8..desc_offset].copy_from_slice(name_bytes);
    BigEndian::write_u16(&mut buf[desc_offset..desc_offset + 2], report_desc.len() as u16);
    buf[desc_offset + 2..].copy_from_slice(report_desc);
    buf
}

/// Encodes `TYPE_UHID_INPUT` (`13`) packet in scrcpy big-endian control format.
pub fn encode_uhid_input(id: u16, data: &[u8]) -> Vec<u8> {
    let mut buf = vec![0u8; 1 + 2 + 2 + data.len()];
    buf[0] = TYPE_UHID_INPUT;
    BigEndian::write_u16(&mut buf[1..3], id);
    BigEndian::write_u16(&mut buf[3..5], data.len() as u16);
    buf[5..].copy_from_slice(data);
    buf
}

/// Encodes `TYPE_UHID_DESTROY` (`14`) packet in scrcpy big-endian control format.
pub fn encode_uhid_destroy(id: u16) -> [u8; 3] {
    let mut buf = [0u8; 3];
    buf[0] = TYPE_UHID_DESTROY;
    BigEndian::write_u16(&mut buf[1..3], id);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_match_scrcpy_exact_lengths() {
        assert_eq!(KEYBOARD_REPORT_DESC.len(), 63);
        assert_eq!(MOUSE_REPORT_DESC.len(), 67);
    }

    #[test]
    fn encode_uhid_packets_match_scrcpy_big_endian_layout() {
        let create = encode_uhid_create(HID_ID_MOUSE, 0, 0, "", MOUSE_REPORT_DESC);
        assert_eq!(create[0], TYPE_UHID_CREATE);
        assert_eq!(BigEndian::read_u16(&create[1..3]), 2);
        assert_eq!(create[7], 0);
        assert_eq!(BigEndian::read_u16(&create[8..10]), 67);
        assert_eq!(&create[10..], MOUSE_REPORT_DESC);

        let input = encode_uhid_input(HID_ID_KEYBOARD, &[0x02, 0, 0x04, 0, 0, 0, 0, 0]);
        assert_eq!(input, vec![13, 0, 1, 0, 8, 0x02, 0, 0x04, 0, 0, 0, 0, 0]);

        assert_eq!(encode_uhid_destroy(HID_ID_MOUSE), [14, 0, 2]);
    }
}
