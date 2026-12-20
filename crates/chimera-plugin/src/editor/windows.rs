//! The editor on Windows: WebView2 in the host's window. The host sizes windows in physical pixels
//! and tells the editor its scale, so sizes here are logical and multiplied by it at the edges.

use std::cell::{Cell, RefCell};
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
use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW, GetModuleHandleW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GetClassInfoExW, GetClientRect, GetCursorPos, IsWindow, KillTimer, RegisterClassExW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetTimer, SetWindowPos, UnregisterClassW, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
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

/// Keep CHIMERA's DLL loaded until the host exits, once an editor has opened.
///
/// Windows kept calling into it after FL Studio had unloaded it: WER's report named the faulting
/// module `CHIMERA.clap_unloaded`, exception c000041d (an exception in a callback from the system).
/// wry registers its container's window class (`WRY_WEBVIEW`) under the host's module, with its window
/// procedure in ours, and never unregisters it: the class outlives the DLL, and the next editor's
/// window, made from it, called the old procedure. WebView2 can also call its handlers late. Pinned,
/// whatever Windows still holds stays code.
fn pin_module() {
    static PINNED: std::sync::Once = std::sync::Once::new();
    PINNED.call_once(|| {
        let mut module = null_mut();
        // SAFETY: names this DLL by an address in it, and pins it; the handle needn't be freed
        unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, pin_module as *const () as *const u16, &mut module) };
    });
}

/// Unregister wry's window class if its window procedure is in a DLL that's gone: a copy of CHIMERA
/// from before the pin, or another wry plugin, unloaded since it registered it. wry registers it
/// again, with ours, when it makes the window.
fn forget_stale_wry_class() {
    let class: Vec<u16> = "WRY_WEBVIEW\0".encode_utf16().collect();
    // SAFETY: reads the class wry registers under the host's module, asks whether the module its
    // window procedure lies in is still loaded (without taking a reference), and unregisters it if not
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSEXW = zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        if GetClassInfoExW(instance, class.as_ptr(), &mut wc) == 0 {
            return;
        }
        let Some(procedure) = wc.lpfnWndProc else { return };
        let mut owner = null_mut();
        let loaded = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, procedure as *const () as *const u16, &mut owner) != 0;
        if !loaded {
            UnregisterClassW(class.as_ptr(), instance);
        }
    }
}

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
    let bounds = webview.set_bounds(Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(w, h).into() });
    let zoom = page_zoom(((w as f64 / scale).round() as u32, (h as f64 / scale).round() as u32)) * scale * 96.0 / monitor_dpi(view) as f64;
    let zoomed = webview.zoom(zoom);
    trace(&format!("follow: client {:?}, fitted {w}x{h}, scale {scale}, dpi {}, zoom {zoom:.4}: bounds {bounds:?}, zoom {zoomed:?}", client(view), monitor_dpi(view)));
}

/// A line in the file `CHIMERA_EDITOR_LOG` names, if it's set: what the editor did, for a test to show.
pub fn trace(line: &str) {
    if let Some(path) = std::env::var_os("CHIMERA_EDITOR_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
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
        Some((f.webview.clone(), f.view, now, scale))
    });
    let Ok(Some((webview, view, now, scale))) = due else { return };
    let Some(cell) = webview.upgrade() else { return };
    let Ok(webview) = cell.try_borrow() else { return };
    // fitted only once there's a webview to fit: it's built after the timer starts
    if let Some(webview) = webview.as_ref() {
        follow(webview, view, now.0, scale);
        let _ = FOLLOWING.try_with(|following| {
            if let Ok(mut following) = following.try_borrow_mut()
                && let Some(f) = following.iter_mut().find(|f| f.timer == timer)
            {
                f.fitted = now;
            }
        });
    }
}

/// How long after the host opens the editor the webview is built (ms): see [`open`].
const BUILD_AFTER_MS: u32 = 50;

/// Between an editor's opening and its webview's build: shared by the [`Keep`] and the build, so
/// either can learn the other has gone.
struct Life {
    /// the host closed the editor
    closed: Cell<bool>,
    /// wry is building the webview, pumping the host's messages meanwhile
    building: Cell<bool>,
    /// CHIMERA's window in the host's (see [`container`]), or 0
    container: isize,
}

impl Life {
    /// Destroy CHIMERA's window, if the host hasn't already with its own.
    fn destroy_container(&self) {
        if self.container != 0 {
            // SAFETY: our own window, checked to still exist, on its thread
            unsafe {
                let hwnd = self.container as HWND;
                if IsWindow(hwnd) != 0 {
                    DestroyWindow(hwnd);
                }
            }
        }
    }
}

/// What a deferred build needs.
struct Pending {
    timer: usize,
    view: View,
    parent: View,
    size: (u32, u32),
    scale: f64,
    bridge: Arc<Bridge>,
    webview: Rc<RefCell<Option<WebView>>>,
    context: Rc<RefCell<WebContext>>,
    life: Rc<Life>,
}

thread_local! {
    /// Editors opened but not built yet, on the host's GUI thread.
    static PENDING: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

/// The build's timer, called by Windows through C: a panic can't unwind out of here.
unsafe extern "system" fn on_build_timer(_hwnd: HWND, _message: u32, timer: usize, _time: u32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_pending(timer)));
}

fn build_pending(timer: usize) {
    // SAFETY: our own one-shot timer, on the thread that set it
    unsafe { KillTimer(null_mut(), timer) };
    let taken = PENDING.try_with(|pending| {
        let mut pending = pending.try_borrow_mut().ok()?;
        let at = pending.iter().position(|p| p.timer == timer)?;
        Some(pending.remove(at))
    });
    let Ok(Some(p)) = taken else { return };
    build(p);
}

/// Build a pending editor's webview, unless its window has gone.
fn build(p: Pending) {
    // SAFETY: asks whether a window handle still names a window
    if p.life.closed.get() || unsafe { IsWindow(p.parent.get() as HWND) } == 0 {
        return;
    }
    pin_module();
    forget_stale_wry_class();
    // wry waits for WebView2 by pumping the host's messages: the host may close the editor meanwhile
    p.life.building.set(true);
    let built = match p.context.try_borrow_mut() {
        Ok(mut context) => super::build(p.parent, p.size, &p.bridge, Some(&mut context)),
        Err(_) => None,
    };
    p.life.building.set(false);
    trace(&format!("built: {}, asked {:?} at scale {}", built.is_some(), p.size, p.scale));
    // SAFETY: as above
    let gone = p.life.closed.get() || unsafe { IsWindow(p.parent.get() as HWND) } == 0;
    if gone {
        // its window went while it was being built: let it go, then the window it was left to us
        drop(built);
        if p.life.closed.get() {
            p.life.destroy_container();
        }
        return;
    }
    // wry turned the logical bounds into pixels by the monitor's DPI, not the host's scale
    if let Some(built) = &built {
        follow(built, p.view, p.size, p.scale);
    }
    if let Ok(mut cell) = p.webview.try_borrow_mut() {
        *cell = built;
    }
}

/// What the open editor holds on to here: the webview's context, which says where WebView2 keeps its
/// data (by default that's beside the host's executable, which a host in Program Files can't write
/// to), the timer that keeps it fitted to the host's window, and the webview's build until it's done.
pub struct Keep {
    _context: Rc<RefCell<WebContext>>,
    timer: usize,
    build_timer: usize,
    life: Rc<Life>,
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
        self.life.closed.set(true);
        if self.build_timer != 0 {
            // not built yet: it never will be
            // SAFETY: our own timer, killed on the thread that set it
            unsafe { KillTimer(null_mut(), self.build_timer) };
            let timer = self.build_timer;
            let _ = PENDING.try_with(|pending| {
                if let Ok(mut pending) = pending.try_borrow_mut() {
                    pending.retain(|p| p.timer != timer);
                }
            });
        }
        // the webview is gone by now (`Open` drops it first), with its message to this window. Mid-build
        // (the host closed the editor while wry pumped its messages), the build lets it go when it returns.
        if !self.life.building.get() {
            self.life.destroy_container();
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

/// Open the editor in the host's window: CHIMERA's own window at once, the webview in it a moment
/// later, from a timer.
///
/// Building a WebView2 waits for it by pumping the thread's messages (webview2-com's wait_with_pump).
/// Inside the host's call to open the editor, that ran the host's own handlers in the middle of its
/// opening the editor: FL Studio 2026 crashed later in its own code (executing an address in its
/// data), on showing CHIMERA, a second click, MIDI dropped on its channel, or moving focus off it.
/// Plugins on HISE and iPlug2 hit the same in FL Studio, and HISE's way out was this: build after the
/// host's call has returned. If the host closes the editor before or while it's built, the build
/// lets it go.
pub fn open(view: View, size: (u32, u32), scale: f64, bridge: Arc<Bridge>, webview: Rc<RefCell<Option<WebView>>>) -> Keep {
    // before anything of ours is handed to Windows: the timers below, then the webview
    pin_module();
    let folder = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CHIMERA").join("WebView2"));
    let context = Rc::new(RefCell::new(WebContext::new(folder)));
    let fill = match client(view) {
        (w, h) if w > 1 && h > 1 => (w, h),
        _ => ((size.0 as f64 * scale).round() as u32, (size.1 as f64 * scale).round() as u32),
    };
    // the webview in CHIMERA's own window; in the host's only if that couldn't be made
    let inner = container(view, fill);
    let life = Rc::new(Life { closed: Cell::new(false), building: Cell::new(false), container: inner.map_or(0, |v| v.get()) });
    // SAFETY: a one-shot thread timer with a callback, on the GUI thread the host pumps messages on
    let timer = unsafe { SetTimer(null_mut(), 0, BUILD_AFTER_MS, Some(on_build_timer)) };
    let pending = Pending { timer, view, parent: inner.unwrap_or(view), size, scale, bridge, webview, context: context.clone(), life: life.clone() };
    // queued for the timer, or handed back if there's no timer or no list to put it in
    let unqueued = if timer == 0 {
        Some(pending)
    } else {
        let mut slot = Some(pending);
        let _ = PENDING.try_with(|list| {
            if let Ok(mut list) = list.try_borrow_mut() {
                list.extend(slot.take());
            }
        });
        slot
    };
    let queued = unqueued.is_none();
    if let Some(pending) = unqueued {
        if timer != 0 {
            // SAFETY: the timer just set, on this thread
            unsafe { KillTimer(null_mut(), timer) };
        }
        // as before the timer: at once, inside the host's call
        build(pending);
    }
    Keep { _context: context, timer: 0, build_timer: if queued { timer } else { 0 }, life }
}
