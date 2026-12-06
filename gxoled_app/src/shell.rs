//! Small pieces of the Windows shell GxOled needs outside its settings window: the message pump of the main
//! thread, the tray-click hook, links, message boxes and the donation QR code. They lived in the classic settings
//! window, which v1.1.0 removed.
#![cfg(target_os = "windows")]

use std::{
    ffi::c_void,
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicIsize, AtomicU8, Ordering},
        mpsc::Sender,
    },
};

use super::{ConfigUiMode, MenuEvent};

type Handle = *mut c_void;

const WM_TRAYICON: u32 = 0x0401; // SDL 3.4 Windows tray callback: WM_USER + 1
const WM_LBUTTONUP: isize = 0x0202;
const WM_LBUTTONDBLCLK: isize = 0x0203;
const WM_CONTEXTMENU: isize = 0x007b;
const GWLP_WNDPROC: i32 = -4;
const PM_REMOVE: u32 = 1;
const MB_ICONERROR: u32 = 0x10;
const SW_SHOWNORMAL: i32 = 1;

pub const PROJECT_URL: &str = "https://github.com/Bocha-Boston/GxOled-Steelseries-Oled-Control-Panel";
const KOFI_URL: &str = "https://ko-fi.com/";

#[repr(C)]
struct Message {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point_x: i32,
    point_y: i32,
    private: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn PeekMessageW(msg: *mut Message, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Message) -> i32;
    fn DispatchMessageW(msg: *const Message) -> isize;
    fn DefWindowProcW(hwnd: Handle, message: u32, w: usize, l: isize) -> isize;
    fn FindWindowExW(parent: Handle, after: Handle, cls: *const u16, name: *const u16) -> Handle;
    fn GetWindowThreadProcessId(hwnd: Handle, pid: *mut u32) -> u32;
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    fn CallWindowProcW(proc: isize, hwnd: Handle, message: u32, w: usize, l: isize) -> isize;
    fn MessageBoxW(hwnd: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: Handle, operation: *const u16, file: *const u16, parameters: *const u16, dir: *const u16, show: i32) -> Handle;
}

static TX: OnceLock<Sender<MenuEvent>> = OnceLock::new();
static TRAY_MODE: AtomicU8 = AtomicU8::new(0);
static PREV_TRAY_PROC: AtomicIsize = AtomicIsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Where tray clicks that open the settings window are sent.
pub fn set_sender(tx: Sender<MenuEvent>) {
    let _ = TX.set(tx);
}

/// Pump the window messages of this thread (the settings window, the profile editor and SDL's tray window).
pub fn pump() {
    let mut msg = Message { hwnd: ptr::null_mut(), message: 0, wparam: 0, lparam: 0, time: 0, point_x: 0, point_y: 0, private: 0 };
    unsafe {
        while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// SDL 3.4 has no left-click hook. On Windows its tray is an `SDL_TRAY` hidden HWND and WM_USER+1 is its shell
/// notification. Subclass *only* this HWND in the current process; always forward commands and shell lifecycle
/// messages to SDL. This is intentionally version-pinned to SDL 3.4.
unsafe extern "system" fn tray_proc(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_TRAYICON {
        let click = l & 0xffff;
        let mode = TRAY_MODE.load(Ordering::Relaxed);
        let window_click = (click == WM_LBUTTONUP && mode != 0)
            || (click == WM_CONTEXTMENU && mode == 1)
            || (click == WM_LBUTTONDBLCLK && mode == 2);
        if window_click {
            if let Some(tx) = TX.get() {
                let _ = tx.send(MenuEvent::OpenSettings);
            }
            return 0;
        }
    }
    let old = PREV_TRAY_PROC.load(Ordering::Acquire);
    if old != 0 { unsafe { CallWindowProcW(old, hwnd, msg, w, l) } } else { unsafe { DefWindowProcW(hwnd, msg, w, l) } }
}

/// Which tray clicks open the settings window (App Opening Mode).
pub fn set_tray_mode(mode: ConfigUiMode) {
    TRAY_MODE.store(
        match mode {
            ConfigUiMode::Tray => 0,
            ConfigUiMode::Window => 1,
            ConfigUiMode::Hybrid => 2,
        },
        Ordering::Relaxed,
    );
}

/// Hook the tray icon's window (once) so a left click can open the settings window.
pub fn install_tray_hook(mode: ConfigUiMode) {
    set_tray_mode(mode);
    if PREV_TRAY_PROC.load(Ordering::Acquire) != 0 {
        return;
    }
    let cls = wide("SDL_TRAY");
    let mut after = ptr::null_mut();
    loop {
        let hwnd = unsafe { FindWindowExW(ptr::null_mut(), after, cls.as_ptr(), ptr::null()) };
        if hwnd.is_null() {
            break;
        }
        after = hwnd;
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == unsafe { GetCurrentProcessId() } {
            let old = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, tray_proc as *const () as usize as isize) };
            if old != 0 {
                PREV_TRAY_PROC.store(old, Ordering::Release);
            }
            break;
        }
    }
}

fn open_url(url: &str) {
    let (url, op) = (wide(url), wide("open"));
    unsafe { ShellExecuteW(ptr::null_mut(), op.as_ptr(), url.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL) };
}

pub fn open_github() {
    open_url(PROJECT_URL);
}

pub fn open_kofi() {
    open_url(KOFI_URL);
}

fn message_box(title: &str, message: &str, kind: u32) {
    let (title, message) = (wide(title), wide(message));
    unsafe { MessageBoxW(ptr::null_mut(), message.as_ptr(), title.as_ptr(), kind) };
}

pub fn error_box(title: &str, message: &str) {
    message_box(title, message, MB_ICONERROR);
}

fn decode_qr_png(contents: &[u8]) -> Result<(u32, u32, Vec<u32>), String> {
    if contents.len() > 2_000_000 {
        return Err("QR image exceeds 2 MB".into());
    }
    let image = image::load_from_memory_with_format(contents, image::ImageFormat::Png).map_err(|err| err.to_string())?.to_rgba8();
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return Err("QR image must be 1–1024 pixels per side".into());
    }
    let pixels = image
        .pixels()
        .map(|p| {
            let a = p.0[3] as u32;
            let r = (p.0[0] as u32 * a + 255 * (255 - a)) / 255;
            let g = (p.0[1] as u32 * a + 255 * (255 - a)) / 255;
            let b = (p.0[2] as u32 * a + 255 * (255 - a)) / 255;
            (r << 16) | (g << 8) | b
        })
        .collect();
    Ok((w, h, pixels))
}

/// The publisher's donation QR code, bundled in the binary (0xRRGGBB pixels on white).
pub fn load_embedded_qr() -> Option<(u32, u32, Vec<u32>)> {
    decode_qr_png(include_bytes!("../assets/donation-usdt-tron.png")).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bundled_qr_code_decodes() {
        let (w, h, px) = super::load_embedded_qr().expect("the QR code decodes");
        assert!(w > 0 && h > 0 && px.len() == (w * h) as usize);
    }
}
