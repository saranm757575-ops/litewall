use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::config::{BackendKind, Config};

#[cfg(target_os = "linux")]
mod linux_wayland;
#[cfg(target_os = "linux")]
mod linux_x11;
#[cfg(target_os = "windows")]
mod windows_workerw;

#[derive(Debug, Clone, Copy)]
pub enum PlatformEvent {
    Resize(u32, u32),
    Close,
}

pub enum NativeSurface {
    #[cfg(target_os = "linux")]
    Wayland(linux_wayland::WaylandWindow),
    #[cfg(target_os = "linux")]
    X11(linux_x11::X11Window),
    #[cfg(target_os = "windows")]
    WorkerW(windows_workerw::WorkerWWindow),
}

impl NativeSurface {
    pub fn open(cfg: &Config) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            match cfg.backend {
                BackendKind::Wayland => {
                    return linux_wayland::WaylandWindow::new(cfg.width, cfg.height)
                        .map(NativeSurface::Wayland);
                }
                BackendKind::X11 => {
                    return linux_x11::X11Window::new(false, cfg.width, cfg.height)
                        .map(NativeSurface::X11);
                }
                BackendKind::Window => {
                    return linux_x11::X11Window::new(true, cfg.width, cfg.height)
                        .map(NativeSurface::X11);
                }
                BackendKind::WorkerW => {
                    return Err("WorkerW backend is only available on Windows".to_string());
                }
                BackendKind::Auto => {
                    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                        match linux_wayland::WaylandWindow::new(cfg.width, cfg.height) {
                            Ok(win) => return Ok(NativeSurface::Wayland(win)),
                            Err(err) => {
                                eprintln!("litewall: {err}");
                            }
                        }
                    }
                    if std::env::var_os("DISPLAY").is_some() {
                        return linux_x11::X11Window::new(false, cfg.width, cfg.height)
                            .map(NativeSurface::X11);
                    }
                    Err("no WAYLAND_DISPLAY or DISPLAY found (use --snapshot <path.png> for headless rendering)".to_string())
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            return match cfg.backend {
                BackendKind::Auto | BackendKind::WorkerW => {
                    windows_workerw::WorkerWWindow::new(false, cfg.width, cfg.height)
                        .map(NativeSurface::WorkerW)
                }
                BackendKind::Window => {
                    windows_workerw::WorkerWWindow::new(true, cfg.width, cfg.height)
                        .map(NativeSurface::WorkerW)
                }
                BackendKind::Wayland | BackendKind::X11 => {
                    Err("Wayland/X11 backends are only available on Linux".to_string())
                }
            };
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = cfg;
            Err("unsupported OS (supported: Linux X11/Wayland, Windows WorkerW)".to_string())
        }
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            Self::Wayland(_) => "wayland (wlr-layer-shell)",
            #[cfg(target_os = "linux")]
            Self::X11(_) => "x11",
            #[cfg(target_os = "windows")]
            Self::WorkerW(_) => "windows (WorkerW)",
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Wayland(w) => w.size(),
            #[cfg(target_os = "linux")]
            Self::X11(w) => w.size(),
            #[cfg(target_os = "windows")]
            Self::WorkerW(w) => w.size(),
        }
    }

    pub fn raw_handles(&self) -> (RawDisplayHandle, RawWindowHandle) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Wayland(w) => w.raw_handles(),
            #[cfg(target_os = "linux")]
            Self::X11(w) => w.raw_handles(),
            #[cfg(target_os = "windows")]
            Self::WorkerW(w) => w.raw_handles(),
        }
    }

    pub fn poll_events(&mut self) -> Vec<PlatformEvent> {
        match self {
            #[cfg(target_os = "linux")]
            Self::Wayland(w) => w.poll_events(),
            #[cfg(target_os = "linux")]
            Self::X11(w) => w.poll_events(),
            #[cfg(target_os = "windows")]
            Self::WorkerW(w) => w.poll_events(),
        }
    }
}
