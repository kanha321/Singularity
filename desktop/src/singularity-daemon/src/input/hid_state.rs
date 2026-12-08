use singularity_protocol::{evdev_to_hid_usage, HidKey, HID_ID_KEYBOARD, HID_ID_MOUSE};

const MAX_KB_KEYS: usize = 6;
const HID_KB_SIZE: usize = 0x66;
const ERROR_ROLL_OVER: u8 = 0x01;
const HID_CAPSLOCK: u8 = 0x39;
const HID_NUMLOCK: u8 = 0x53;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingHidReport {
    pub hid_id: u16,
    pub data: Vec<u8>,
    pub droppable_motion: bool,
}

/// Stateful USB HID report encoder translating normalized desktop input into scrcpy UHID frames.
pub struct HidInputState {
    keys: [bool; HID_KB_SIZE],
    mods: u8,
    buttons: u8,
    device_leds: u8,
    caps_locked: bool,
    num_locked: bool,
    res_dx: f64,
    res_dy: f64,
    res_hscroll: f64,
    res_vscroll: f64,
}

impl Default for HidInputState {
    fn default() -> Self { Self::new() }
}

impl HidInputState {
    pub fn new() -> Self {
        Self {
            keys: [false; HID_KB_SIZE], mods: 0, buttons: 0, device_leds: 0,
            caps_locked: false, num_locked: false,
            res_dx: 0.0, res_dy: 0.0, res_hscroll: 0.0, res_vscroll: 0.0,
        }
    }

    pub fn set_device_leds(&mut self, led_mask: u8) {
        self.device_leds = led_mask;
        self.num_locked = (led_mask & 0x01) != 0;
        self.caps_locked = (led_mask & 0x02) != 0;
    }

    pub fn process_key(&mut self, evdev_code: u32, pressed: bool) -> Option<OutgoingHidReport> {
        let mapped = evdev_to_hid_usage(evdev_code)?;
        match mapped {
            HidKey::ModifierBit(bit) => {
                if pressed { self.mods |= bit; } else { self.mods &= !bit; }
            }
            HidKey::Usage(u) => {
                let idx = u as usize;
                if idx >= HID_KB_SIZE || self.keys[idx] == pressed { return None; }
                self.keys[idx] = pressed;
                if pressed && u == HID_CAPSLOCK { self.caps_locked = !self.caps_locked; }
                if pressed && u == HID_NUMLOCK { self.num_locked = !self.num_locked; }
            }
        }
        Some(OutgoingHidReport { hid_id: HID_ID_KEYBOARD, data: self.build_keyboard_report().to_vec(), droppable_motion: false })
    }

    fn build_keyboard_report(&self) -> [u8; 8] {
        let mut rpt = [0u8; 8];
        rpt[0] = self.mods;
        let mut count = 0usize;
        for (idx, &held) in self.keys.iter().enumerate() {
            if held {
                if count >= MAX_KB_KEYS {
                    rpt[2..8].fill(ERROR_ROLL_OVER);
                    return rpt;
                }
                rpt[2 + count] = idx as u8;
                count += 1;
            }
        }
        rpt
    }

    pub fn process_mouse_button(&mut self, linux_button: u32, pressed: bool) -> Option<OutgoingHidReport> {
        let mask = match linux_button {
            0x110 => 1 << 0, // BTN_LEFT
            0x111 => 1 << 1, // BTN_RIGHT
            0x112 => 1 << 2, // BTN_MIDDLE
            0x113 => 1 << 3, // BTN_SIDE (X1 / Back)
            0x114 => 1 << 4, // BTN_EXTRA (X2 / Forward)
            _ => return None,
        };
        if pressed { self.buttons |= mask; } else { self.buttons &= !mask; }
        Some(OutgoingHidReport { hid_id: HID_ID_MOUSE, data: vec![self.buttons, 0, 0, 0, 0], droppable_motion: false })
    }

    pub fn process_mouse_motion(&mut self, dx: f64, dy: f64) -> Vec<OutgoingHidReport> {
        self.res_dx += dx;
        self.res_dy += dy;
        let mut rx = self.res_dx.trunc() as i64;
        let mut ry = self.res_dy.trunc() as i64;
        self.res_dx -= rx as f64;
        self.res_dy -= ry as f64;

        let mut reports = Vec::new();
        while rx != 0 || ry != 0 {
            let sx = rx.clamp(-127, 127) as i8;
            let sy = ry.clamp(-127, 127) as i8;
            rx -= sx as i64;
            ry -= sy as i64;
            reports.push(OutgoingHidReport {
                hid_id: HID_ID_MOUSE,
                data: vec![self.buttons, sx as u8, sy as u8, 0, 0],
                droppable_motion: true,
            });
        }
        reports
    }

    pub fn process_mouse_scroll(&mut self, hscroll: f64, vscroll: f64) -> Option<OutgoingHidReport> {
        self.res_hscroll += hscroll;
        self.res_vscroll += vscroll;
        let ch = consume_axis(&mut self.res_hscroll);
        let cv = consume_axis(&mut self.res_vscroll);
        (ch != 0 || cv != 0).then(|| OutgoingHidReport {
            hid_id: HID_ID_MOUSE,
            data: vec![0, 0, 0, cv as u8, ch as u8],
            droppable_motion: false,
        })
    }

    pub fn release_all_reports(&mut self) -> Vec<OutgoingHidReport> {
        self.keys.fill(false);
        self.mods = 0;
        self.buttons = 0;
        self.res_dx = 0.0; self.res_dy = 0.0; self.res_hscroll = 0.0; self.res_vscroll = 0.0;
        vec![
            OutgoingHidReport { hid_id: HID_ID_KEYBOARD, data: vec![0; 8], droppable_motion: false },
            OutgoingHidReport { hid_id: HID_ID_MOUSE, data: vec![0; 5], droppable_motion: false },
        ]
    }
}

fn consume_axis(acc: &mut f64) -> i8 {
    let clamped = acc.clamp(-127.0, 127.0);
    let step = clamped.trunc() as i8;
    *acc -= step as f64;
    step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_state_handles_mods_6kro_and_error_rollover() {
        let mut st = HidInputState::new();
        assert!(st.process_key(29, true).is_some()); // LeftCtrl
        let a = st.process_key(30, true).unwrap();
        assert_eq!(a.data, vec![0x01, 0, 0x04, 0, 0, 0, 0, 0]);
        assert!(st.process_key(30, true).is_none()); // repeat ignored

        for code in [48, 46, 32, 18, 33, 34] {
            let _ = st.process_key(code, true);
        }
        let overflow = st.process_key(35, true).unwrap();
        assert_eq!(&overflow.data[2..8], &[0x01; 6]);
    }

    #[test]
    fn mouse_state_chunks_large_deltas_and_accumulates_scroll() {
        let mut st = HidInputState::new();
        let moves = st.process_mouse_motion(300.6, 0.0);
        assert_eq!(moves.len(), 3);
        assert_eq!(moves[0].data[1] as i8, 127);
        assert_eq!(moves[1].data[1] as i8, 127);
        assert_eq!(moves[2].data[1] as i8, 46);
        let tail = st.process_mouse_motion(0.5, 0.0);
        assert_eq!(tail[0].data[1] as i8, 1);

        assert!(st.process_mouse_scroll(0.0, 0.4).is_none());
        let s = st.process_mouse_scroll(0.0, 0.7).unwrap();
        assert_eq!(s.data[3] as i8, 1);
    }

    #[test]
    fn release_all_and_led_sync_reset_cleanly() {
        let mut st = HidInputState::new();
        st.set_device_leds(0x02);
        assert!(st.caps_locked);
        assert!(!st.num_locked);
        let _ = st.process_mouse_button(0x110, true);
        let _ = st.process_key(30, true);
        let cleared = st.release_all_reports();
        assert_eq!(cleared[0].data, vec![0; 8]);
        assert_eq!(cleared[1].data, vec![0; 5]);
    }
}
