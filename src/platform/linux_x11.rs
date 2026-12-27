use std::ffi::c_void;
use std::num::NonZeroU32;
use std::ptr::NonNull;

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, XcbDisplayHandle, XcbWindowHandle,
};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt, CreateWindowAux,
    EventMask, PropMode, StackMode, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as WrapperConnectionExt;
use x11rb::xcb_ffi::XCBConnection;

use crate::platform::PlatformEvent;

pub struct X11Window {
    conn: XCBConnection,
    screen_num: usize,
    window: u32,
    wm_delete_window: u32,
    width: u32,
    height: u32,
    preview: bool,
}

impl X11Window {
    pub fn new(preview: bool, req_width: u32, req_height: u32) -> Result<Self, String> {
        let (conn, screen_num) =
            XCBConnection::connect(None).map_err(|e| format!("failed to connect to X11: {e}"))?;

        let screen = &conn.setup().roots[screen_num];
        let (width, height) = if preview {
            (req_width.max(320), req_height.max(240))
        } else {
            (screen.width_in_pixels as u32, screen.height_in_pixels as u32)
        };

        let window = conn
            .generate_id()
            .map_err(|e| format!("failed to generate X11 window id: {e}"))?;

        let mut events = EventMask::STRUCTURE_NOTIFY | EventMask::EXPOSURE;
        if preview {
            events |= EventMask::KEY_PRESS;
        }

        let aux = CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .event_mask(events);

        conn.create_window(
            screen.root_depth,
            window,
            screen.root,
            0,
            0,
            width as u16,
            height as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &aux,
        )
        .map_err(|e| format!("failed to create X11 window: {e}"))?;

        let wm_protocols = intern_atom(&conn, "WM_PROTOCOLS")?;
        let wm_delete_window = intern_atom(&conn, "WM_DELETE_WINDOW")?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            wm_protocols,
            AtomEnum::ATOM,
            &[wm_delete_window],
        )
        .map_err(|e| format!("failed to set WM_PROTOCOLS: {e}"))?;

        let _ = conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            if preview {
                b"litewall preview"
            } else {
                b"litewall"
            },
        );

        if !preview {
            configure_desktop_hints(&conn, window)?;
        }

        conn.map_window(window)
            .map_err(|e| format!("failed to map X11 window: {e}"))?;

        if !preview {
            // Keep the wallpaper window at the bottom of the X11 stacking order.
            let _ = conn.configure_window(
                window,
                &ConfigureWindowAux::new().stack_mode(StackMode::BELOW),
            );
            // Ignore pointer/input focus on the wallpaper window if supported.
            let _ = conn.change_window_attributes(
                window,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
            );
        }

        conn.flush()
            .map_err(|e| format!("failed to flush X11 connection: {e}"))?;

        Ok(Self {
            conn,
            screen_num,
            window,
            wm_delete_window,
            width,
            height,
            preview,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn raw_handles(&self) -> (RawDisplayHandle, RawWindowHandle) {
        let raw_conn = self.conn.get_raw_xcb_connection() as *mut c_void;
        let display = RawDisplayHandle::Xcb(XcbDisplayHandle::new(
            NonNull::new(raw_conn),
            self.screen_num as i32,
        ));
        let win_id = NonZeroU32::new(self.window).expect("X11 window id is non-zero");
        let window = RawWindowHandle::Xcb(XcbWindowHandle::new(win_id));
        (display, window)
    }

    pub fn poll_events(&mut self) -> Vec<PlatformEvent> {
        let mut out = Vec::new();
        while let Ok(Some(ev)) = self.conn.poll_for_event() {
            match ev {
                Event::ConfigureNotify(cfg) => {
                    let nw = cfg.width as u32;
                    let nh = cfg.height as u32;
                    if nw > 0 && nh > 0 && (nw != self.width || nh != self.height) {
                        self.width = nw;
                        self.height = nh;
                        out.push(PlatformEvent::Resize(nw, nh));
                    }
                    if !self.preview {
                        let _ = self.conn.configure_window(
                            self.window,
                            &ConfigureWindowAux::new().stack_mode(StackMode::BELOW),
                        );
                    }
                }
                Event::ClientMessage(msg) => {
                    if msg.data.as_data32()[0] == self.wm_delete_window {
                        out.push(PlatformEvent::Close);
                    }
                }
                Event::KeyPress(kp) if self.preview => {
                    // Escape (keycode 9) or 'q' (keycode 24) on standard evdev/X11 keymaps
                    if kp.detail == 9 || kp.detail == 24 {
                        out.push(PlatformEvent::Close);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

fn intern_atom(conn: &XCBConnection, name: &str) -> Result<u32, String> {
    conn.intern_atom(false, name.as_bytes())
        .map_err(|e| format!("intern_atom({name}) failed: {e}"))?
        .reply()
        .map(|r| r.atom)
        .map_err(|e| format!("intern_atom({name}) reply failed: {e}"))
}

fn configure_desktop_hints(conn: &XCBConnection, window: u32) -> Result<(), String> {
    let wm_type = intern_atom(conn, "_NET_WM_WINDOW_TYPE")?;
    let wm_type_desktop = intern_atom(conn, "_NET_WM_WINDOW_TYPE_DESKTOP")?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        wm_type,
        AtomEnum::ATOM,
        &[wm_type_desktop],
    )
    .map_err(|e| format!("failed to set _NET_WM_WINDOW_TYPE_DESKTOP: {e}"))?;

    let wm_state = intern_atom(conn, "_NET_WM_STATE")?;
    let states = [
        intern_atom(conn, "_NET_WM_STATE_BELOW")?,
        intern_atom(conn, "_NET_WM_STATE_STICKY")?,
        intern_atom(conn, "_NET_WM_STATE_SKIP_TASKBAR")?,
        intern_atom(conn, "_NET_WM_STATE_SKIP_PAGER")?,
    ];
    conn.change_property32(PropMode::REPLACE, window, wm_state, AtomEnum::ATOM, &states)
        .map_err(|e| format!("failed to set _NET_WM_STATE: {e}"))?;

    // Pin to all virtual desktops (0xFFFFFFFF per EWMH spec).
    let wm_desktop = intern_atom(conn, "_NET_WM_DESKTOP")?;
    let _ = conn.change_property32(
        PropMode::REPLACE,
        window,
        wm_desktop,
        AtomEnum::CARDINAL,
        &[0xFFFF_FFFF],
    );

    Ok(())
}
