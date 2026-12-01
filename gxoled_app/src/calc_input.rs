//! Keyboard input of the OLED calculator outside GxOled's window (v0.8.0), as in OLED_Customizer:
//!
//! - [`Capture`]: while the calculator widget runs (and the user allows it), the keys of the NUMERIC KEYPAD — digits,
//!   `/ * - +`, the decimal key and the keypad's Enter — type into the calculator in every app, and only into it.
//!   A low-level keyboard hook is the only way Windows offers to tell the keypad's Enter from the main Enter. The
//!   hook exists only while the calculator runs with this option on; it looks at nothing but those keys (every
//!   other key is passed on untouched at once), stores nothing and sends nothing anywhere.
//! - [`Hotkey`]: Ctrl+Insert starts and stops the calculator from any app (off by default: some apps use
//!   Ctrl+Insert for "copy").
#![cfg(target_os = "windows")]

use crate::MenuEvent;
use gxoled_draw::calc::Key;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::{MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_INSERT},
        WindowsAndMessaging::{
            CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG, PostThreadMessageW, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

/// The calculator key of a numeric-keypad virtual key; `None` for every other key.
pub fn numpad_key(vk: u32, extended: bool) -> Option<Key> {
    Some(match vk {
        0x60..=0x69 => Key::Digit((vk - 0x60) as u8),
        0x6A => Key::Op('*'),
        0x6B => Key::Op('+'),
        0x6D => Key::Op('-'),
        0x6E => Key::Dot,
        0x6F => Key::Op('/'),
        // VK_RETURN: the keypad's Enter carries the "extended" flag, the main Enter does not.
        0x0D if extended => Key::Equals,
        _ => return None,
    })
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let msg = wparam as u32;
        // SAFETY: for WH_KEYBOARD_LL, lparam points to a KBDLLHOOKSTRUCT for the duration of the call.
        let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if let Some(key) = numpad_key(kb.vkCode, kb.flags & LLKHF_EXTENDED != 0) {
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                crate::native::calc_press(key);
            }
            if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP) {
                return 1; // the keypad belongs to the calculator while it runs
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// A thread with a message loop (hooks and hot keys need one), stopped with WM_QUIT.
struct MessageThread {
    id: u32,
    thread: Option<JoinHandle<()>>,
}

impl MessageThread {
    /// `setup` runs on the new thread and returns its teardown, or `None` when it failed.
    fn start(
        name: &str,
        setup: impl FnOnce() -> Option<Box<dyn FnOnce()>> + Send + 'static,
        on_message: impl Fn(&MSG) + Send + 'static,
    ) -> Option<MessageThread> {
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let teardown = setup();
                let ok = teardown.is_some();
                let _ = tx.send(ok.then(|| unsafe { GetCurrentThreadId() }));
                if !ok {
                    return;
                }
                let mut msg: MSG = unsafe { std::mem::zeroed() };
                while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
                    on_message(&msg);
                }
                if let Some(teardown) = teardown {
                    teardown();
                }
            })
            .ok()?;
        match rx.recv().ok().flatten() {
            Some(id) => Some(MessageThread {
                id,
                thread: Some(thread),
            }),
            None => {
                let _ = thread.join();
                None
            }
        }
    }
}

impl Drop for MessageThread {
    fn drop(&mut self) {
        unsafe {
            PostThreadMessageW(self.id, WM_QUIT, 0, 0);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The numeric keypad goes to the calculator until this is dropped.
pub struct Capture(#[allow(dead_code)] MessageThread);

impl Capture {
    pub fn start() -> Option<Capture> {
        MessageThread::start(
            "gxoled-calc-keypad",
            || {
                let hook = unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(keyboard_hook),
                        GetModuleHandleW(std::ptr::null()),
                        0,
                    )
                };
                if hook.is_null() {
                    eprintln!("GxOled calculator: the numeric keypad could not be captured");
                    return None;
                }
                let hook = hook as usize;
                Some(Box::new(move || unsafe {
                    UnhookWindowsHookEx(hook as _);
                }))
            },
            |_| {},
        )
        .map(Capture)
    }
}

/// Ctrl+Insert toggles the calculator until this is dropped.
pub struct Hotkey(#[allow(dead_code)] MessageThread);

impl Hotkey {
    const ID: i32 = 0x6C61;

    pub fn start(tx: Sender<MenuEvent>) -> Option<Hotkey> {
        MessageThread::start(
            "gxoled-calc-hotkey",
            || {
                if unsafe {
                    RegisterHotKey(
                        std::ptr::null_mut(),
                        Self::ID,
                        MOD_CONTROL | MOD_NOREPEAT,
                        VK_INSERT as u32,
                    )
                } == 0
                {
                    eprintln!("GxOled calculator: Ctrl+Insert is already used by another program");
                    return None;
                }
                Some(Box::new(|| unsafe {
                    UnregisterHotKey(std::ptr::null_mut(), Self::ID);
                }))
            },
            move |msg| {
                if msg.message == WM_HOTKEY && msg.wParam == Self::ID as usize {
                    let _ = tx.send(MenuEvent::ToggleWidget(crate::widgets::WidgetKind::Calculator));
                }
            },
        )
        .map(Hotkey)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_numeric_keypad_is_taken() {
        assert_eq!(numpad_key(0x60, false), Some(Key::Digit(0)));
        assert_eq!(numpad_key(0x69, false), Some(Key::Digit(9)));
        assert_eq!(numpad_key(0x6B, false), Some(Key::Op('+')));
        assert_eq!(numpad_key(0x6E, false), Some(Key::Dot));
        assert_eq!(numpad_key(0x0D, true), Some(Key::Equals), "the keypad's Enter");
        assert_eq!(numpad_key(0x0D, false), None, "the main Enter stays with the app");
        for vk in [0x08, 0x1B, 0x20, 0x30, 0x39, 0x41, 0x2E, 0x2D, 0xBB, 0xBD] {
            assert_eq!(numpad_key(vk, false), None, "{vk:#x}");
        }
    }
}
