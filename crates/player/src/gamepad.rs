#[derive(Clone, Copy, Debug, Default)]
pub struct PadState {
    pub lx: f32,
    pub ly: f32,
    pub a: bool,
    pub b: bool,
    pub y: bool,
    pub start: bool,
    pub lb: bool,
    pub rb: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PadInput {
    pub move_x: f32,
    pub move_y: f32,
    pub lmb_down: bool,
    pub rmb_pressed: bool,
    pub menu_pressed: bool,
    pub hotspots_held: bool,
    pub speed_delta: i32,
    pub snap_dir: Option<(f32, f32)>,
}

pub fn apply_deadzone(v: f32, dead: f32) -> f32 {
    let a = v.abs();
    if a <= dead {
        0.0
    } else {
        ((a - dead) / (1.0 - dead)).clamp(0.0, 1.0).copysign(v)
    }
}

pub fn snap_to_hotspot(
    cur: (f32, f32),
    dir: (f32, f32),
    hotspots: &[(f32, f32, String, bool)],
) -> Option<(f32, f32)> {
    let mut best: Option<((f32, f32), f32)> = None;
    for &(hx, hy, _, _) in hotspots {
        let dx = hx - cur.0;
        let dy = hy - cur.1;
        let dist = dx.hypot(dy);
        if dist < 10.0 {
            continue;
        }
        let dot = (dx * dir.0 + dy * dir.1) / dist;
        if dot < 0.35 {
            continue;
        }
        let score = dist / dot;
        if best.is_none_or(|(_, bs)| score < bs) {
            best = Some(((hx, hy), score));
        }
    }
    best.map(|(p, _)| p)
}

#[derive(Default)]
pub struct Gamepad {
    prev: PadState,
    #[cfg(windows)]
    xinput_fn: Option<usize>,
    #[cfg(windows)]
    xinput_tried: bool,
    #[cfg(target_os = "linux")]
    fd: Option<i32>,
    #[cfg(target_os = "linux")]
    raw: PadState,
    #[cfg(target_os = "linux")]
    open_tried: bool,
}

impl Gamepad {
    pub fn poll(&mut self) -> PadInput {
        let s = self.read_state();
        let p = self.prev;
        self.prev = s;
        let snap_dir = if s.dpad_left && !p.dpad_left {
            Some((-1.0, 0.0))
        } else if s.dpad_right && !p.dpad_right {
            Some((1.0, 0.0))
        } else if s.dpad_up && !p.dpad_up {
            Some((0.0, -1.0))
        } else if s.dpad_down && !p.dpad_down {
            Some((0.0, 1.0))
        } else {
            None
        };
        let speed_delta = if s.rb && !p.rb {
            1
        } else if s.lb && !p.lb {
            -1
        } else {
            0
        };
        PadInput {
            move_x: apply_deadzone(s.lx, 0.18),
            move_y: apply_deadzone(s.ly, 0.18),
            lmb_down: s.a,
            rmb_pressed: s.b && !p.b,
            menu_pressed: s.start && !p.start,
            hotspots_held: s.y,
            speed_delta,
            snap_dir,
        }
    }

    #[cfg(windows)]
    fn read_state(&mut self) -> PadState {
        #[repr(C)]
        struct XInputGamepad {
            buttons: u16,
            left_trigger: u8,
            right_trigger: u8,
            thumb_lx: i16,
            thumb_ly: i16,
            thumb_rx: i16,
            thumb_ry: i16,
        }
        #[repr(C)]
        struct XInputState {
            packet_number: u32,
            gamepad: XInputGamepad,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LoadLibraryA(name: *const core::ffi::c_char) -> usize;
            fn GetProcAddress(module: usize, name: *const core::ffi::c_char) -> usize;
        }
        if !self.xinput_tried {
            self.xinput_tried = true;
            unsafe {
                let mut h = LoadLibraryA(c"xinput1_4.dll".as_ptr());
                if h == 0 {
                    h = LoadLibraryA(c"xinput9_1_0.dll".as_ptr());
                }
                if h != 0 {
                    let sym = GetProcAddress(h, c"XInputGetState".as_ptr());
                    if sym != 0 {
                        self.xinput_fn = Some(sym);
                    }
                }
            }
        }
        let Some(addr) = self.xinput_fn else {
            return PadState::default();
        };
        let get_state: unsafe extern "system" fn(u32, *mut XInputState) -> u32 =
            unsafe { std::mem::transmute(addr) };
        let mut st = XInputState {
            packet_number: 0,
            gamepad: XInputGamepad {
                buttons: 0,
                left_trigger: 0,
                right_trigger: 0,
                thumb_lx: 0,
                thumb_ly: 0,
                thumb_rx: 0,
                thumb_ry: 0,
            },
        };
        if unsafe { get_state(0, &mut st) } != 0 {
            return PadState::default();
        }
        let b = st.gamepad.buttons;
        PadState {
            lx: f32::from(st.gamepad.thumb_lx) / 32767.0,
            ly: -f32::from(st.gamepad.thumb_ly) / 32767.0,
            a: b & 0x1000 != 0,
            b: b & 0x2000 != 0,
            y: b & 0x8000 != 0,
            start: b & 0x0010 != 0,
            lb: b & 0x0100 != 0,
            rb: b & 0x0200 != 0,
            dpad_up: b & 0x0001 != 0,
            dpad_down: b & 0x0002 != 0,
            dpad_left: b & 0x0004 != 0,
            dpad_right: b & 0x0008 != 0,
        }
    }

    #[cfg(target_os = "linux")]
    fn read_state(&mut self) -> PadState {
        unsafe extern "C" {
            fn open(path: *const i8, oflag: i32, ...) -> i32;
            fn read(fd: i32, buf: *mut core::ffi::c_void, count: usize) -> isize;
            fn close(fd: i32) -> i32;
        }
        const O_RDONLY: i32 = 0;
        const O_NONBLOCK: i32 = 0x800;
        if !self.open_tried {
            self.open_tried = true;
            let fd = unsafe { open(c"/dev/input/js0".as_ptr(), O_RDONLY | O_NONBLOCK) };
            if fd >= 0 {
                self.fd = Some(fd);
            }
        }
        let Some(fd) = self.fd else {
            return PadState::default();
        };
        let mut ev = [0u8; 8];
        loop {
            let n = unsafe { read(fd, ev.as_mut_ptr().cast(), 8) };
            if n != 8 {
                if n == 0 {
                    unsafe { close(fd) };
                    self.fd = None;
                }
                break;
            }
            let val = i16::from_le_bytes([ev[4], ev[5]]);
            let ty = ev[6] & 0x7F;
            let num = ev[7];
            if ty == 1 {
                let down = val != 0;
                match num {
                    0 => self.raw.a = down,
                    1 => self.raw.b = down,
                    3 => self.raw.y = down,
                    4 => self.raw.lb = down,
                    5 => self.raw.rb = down,
                    7 => self.raw.start = down,
                    _ => {}
                }
            } else if ty == 2 {
                let norm = (f32::from(val) / 32767.0).clamp(-1.0, 1.0);
                match num {
                    0 => self.raw.lx = norm,
                    1 => self.raw.ly = norm,
                    6 => {
                        self.raw.dpad_left = norm < -0.5;
                        self.raw.dpad_right = norm > 0.5;
                    }
                    7 => {
                        self.raw.dpad_up = norm < -0.5;
                        self.raw.dpad_down = norm > 0.5;
                    }
                    _ => {}
                }
            }
        }
        self.raw
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn read_state(&mut self) -> PadState {
        PadState::default()
    }
}

#[cfg(target_os = "linux")]
impl Drop for Gamepad {
    fn drop(&mut self) {
        if let Some(fd) = self.fd.take() {
            unsafe extern "C" {
                fn close(fd: i32) -> i32;
            }
            unsafe { close(fd) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_and_hotspot_snap() {
        assert_eq!(apply_deadzone(0.1, 0.18), 0.0);
        assert_eq!(apply_deadzone(-0.18, 0.18), 0.0);
        assert!(apply_deadzone(1.0, 0.18) > 0.99);
        assert!(apply_deadzone(-0.59, 0.18) < -0.49);
        let hs = vec![
            (300.0, 200.0, "A".into(), false),
            (600.0, 210.0, "B".into(), true),
            (100.0, 500.0, "C".into(), false),
        ];
        assert_eq!(
            snap_to_hotspot((200.0, 200.0), (1.0, 0.0), &hs),
            Some((300.0, 200.0))
        );
        assert_eq!(
            snap_to_hotspot((300.0, 200.0), (1.0, 0.0), &hs),
            Some((600.0, 210.0))
        );
        assert_eq!(
            snap_to_hotspot((300.0, 200.0), (0.0, 1.0), &hs),
            Some((100.0, 500.0))
        );
    }
}
