use std::ffi::c_void;
use std::ptr::NonNull;

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};
use wayland_client::protocol::{wl_compositor, wl_output, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, Event as LayerSurfaceEvent, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use crate::platform::PlatformEvent;

pub struct WaylandWindow {
    conn: Connection,
    event_queue: EventQueue<WaylandState>,
    state: WaylandState,
    wl_surface: wl_surface::WlSurface,
    _layer_surface: ZwlrLayerSurfaceV1,
}

struct WaylandState {
    compositor: Option<wl_compositor::WlCompositor>,
    layer_shell: Option<ZwlrLayerShellV1>,
    output: Option<wl_output::WlOutput>,
    width: u32,
    height: u32,
    configured: bool,
    closed: bool,
    pending_resize: Option<(u32, u32)>,
}

impl WaylandWindow {
    pub fn new(req_width: u32, req_height: u32) -> Result<Self, String> {
        let conn = Connection::connect_to_env()
            .map_err(|e| format!("failed to connect to Wayland compositor: {e}"))?;
        let mut event_queue = conn.new_event_queue::<WaylandState>();
        let qh = event_queue.handle();
        let display = conn.display();
        let _registry = display.get_registry(&qh, ());

        let mut state = WaylandState {
            compositor: None,
            layer_shell: None,
            output: None,
            width: req_width.max(320),
            height: req_height.max(240),
            configured: false,
            closed: false,
            pending_resize: None,
        };

        event_queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Wayland initial roundtrip failed: {e}"))?;

        let compositor = state
            .compositor
            .clone()
            .ok_or_else(|| "Wayland compositor missing wl_compositor".to_string())?;
        let layer_shell = state.layer_shell.clone().ok_or_else(|| {
            "Wayland compositor does not support zwlr_layer_shell_v1 (falling back to X11/XWayland)"
                .to_string()
        })?;

        let wl_surface = compositor.create_surface(&qh, ());
        let layer_surface = layer_shell.get_layer_surface(
            &wl_surface,
            state.output.as_ref(),
            Layer::Background,
            "litewall".to_string(),
            &qh,
            (),
        );

        // Anchor to all edges and ignore panel exclusive zones so wallpaper fills the monitor.
        layer_surface.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer_surface.set_exclusive_zone(-1);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer_surface.set_size(0, 0);
        wl_surface.commit();

        event_queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Wayland layer surface configure failed: {e}"))?;

        if !state.configured {
            event_queue
                .roundtrip(&mut state)
                .map_err(|e| format!("Wayland second configure roundtrip failed: {e}"))?;
        }

        Ok(Self {
            conn,
            event_queue,
            state,
            wl_surface,
            _layer_surface: layer_surface,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.state.width, self.state.height)
    }

    pub fn raw_handles(&self) -> (RawDisplayHandle, RawWindowHandle) {
        let display_ptr = self.conn.backend().display_ptr() as *mut c_void;
        let surface_ptr = self.wl_surface.id().as_ptr() as *mut c_void;
        let display = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            NonNull::new(display_ptr).expect("wl_display pointer is non-null"),
        ));
        let window = RawWindowHandle::Wayland(WaylandWindowHandle::new(
            NonNull::new(surface_ptr).expect("wl_surface pointer is non-null"),
        ));
        (display, window)
    }

    pub fn poll_events(&mut self) -> Vec<PlatformEvent> {
        let _ = self.event_queue.dispatch_pending(&mut self.state);
        if let Some(guard) = self.conn.prepare_read() {
            let _ = guard.read();
            let _ = self.event_queue.dispatch_pending(&mut self.state);
        }
        let mut events = Vec::new();
        if let Some((w, h)) = self.state.pending_resize.take() {
            events.push(PlatformEvent::Resize(w, h));
        }
        if self.state.closed {
            events.push(PlatformEvent::Close);
        }
        events
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" if state.compositor.is_none() => {
                    state.compositor =
                        Some(registry.bind::<wl_compositor::WlCompositor, _, _>(name, version.min(4), qh, ()));
                }
                "zwlr_layer_shell_v1" if state.layer_shell.is_none() => {
                    state.layer_shell =
                        Some(registry.bind::<ZwlrLayerShellV1, _, _>(name, version.min(4), qh, ()));
                }
                "wl_output" if state.output.is_none() => {
                    state.output =
                        Some(registry.bind::<wl_output::WlOutput, _, _>(name, version.min(3), qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, ()> for WaylandState {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Mode { width, height, .. } = event {
            if !state.configured && width > 0 && height > 0 {
                state.width = width as u32;
                state.height = height as u32;
            }
        }
    }
}

impl Dispatch<ZwlrLayerShellV1, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &ZwlrLayerShellV1,
        _: wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for WaylandState {
    fn event(
        state: &mut Self,
        surface: &ZwlrLayerSurfaceV1,
        event: LayerSurfaceEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            LayerSurfaceEvent::Configure {
                serial,
                width,
                height,
            } => {
                surface.ack_configure(serial);
                let nw = if width > 0 { width } else { state.width };
                let nh = if height > 0 { height } else { state.height };
                if state.configured && (nw != state.width || nh != state.height) {
                    state.pending_resize = Some((nw, nh));
                }
                state.width = nw;
                state.height = nh;
                state.configured = true;
            }
            LayerSurfaceEvent::Closed => {
                state.closed = true;
            }
            _ => {}
        }
    }
}
