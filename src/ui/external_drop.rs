//! Native OS file drag-and-drop into the main window.
//!
//! Platform adapters push dropped paths into a process-wide queue; the GUI
//! loop drains it once per frame and hands batches to
//! `App::handle_dropped_files`. Supported backends: X11 (via a transparent
//! InputOnly XDND child window), Windows (WM_DROPFILES subclass), and macOS
//! (NSView dragging destination). Wayland currently falls back to no external
//! drop support because the minifb Wayland backend owns the surface connection.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static DROPPED: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();

fn queue() -> &'static Mutex<Vec<PathBuf>> {
    DROPPED.get_or_init(|| Mutex::new(Vec::new()))
}

pub(crate) fn push_dropped(path: PathBuf) {
    if let Ok(mut q) = queue().lock() {
        if q.len() < 512 {
            q.push(path);
        }
    }
}

/// Drain the paths collected by platform callbacks/events since the last poll.
pub fn take_dropped_paths() -> Vec<PathBuf> {
    queue()
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

/// Parse an XDND/XDG `text/uri-list` payload into local file paths.
pub fn parse_text_uri_list(bytes: &[u8]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for raw in bytes.split(|&b| b == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        if let Some(path) = file_uri_to_path(line) {
            out.push(path);
        }
    }
    out
}

fn file_uri_to_path(line: &[u8]) -> Option<PathBuf> {
    let text = std::str::from_utf8(line).ok()?;
    let rest = text.strip_prefix("file://")?;
    let (host, path) = rest.split_once('/')?;
    let raw = if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        format!("/{path}")
    } else {
        format!("//{host}/{path}")
    };
    let mut decoded = percent_decode(raw.as_bytes());
    if decoded.is_empty() {
        return None;
    }
    // Windows file URIs arrive as `/C:/dir/file.wav`; strip the URI slash.
    if decoded.len() >= 3
        && decoded[0] == b'/'
        && decoded[1].is_ascii_alphabetic()
        && decoded[2] == b':'
    {
        decoded.remove(0);
    }
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        Some(PathBuf::from(OsStr::from_bytes(&decoded)))
    }
    #[cfg(not(unix))]
    {
        Some(PathBuf::from(
            String::from_utf8_lossy(&decoded).into_owned(),
        ))
    }
}

fn percent_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            let hi = hex_val(input[i + 1]);
            let lo = hex_val(input[i + 2]);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(input[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[derive(Default)]
pub struct ExternalDrop {
    inner: platform::PlatformDrop,
}

impl ExternalDrop {
    pub fn new(window: &minifb::Window) -> Self {
        Self {
            inner: platform::PlatformDrop::new(window),
        }
    }

    /// Pump native drag events and return any files dropped since the last call.
    pub fn poll(&mut self, window: &minifb::Window) -> Vec<PathBuf> {
        self.inner.poll(window);
        take_dropped_paths()
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::{c_int, c_long, c_uchar, c_ulong, c_void, CString};
    use std::sync::atomic::{AtomicI32, Ordering};
    use x11_dl::xlib::{self, XEvent, Xlib};

    struct Atoms {
        aware: xlib::Atom,
        enter: xlib::Atom,
        position: xlib::Atom,
        status: xlib::Atom,
        leave: xlib::Atom,
        drop: xlib::Atom,
        finished: xlib::Atom,
        selection: xlib::Atom,
        action_copy: xlib::Atom,
        uri_list: xlib::Atom,
        drop_prop: xlib::Atom,
        proxy: xlib::Atom,
    }

    #[derive(Default)]
    pub struct PlatformDrop {
        inner: Option<X11Drop>,
    }

    struct X11Drop {
        lib: Xlib,
        display: *mut xlib::Display,
        overlay: xlib::Window,
        parent: xlib::Window,
        width: i32,
        height: i32,
        atoms: Atoms,
        source: xlib::Window,
        /// Window ID carried in incoming XDND messages (the proxy's parent when
        /// GTK/Qt forwards through XdndProxy; our overlay otherwise).
        target: xlib::Window,
        version: c_int,
    }

    /// Error code the X server last reported while answering a drag source
    /// (0 = none). Only read after `XSync`, never part of any decision.
    static XDND_X_ERROR: AtomicI32 = AtomicI32::new(0);

    /// Stands in for Xlib's default error handler, which prints the error and
    /// exits the process. A drag source that closes while we are answering it
    /// makes the server return `BadWindow` for our reply; that is harmless.
    unsafe extern "C" fn soft_x_error_handler(
        _display: *mut xlib::Display,
        event: *mut xlib::XErrorEvent,
    ) -> c_int {
        if !event.is_null() {
            XDND_X_ERROR.store((*event).error_code as i32, Ordering::SeqCst);
        }
        0
    }

    impl Drop for X11Drop {
        fn drop(&mut self) {
            unsafe {
                if !self.display.is_null() && self.parent != 0 && self.atoms.proxy != 0 {
                    (self.lib.XDeleteProperty)(self.display, self.parent, self.atoms.proxy);
                }
                if self.overlay != 0 {
                    (self.lib.XDestroyWindow)(self.display, self.overlay);
                }
                if !self.display.is_null() {
                    (self.lib.XFlush)(self.display);
                    (self.lib.XCloseDisplay)(self.display);
                }
            }
        }
    }

    impl PlatformDrop {
        pub fn new(window: &minifb::Window) -> Self {
            Self {
                inner: X11Drop::new(window),
            }
        }

        pub fn poll(&mut self, window: &minifb::Window) {
            if let Some(inner) = self.inner.as_mut() {
                inner.poll(window);
            }
        }
    }

    impl X11Drop {
        fn new(window: &minifb::Window) -> Option<Self> {
            let handle = window.window_handle().ok()?;
            let parent = match handle.as_raw() {
                RawWindowHandle::Xlib(h) => h.window,
                _ => return None,
            };
            let lib = Xlib::open().ok()?;
            unsafe {
                let display = (lib.XOpenDisplay)(std::ptr::null());
                if display.is_null() {
                    return None;
                }
                let intern = |name: &str| -> xlib::Atom {
                    let c = CString::new(name).unwrap();
                    (lib.XInternAtom)(display, c.as_ptr(), xlib::False)
                };
                let atoms = Atoms {
                    aware: intern("XdndAware"),
                    enter: intern("XdndEnter"),
                    position: intern("XdndPosition"),
                    status: intern("XdndStatus"),
                    leave: intern("XdndLeave"),
                    drop: intern("XdndDrop"),
                    finished: intern("XdndFinished"),
                    selection: intern("XdndSelection"),
                    action_copy: intern("XdndActionCopy"),
                    uri_list: intern("text/uri-list"),
                    drop_prop: intern("LOOMTRAK_XDND_DROP"),
                    proxy: intern("XdndProxy"),
                };
                let (ww, wh) = window.get_size();
                let mut attrs: xlib::XSetWindowAttributes = std::mem::zeroed();
                attrs.event_mask = xlib::PropertyChangeMask;
                let overlay = (lib.XCreateWindow)(
                    display,
                    parent,
                    0,
                    0,
                    ww.max(1) as u32,
                    wh.max(1) as u32,
                    0,
                    0,
                    xlib::InputOnly as u32,
                    std::ptr::null_mut(),
                    xlib::CWEventMask,
                    &mut attrs,
                );
                if overlay == 0 {
                    (lib.XCloseDisplay)(display);
                    return None;
                }
                let version: c_ulong = 5;
                (lib.XChangeProperty)(
                    display,
                    overlay,
                    atoms.aware,
                    xlib::XA_ATOM,
                    32,
                    xlib::PropModeReplace,
                    &version as *const c_ulong as *const c_uchar,
                    1,
                );
                (lib.XMapWindow)(display, overlay);
                // GTK/Qt drop-target discovery ignores InputOnly children, so
                // point both the top-level window and the overlay itself at our
                // overlay as its XDND proxy (required by XDND v3+).
                let proxy: xlib::Window = overlay;
                (lib.XChangeProperty)(
                    display,
                    parent,
                    atoms.proxy,
                    xlib::XA_ATOM,
                    32,
                    xlib::PropModeReplace,
                    &proxy as *const xlib::Window as *const c_uchar,
                    1,
                );
                (lib.XChangeProperty)(
                    display,
                    overlay,
                    atoms.proxy,
                    xlib::XA_ATOM,
                    32,
                    xlib::PropModeReplace,
                    &proxy as *const xlib::Window as *const c_uchar,
                    1,
                );
                (lib.XFlush)(display);
                Some(Self {
                    lib,
                    display,
                    overlay,
                    parent,
                    width: ww as i32,
                    height: wh as i32,
                    atoms,
                    source: 0,
                    target: overlay,
                    version: 5,
                })
            }
        }

        unsafe fn make_client_event(
            &self,
            target_send: xlib::Window,
            message_type: xlib::Atom,
            data: [c_long; 5],
        ) -> XEvent {
            let mut event: XEvent = std::mem::zeroed();
            {
                let cm = &mut event.client_message;
                cm.type_ = xlib::ClientMessage;
                cm.send_event = xlib::True;
                cm.display = self.display;
                cm.window = target_send;
                cm.message_type = message_type;
                cm.format = 32;
                let mut d = xlib::ClientMessageData::new();
                for (i, v) in data.iter().enumerate() {
                    d.set_long(i, *v);
                }
                cm.data = d;
            }
            event
        }

        unsafe fn send_xdnd_message(
            &self,
            source: xlib::Window,
            message_type: xlib::Atom,
            data: [c_long; 5],
        ) {
            if source == 0 {
                return;
            }
            let mut event = self.make_client_event(source, message_type, data);
            unsafe {
                // Errors for these requests are delivered while the soft
                // handler is installed: the source may be gone by now.
                let previous = (self.lib.XSetErrorHandler)(Some(soft_x_error_handler));
                (self.lib.XSendEvent)(
                    self.display,
                    source,
                    xlib::False,
                    xlib::NoEventMask,
                    &mut event,
                );
                (self.lib.XFlush)(self.display);
                (self.lib.XSync)(self.display, xlib::False);
                (self.lib.XSetErrorHandler)(previous);
            }
        }

        fn poll(&mut self, window: &minifb::Window) {
            let (ww, wh) = window.get_size();
            if ww as i32 != self.width || wh as i32 != self.height {
                self.width = ww as i32;
                self.height = wh as i32;
                unsafe {
                    (self.lib.XMoveResizeWindow)(
                        self.display,
                        self.overlay,
                        0,
                        0,
                        ww.max(1) as u32,
                        wh.max(1) as u32,
                    );
                    (self.lib.XFlush)(self.display);
                }
            }
            unsafe {
                while (self.lib.XPending)(self.display) > 0 {
                    let mut ev: XEvent = std::mem::zeroed();
                    (self.lib.XNextEvent)(self.display, &mut ev);
                    match ev.get_type() {
                        xlib::ClientMessage => self.handle_client_message(ev.client_message),
                        xlib::SelectionNotify => self.handle_selection(ev.selection),
                        _ => {}
                    }
                }
            }
        }

        unsafe fn handle_client_message(&mut self, cm: xlib::XClientMessageEvent) {
            if cm.format != 32 || (cm.window != self.overlay && cm.window != self.parent) {
                return;
            }
            if cm.message_type == self.atoms.enter {
                let source = cm.data.get_long(0) as xlib::Window;
                let version = ((cm.data.get_long(1) as c_ulong >> 24) & 0xff) as c_int;
                self.source = source;
                self.target = cm.window;
                self.version = version.clamp(1, 5);
            } else if cm.message_type == self.atoms.position {
                let source = cm.data.get_long(0) as xlib::Window;
                if source != self.source {
                    return;
                }
                self.target = cm.window;
                // Accept copy; empty rectangle means "ask again when moved".
                self.send_xdnd_message(
                    source,
                    self.atoms.status,
                    [
                        self.target as c_long,
                        1,
                        0,
                        0,
                        self.atoms.action_copy as c_long,
                    ],
                );
            } else if cm.message_type == self.atoms.drop {
                let source = cm.data.get_long(0) as xlib::Window;
                if source != self.source {
                    return;
                }
                self.target = cm.window;
                let timestamp = cm.data.get_long(2) as xlib::Time;
                (self.lib.XConvertSelection)(
                    self.display,
                    self.atoms.selection,
                    self.atoms.uri_list,
                    self.atoms.drop_prop,
                    self.overlay,
                    timestamp,
                );
                (self.lib.XFlush)(self.display);
            } else if cm.message_type == self.atoms.leave {
                let source = cm.data.get_long(0) as xlib::Window;
                if source == self.source {
                    self.source = 0;
                    self.target = self.overlay;
                }
            }
        }

        unsafe fn finish_xdnd(&self, success: bool) {
            let source = self.source;
            let action = if success {
                self.atoms.action_copy as c_long
            } else {
                0
            };
            self.send_xdnd_message(
                source,
                self.atoms.finished,
                [
                    self.target as c_long,
                    if success { 1 } else { 0 },
                    action,
                    0,
                    0,
                ],
            );
        }

        unsafe fn handle_selection(&mut self, ev: xlib::XSelectionEvent) {
            if ev.requestor != self.overlay
                || ev.selection != self.atoms.selection
                || ev.target != self.atoms.uri_list
            {
                return;
            }
            let mut success = false;
            if ev.property != 0 {
                let mut all_bytes = Vec::new();
                let mut offset: c_long = 0;
                loop {
                    let mut actual_type: xlib::Atom = 0;
                    let mut actual_format: c_int = 0;
                    let mut nitems: c_ulong = 0;
                    let mut bytes_after: c_ulong = 0;
                    let mut prop: *mut c_uchar = std::ptr::null_mut();
                    let status = (self.lib.XGetWindowProperty)(
                        self.display,
                        self.overlay,
                        ev.property,
                        offset,
                        16_384,
                        xlib::False,
                        xlib::AnyPropertyType as xlib::Atom,
                        &mut actual_type,
                        &mut actual_format,
                        &mut nitems,
                        &mut bytes_after,
                        &mut prop,
                    );
                    if status != 0 || prop.is_null() {
                        break;
                    }
                    if actual_format == 8 && nitems > 0 {
                        let bytes = std::slice::from_raw_parts(prop, nitems as usize);
                        all_bytes.extend_from_slice(bytes);
                        offset += (nitems as c_long + 3) / 4;
                    }
                    let done = bytes_after == 0 || nitems == 0 || actual_format != 8;
                    (self.lib.XFree)(prop as *mut c_void);
                    if done {
                        break;
                    }
                }
                if !all_bytes.is_empty() {
                    let paths = parse_text_uri_list(&all_bytes);
                    success = !paths.is_empty();
                    for path in paths {
                        push_dropped(path);
                    }
                }
                (self.lib.XDeleteProperty)(self.display, self.overlay, ev.property);
                (self.lib.XFlush)(self.display);
            }
            self.finish_xdnd(success);
            self.source = 0;
            self.target = self.overlay;
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use winapi::shared::basetsd::LONG_PTR;
    use winapi::shared::minwindef::{LPARAM, LRESULT, UINT, WPARAM};
    use winapi::shared::windef::HWND;
    use winapi::um::{shellapi, winuser};

    static OLD_PROC: AtomicIsize = AtomicIsize::new(0);

    unsafe extern "system" fn drop_wnd_proc(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == winuser::WM_DROPFILES {
            let hdrop = wparam as shellapi::HDROP;
            let count = shellapi::DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
            for i in 0..count {
                let len = shellapi::DragQueryFileW(hdrop, i, null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                let copied = shellapi::DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                if copied > 0 {
                    buf.truncate(copied as usize);
                    push_dropped(PathBuf::from(OsString::from_wide(&buf)));
                }
            }
            shellapi::DragFinish(hdrop);
            return 0;
        }
        let old = OLD_PROC.load(Ordering::SeqCst);
        if old != 0 {
            let proc: winuser::WNDPROC = std::mem::transmute(old as *const ());
            winuser::CallWindowProcW(proc, hwnd, msg, wparam, lparam)
        } else {
            winuser::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }

    pub struct PlatformDrop {
        hwnd: HWND,
        old_proc: LONG_PTR,
        installed: bool,
    }

    impl Default for PlatformDrop {
        fn default() -> Self {
            Self {
                hwnd: null_mut(),
                old_proc: 0,
                installed: false,
            }
        }
    }

    impl PlatformDrop {
        pub fn new(window: &minifb::Window) -> Self {
            unsafe {
                let hwnd = window.get_window_handle() as HWND;
                if hwnd.is_null() {
                    return Self::default();
                }
                let old = winuser::GetWindowLongPtrW(hwnd, winuser::GWLP_WNDPROC);
                if old == 0 {
                    return Self::default();
                }
                OLD_PROC.store(old, Ordering::SeqCst);
                let prev = winuser::SetWindowLongPtrW(
                    hwnd,
                    winuser::GWLP_WNDPROC,
                    drop_wnd_proc as *const () as usize as LONG_PTR,
                );
                if prev == 0 {
                    return Self::default();
                }
                if prev != old {
                    OLD_PROC.store(prev, Ordering::SeqCst);
                }
                shellapi::DragAcceptFiles(hwnd, winapi::shared::minwindef::TRUE);
                Self {
                    hwnd,
                    old_proc: prev,
                    installed: true,
                }
            }
        }

        pub fn poll(&mut self, _window: &minifb::Window) {}
    }

    impl Drop for PlatformDrop {
        fn drop(&mut self) {
            if self.installed && self.old_proc != 0 {
                unsafe {
                    let current = winuser::GetWindowLongPtrW(self.hwnd, winuser::GWLP_WNDPROC);
                    let ours = drop_wnd_proc as *const () as usize as LONG_PTR;
                    if current == ours {
                        winuser::SetWindowLongPtrW(self.hwnd, winuser::GWLP_WNDPROC, self.old_proc);
                    }
                    shellapi::DragAcceptFiles(self.hwnd, 0);
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::ffi::{c_char, c_void, CStr};
    use std::os::unix::ffi::OsStrExt;

    extern "C" {
        fn loomtrak_install_drop(window: *mut c_void, cb: unsafe extern "C" fn(*const c_char));
    }

    unsafe extern "C" fn mac_drop_callback(path: *const c_char) {
        if path.is_null() {
            return;
        }
        let bytes = CStr::from_ptr(path).to_bytes();
        push_dropped(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)));
    }

    #[derive(Default)]
    pub struct PlatformDrop;

    impl PlatformDrop {
        pub fn new(window: &minifb::Window) -> Self {
            unsafe {
                loomtrak_install_drop(window.get_window_handle(), mac_drop_callback);
            }
            Self
        }

        pub fn poll(&mut self, _window: &minifb::Window) {}
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
mod platform {
    use super::*;

    #[derive(Default)]
    pub struct PlatformDrop;

    impl PlatformDrop {
        pub fn new(_window: &minifb::Window) -> Self {
            Self
        }

        pub fn poll(&mut self, _window: &minifb::Window) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unix_windows_and_percent_encoded_uri_lists() {
        let list = b"# comment\r\nfile:///home/me/My%20Kick.wav\r\nfile://localhost/tmp/Bass.wav\nfile:///C:/Users/Me/Snare%201.wav\nhttps://example.com/nope.wav\n";
        let paths = parse_text_uri_list(list);
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[0], PathBuf::from("/home/me/My Kick.wav"));
        assert_eq!(paths[1], PathBuf::from("/tmp/Bass.wav"));
        assert_eq!(paths[2], PathBuf::from("C:/Users/Me/Snare 1.wav"));
        assert!(parse_text_uri_list(b"").is_empty());
        assert!(parse_text_uri_list(b"not-a-uri").is_empty());
    }
}
