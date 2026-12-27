use std::ffi::OsStr;
use std::num::NonZeroIsize;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW,
    FindWindowW, GetSystemMetrics, PeekMessageW, PostQuitMessage, RegisterClassW,
    SendMessageTimeoutW, SetParent, SetWindowPos, ShowWindow, TranslateMessage, CW_USEDEFAULT,
    HWND_TOP, MSG, PM_REMOVE, SMTO_NORMAL, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_SHOW, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_QUIT, WM_SIZE, WNDCLASSW,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::platform::PlatformEvent;

pub struct WorkerWWindow {
    hwnd: HWND,
    hinstance: *mut core::ffi::c_void,
    width: u32,
    height: u32,
}

impl WorkerWWindow {
    pub fn new(preview: bool, req_width: u32, req_height: u32) -> Result<Self, String> {
        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class_name = to_wide("LiteWallWindowClass");

            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance,
                lpszClassName: class_name.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);

            let (style, width, height, parent) = if preview {
                (
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    req_width.max(320),
                    req_height.max(240),
                    null_mut(),
                )
            } else {
                let workerw = locate_workerw()
                    .ok_or_else(|| "failed to locate Windows WorkerW desktop host".to_string())?;
                let w = GetSystemMetrics(SM_CXSCREEN).max(1) as u32;
                let h = GetSystemMetrics(SM_CYSCREEN).max(1) as u32;
                (
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                    w,
                    h,
                    workerw,
                )
            };

            let title = to_wide(if preview { "litewall preview" } else { "litewall" });
            let hwnd = if preview {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    style,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    width as i32,
                    height as i32,
                    null_mut(),
                    null_mut(),
                    hinstance,
                    null(),
                )
            } else {
                // Create borderless popup first or child directly inside WorkerW.
                let h = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                    0,
                    0,
                    width as i32,
                    height as i32,
                    null_mut(),
                    null_mut(),
                    hinstance,
                    null(),
                );
                if !h.is_null() {
                    SetParent(h, parent);
                    let mut origin = POINT { x: 0, y: 0 };
                    ScreenToClient(parent, &mut origin);
                    SetWindowPos(
                        h,
                        HWND_TOP,
                        origin.x,
                        origin.y,
                        width as i32,
                        height as i32,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    ShowWindow(h, SW_SHOW);
                }
                h
            };

            if hwnd.is_null() {
                return Err("CreateWindowExW failed".to_string());
            }

            let _ = style; // Keep explicit branch clarity above
            Ok(Self {
                hwnd,
                hinstance: hinstance as *mut core::ffi::c_void,
                width,
                height,
            })
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn raw_handles(&self) -> (RawDisplayHandle, RawWindowHandle) {
        let display = RawDisplayHandle::Windows(WindowsDisplayHandle::new());
        let mut handle =
            Win32WindowHandle::new(NonZeroIsize::new(self.hwnd as isize).expect("non-null HWND"));
        handle.hinstance = NonZeroIsize::new(self.hinstance as isize);
        let window = RawWindowHandle::Win32(handle);
        (display, window)
    }

    pub fn poll_events(&mut self) -> Vec<PlatformEvent> {
        let mut out = Vec::new();
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    out.push(PlatformEvent::Close);
                } else if msg.message == WM_SIZE {
                    let nw = (msg.lParam & 0xFFFF) as u32;
                    let nh = ((msg.lParam >> 16) & 0xFFFF) as u32;
                    if nw > 0 && nh > 0 && (nw != self.width || nh != self.height) {
                        self.width = nw;
                        self.height = nh;
                        out.push(PlatformEvent::Resize(nw, nh));
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        out
    }
}

impl Drop for WorkerWWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

/// Spawn and locate the WorkerW window sitting directly behind desktop icons.
/// Handles both classic Windows 10/11 sibling WorkerW and Windows 11 24H2+ child WorkerW.
unsafe fn locate_workerw() -> Option<HWND> {
    let progman_cls = to_wide("Progman");
    let progman = FindWindowW(progman_cls.as_ptr(), null());
    if progman.is_null() {
        return None;
    }

    // Undocumented message asking Explorer/Progman to spawn the WorkerW layer behind icons.
    let mut result: usize = 0;
    SendMessageTimeoutW(progman, 0x052C, 0x0D, 0x01, SMTO_NORMAL, 1000, &mut result);

    let workerw_cls = to_wide("WorkerW");
    let defview_cls = to_wide("SHELLDLL_DefView");

    // 1. Classic path: top-level sibling WorkerW right after the window owning SHELLDLL_DefView.
    let mut found: HWND = null_mut();
    let mut ctx = WorkerSearch {
        defview_cls: defview_cls.as_ptr(),
        workerw_cls: workerw_cls.as_ptr(),
        result: &mut found,
    };
    EnumWindows(Some(enum_windows_cb), &mut ctx as *mut WorkerSearch as LPARAM);
    if !found.is_null() {
        return Some(found);
    }

    // 2. Windows 11 24H2+ path: WorkerW can be a direct child of Progman.
    let child_workerw = FindWindowExW(progman, null_mut(), workerw_cls.as_ptr(), null());
    if !child_workerw.is_null() {
        return Some(child_workerw);
    }

    // Final fallback: parent directly to Progman.
    Some(progman)
}

struct WorkerSearch {
    defview_cls: *const u16,
    workerw_cls: *const u16,
    result: *mut HWND,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut WorkerSearch);
    let defview = FindWindowExW(hwnd, null_mut(), ctx.defview_cls, null());
    if !defview.is_null() {
        let sibling = FindWindowExW(null_mut(), hwnd, ctx.workerw_cls, null());
        if !sibling.is_null() {
            *ctx.result = sibling;
            return 0; // stop enumeration
        }
    }
    1
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_KEYDOWN if wparam as u32 == 0x1B => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
