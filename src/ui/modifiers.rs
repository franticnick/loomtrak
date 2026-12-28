//! Physical modifier-key state sampling.
//!
//! minifb's X11 keyboard state can lose a Shift/Ctrl release when the window
//! focus or the song changes, leaving Shift/Ctrl logically held until the key
//! is pressed and released again (Space then acts as Shift+Space and channel
//! header clicks act as Shift+clicks). On X11 we query the server's physical
//! keymap directly and override the stale minifb modifier booleans; other
//! platforms keep using the window's key state.

pub struct ModifierSampler {
    #[cfg(all(unix, not(target_os = "macos")))]
    x11: Option<x11_mods::X11Modifiers>,
}

impl ModifierSampler {
    pub fn new() -> Self {
        Self {
            #[cfg(all(unix, not(target_os = "macos")))]
            x11: x11_mods::X11Modifiers::new(),
        }
    }

    /// Return the modifier state to use for this frame. `shift`/`ctrl` are the
    /// window-reported values used when a physical query is unavailable.
    pub fn query(&self, shift: bool, ctrl: bool) -> (bool, bool) {
        // Only pay the X11 roundtrip when a modifier is reported down: that is
        // the case where minifb can retain a missed release (Shift stays true
        // forever after a focus/song change until pressed and released).
        #[cfg(all(unix, not(target_os = "macos")))]
        if shift || ctrl {
            if let Some((s, c)) = self.x11.as_ref().and_then(|m| m.query()) {
                return (s, c);
            }
        }
        (shift, ctrl)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod x11_mods {
    use std::ffi::{c_char, CString};
    use x11_dl::xlib::{Display, Xlib};

    pub struct X11Modifiers {
        lib: Xlib,
        display: *mut Display,
        shift_l: u8,
        shift_r: u8,
        ctrl_l: u8,
        ctrl_r: u8,
    }

    // The X11 Display connection is only used synchronously from the UI thread.
    unsafe impl Send for X11Modifiers {}

    impl Drop for X11Modifiers {
        fn drop(&mut self) {
            unsafe {
                if !self.display.is_null() {
                    (self.lib.XCloseDisplay)(self.display);
                }
            }
        }
    }

    impl X11Modifiers {
        pub fn new() -> Option<Self> {
            let lib = Xlib::open().ok()?;
            let display = unsafe { (lib.XOpenDisplay)(std::ptr::null()) };
            if display.is_null() {
                return None;
            }
            let keycode = |name: &str| -> u8 {
                let Ok(c) = CString::new(name) else {
                    return 0;
                };
                unsafe {
                    let sym = (lib.XStringToKeysym)(c.as_ptr());
                    if sym == 0 {
                        0
                    } else {
                        (lib.XKeysymToKeycode)(display, sym)
                    }
                }
            };
            let shift_l = keycode("Shift_L");
            let shift_r = keycode("Shift_R");
            let ctrl_l = keycode("Control_L");
            let ctrl_r = keycode("Control_R");
            if shift_l == 0 && shift_r == 0 && ctrl_l == 0 && ctrl_r == 0 {
                unsafe { (lib.XCloseDisplay)(display) };
                return None;
            }
            Some(Self {
                lib,
                display,
                shift_l,
                shift_r,
                ctrl_l,
                ctrl_r,
            })
        }

        /// Query XQueryKeymap; `None` if the server call fails so callers can
        /// fall back to minifb's state.
        pub fn query(&self) -> Option<(bool, bool)> {
            let mut keys = [0 as c_char; 32];
            let ok = unsafe { (self.lib.XQueryKeymap)(self.display, keys.as_mut_ptr()) };
            if ok == 0 {
                return None;
            }
            let key_down = |code: u8| -> bool {
                let idx = (code / 8) as usize;
                let bit = code % 8;
                if code == 0 || idx >= keys.len() {
                    return false;
                }
                ((keys[idx] as u8) & (1u8 << bit)) != 0
            };
            let shift = key_down(self.shift_l) || key_down(self.shift_r);
            let ctrl = key_down(self.ctrl_l) || key_down(self.ctrl_r);
            Some((shift, ctrl))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn keymap_bits_decode() {
            // Bit 3 of byte 2 is set, bit 4 clear.
            let mut keys = [0 as c_char; 32];
            keys[2] = 0b0000_1000;
            let key_down = |code: u8| -> bool {
                let idx = (code / 8) as usize;
                let bit = code % 8;
                if code == 0 || idx >= keys.len() {
                    return false;
                }
                ((keys[idx] as u8) & (1u8 << bit)) != 0
            };
            assert!(key_down(2 * 8 + 3));
            assert!(!key_down(2 * 8 + 4));
            assert!(!key_down(0));
        }
    }
}
