//! The editor on Windows: WebView2 in the host's window. The host sizes windows in physical pixels
//! and tells the editor its scale, so sizes here are logical and multiplied by it at the edges.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::num::NonZeroIsize;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use nih_plug::prelude::ParentWindowHandle;
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GetClientRect, GetCursorPos, IsWindow, KillTimer, RegisterClassExW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetTimer, SetWindowPos, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_VISIBLE,
};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{Rect, WebContext, WebView};

use super::HOST_CHROME;
use crate::bridge::{Bridge, EditAction, page_zoom};

/// The host passes its scale on, and sizes to it are physical.
pub const HOST_SCALES: bool = true;

/// How often the open editor looks at the host's window (ms): see [`Keep::following`].
const FOLLOW_EVERY_MS: u32 = 100;

/// The class of CHIMERA's own window inside the host's, NUL-terminated UTF-16.
fn container_class() -> Vec<u16> {
    "CHIMERA_EDITOR\0".encode_utf16().collect()
}

/// CHIMERA's own window, filling the host's, for the webview to hang off instead of the host's.
///
/// wry's WebView2, dropped, sends its parent `WM_USER + 0x65` (to unhook a subclass it only installs
/// on a parent it isn't a child of: CHIMERA's case never installs it). In the host's window that
/// number is the host's own: FL Studio 2026 crashed in its own window code, jumping to an address in
/// its data, when the editor closed or reopened (showing the plugin, dropping MIDI on its channel,
/// rerouting its mixer track). This window takes it instead and passes everything to DefWindowProcW,
/// which also leaves nothing of CHIMERA's to call once the plugin is unloaded.
fn container(parent: View, (w, h): (u32, u32)) -> Option<View> {
    let class = container_class();
    // SAFETY: a class with DefWindowProcW (registering twice just fails), and a child of a window
    // the host keeps alive while the editor is open
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSEXW = zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, w.max(1) as i32, h.max(1) as i32, parent.get() as HWND, null_mut(), instance, null());
        NonZeroIsize::new(hwnd as isize)
    }
}

/// Size CHIMERA's window in the host's (physical pixels), if it has one.
fn size_container(view: View, (w, h): (u32, u32)) {
    let class = container_class();
    // SAFETY: looks among the host window's children for ours, and resizes it if found
    unsafe {
        let inner = FindWindowExW(view.get() as HWND, null_mut(), class.as_ptr(), null());
        if !inner.is_null() {
            SetWindowPos(inner, null_mut(), 0, 0, w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
        }
    }
}

/// The host's window.
pub type View = NonZeroIsize;

pub fn view(parent: ParentWindowHandle) -> Option<View> {
    let ParentWindowHandle::Win32Hwnd(hwnd) = parent else { return None };
    NonZeroIsize::new(hwnd as isize)
}

/// The host's window, as a window handle wry can attach to.
pub struct HostView(pub View);

impl HasWindowHandle for HostView {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the host keeps its window alive while the editor is open (we drop the webview first)
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn client(view: View) -> (u32, u32) {
    // SAFETY: a window, alive while the editor is open, and a RECT to fill
    let mut rect: RECT = unsafe { zeroed() };
    unsafe { GetClientRect(view.get() as HWND, &mut rect) };
    ((rect.right - rect.left).max(0) as u32, (rect.bottom - rect.top).max(0) as u32)
}

/// The size of the host's window (logical pixels).
pub fn view_size(view: View, scale: f64) -> (u32, u32) {
    let (w, h) = client(view);
    ((w as f64 / scale).round() as u32, (h as f64 / scale).round() as u32)
}

/// The pointer on screen (logical pixels, y downwards).
pub fn pointer(scale: f64) -> (f64, f64) {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: a POINT to fill
    unsafe { GetCursorPos(&mut at) };
    (at.x as f64 / scale, at.y as f64 / scale)
}

/// A size that fits on the screen in use, host's window included, even below the usual minimum: a
/// window hanging off the screen would have its grip there too. The screen is the pointer's: the
/// editor is asked its size before it has a window, just after it was opened from there.
pub fn fit_screen((width, height): (u32, u32), scale: f64) -> (u32, u32) {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: plain Win32 calls with structs to fill, sized as MONITORINFO wants
    let room = unsafe {
        GetCursorPos(&mut at);
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return (width, height);
        }
        info.rcWork
    };
    let (room_w, room_h) = ((room.right - room.left) as f64 / scale, (room.bottom - room.top) as f64 / scale);
    (width.min(room_w.max(0.0) as u32).max(1), height.min((room_h - HOST_CHROME).max(0.0) as u32).max(1))
}

pub fn after_build(webview: &WebView, size: (u32, u32)) {
    let _ = webview.zoom(page_zoom(size));
}

/// WebView2 takes Ctrl+C and the rest itself, and the page only asks on macOS.
pub fn edit(_webview: &WebView, _action: EditAction) {}

/// The monitor's DPI, which WebView2 scales the page by (96 is 100 %).
pub fn monitor_dpi(view: View) -> u32 {
    // SAFETY: a window, alive while the editor is open
    unsafe { GetDpiForWindow(view.get() as HWND) }.max(1)
}

/// The host's window changed size, or moved to a monitor with another scale. WebView2 doesn't follow
/// its parent by itself, so it fills the window here, in physical pixels. It scales the page by the
/// monitor's DPI, and the host may have chosen another scale for the editor (100 % on a 150 % monitor,
/// say), so the zoom undoes the difference as well as fitting the layout.
///
/// A host may attach the editor to a window it hasn't sized yet (FL Studio's CLAP host showed a blank
/// window, its VST3 one through clap-wrapper didn't): filling a window of no size would leave a
/// webview of no size, which never draws, so never polls, so never grows. Then it takes `size`, the
/// size the editor asked for, until the window has one of its own.
pub fn follow(webview: &WebView, view: View, size: (u32, u32), scale: f64) {
    let (w, h) = match client(view) {
        (w, h) if w > 1 && h > 1 => (w, h),
        _ => ((size.0 as f64 * scale).round() as u32, (size.1 as f64 * scale).round() as u32),
    };
    if w <= 1 || h <= 1 {
        return;
    }
    size_container(view, (w, h));
    let _ = webview.set_bounds(Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(w, h).into() });
    let _ = webview.zoom(page_zoom(((w as f64 / scale).round() as u32, (h as f64 / scale).round() as u32)) * scale * 96.0 / monitor_dpi(view) as f64);
}

/// An open editor's timer: the host's window it follows, and what was last fitted to it.
struct Following {
    timer: usize,
    view: View,
    scale: Arc<AtomicU32>,
    webview: Weak<RefCell<Option<WebView>>>,
    fitted: ((u32, u32), u32),
}

thread_local! {
    /// The open editors' timers, on the host's GUI thread, where the timers fire.
    static FOLLOWING: RefCell<Vec<Following>> = const { RefCell::new(Vec::new()) };
}

/// A timer of an open editor: fit the webview again if the host's window has changed.
unsafe extern "system" fn on_timer(_hwnd: HWND, _message: u32, timer: usize, _time: u32) {
    // called by Windows, through C: a panic can't unwind out of here and would end the host
    let _ = std::panic::catch_unwind(|| fit_from_timer(timer));
}

fn fit_from_timer(timer: usize) {
    // decided with the list borrowed, done without: wry may pump messages, and so run this again
    let due = FOLLOWING.try_with(|following| {
        let mut following = following.try_borrow_mut().ok()?;
        let f = following.iter_mut().find(|f| f.timer == timer)?;
        let scale = f32::from_bits(f.scale.load(Ordering::Relaxed)) as f64;
        let now = (view_size(f.view, scale), monitor_dpi(f.view));
        if now == f.fitted || now.0.0 <= 1 || now.0.1 <= 1 {
            return None;
        }
        f.fitted = now;
        Some((f.webview.clone(), f.view, now.0, scale))
    });
    let Ok(Some((webview, view, size, scale))) = due else { return };
    let Some(cell) = webview.upgrade() else { return };
    let Ok(webview) = cell.try_borrow() else { return };
    if let Some(webview) = webview.as_ref() {
        follow(webview, view, size, scale);
    }
}

/// What the open editor holds on to here: the webview's context, which says where WebView2 keeps its
/// data (by default that's beside the host's executable, which a host in Program Files can't write
/// to), and the timer that keeps it fitted to the host's window.
pub struct Keep {
    _context: WebContext,
    timer: usize,
    /// CHIMERA's window in the host's (see [`container`]), destroyed after the webview
    container: isize,
}

impl Keep {
    /// Fit the webview to the host's window from a timer as well as from the page's polls, which stop
    /// whenever the page doesn't draw.
    pub fn following(mut self, view: View, scale: Arc<AtomicU32>, webview: Weak<RefCell<Option<WebView>>>) -> Keep {
        // SAFETY: a thread timer with a callback, on the GUI thread the host pumps messages on
        let timer = unsafe { SetTimer(null_mut(), 0, FOLLOW_EVERY_MS, Some(on_timer)) };
        if timer != 0 {
            let added = FOLLOWING.try_with(|following| match following.try_borrow_mut() {
                Ok(mut following) => {
                    following.push(Following { timer, view, scale, webview, fitted: ((0, 0), 0) });
                    true
                }
                Err(_) => false,
            });
            if added == Ok(true) {
                self.timer = timer;
            } else {
                // SAFETY: the timer just set, on this thread
                unsafe { KillTimer(null_mut(), timer) };
            }
        }
        self
    }
}

impl Drop for Keep {
    fn drop(&mut self) {
        // the webview is gone by now (`Open` drops it first), with its message to this window
        if self.container != 0 {
            // SAFETY: our own window, if the host hasn't destroyed it with its own
            unsafe {
                let hwnd = self.container as HWND;
                if IsWindow(hwnd) != 0 {
                    DestroyWindow(hwnd);
                }
            }
        }
        if self.timer != 0 {
            // SAFETY: our own timer, killed on the thread that set it
            unsafe { KillTimer(null_mut(), self.timer) };
            let timer = self.timer;
            // try_: the editor may close while its thread is ending, after thread-locals are gone
            let _ = FOLLOWING.try_with(|following| {
                if let Ok(mut following) = following.try_borrow_mut() {
                    following.retain(|f| f.timer != timer);
                }
            });
        }
    }
}

pub fn open(view: View, size: (u32, u32), scale: f64, bridge: Arc<Bridge>, webview: Rc<RefCell<Option<WebView>>>) -> Keep {
    let folder = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CHIMERA").join("WebView2"));
    let mut context = WebContext::new(folder);
    let fill = match client(view) {
        (w, h) if w > 1 && h > 1 => (w, h),
        _ => ((size.0 as f64 * scale).round() as u32, (size.1 as f64 * scale).round() as u32),
    };
    // the webview in CHIMERA's own window; in the host's only if that couldn't be made
    let inner = container(view, fill);
    let built = super::build(inner.unwrap_or(view), size, &bridge, Some(&mut context));
    // wry turned the logical bounds into pixels by the monitor's DPI, not the host's scale
    if let Some(built) = &built {
        follow(built, view, size, scale);
    }
    *webview.borrow_mut() = built;
    Keep { _context: context, timer: 0, container: inner.map_or(0, |v| v.get()) }
}
