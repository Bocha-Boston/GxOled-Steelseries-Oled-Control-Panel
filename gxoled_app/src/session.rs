//! The end of the session: shut-down, restart, log-off, and installers that close programs through the Restart
//! Manager (`WM_QUERYENDSESSION` / `WM_ENDSESSION`).
//!
//! Windows sends these to every top-level window, hidden ones too. GxOled's (SDL's tray window, the settings
//! windows) leave them to `DefWindowProc`, so Windows ended GxOled without the *when GxOled closes* action and the
//! last frame stayed on the OLED of a base station that keeps its power.
//!
//! A hidden window on a thread of its own receives them, asks the main loop to quit and waits, at most `END_WAIT`,
//! until the main loop has left the display in its final state: once the window procedure returns from
//! `WM_ENDSESSION`, Windows may end the process at any moment. A `WM_CLOSE` sent to this window (a program closing
//! every window of GxOled) also quits instead of destroying it; `taskkill` without `/F` does not send it there, it
//! only closes the visible settings window, which hides as before.
#![cfg(target_os = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, TranslateMessage, WM_CLOSE,
    WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

/// How long the end of the session waits for the main loop. Windows shows "This app is preventing shutdown" after
/// about 5 seconds; the main loop needs well under one second when it is not inside a window loop (a dragged
/// window, a message box).
const END_WAIT: Duration = Duration::from_secs(4);

/// The window class, also used to find the window in the tests.
const CLASS: &str = "GxOledSession";

/// A request to quit from outside, and the main loop's answer that it is done.
pub struct Shutdown {
    requested: AtomicBool,
    done: Mutex<bool>,
    finished: Condvar,
}

impl Shutdown {
    pub const fn new() -> Self {
        Self {
            requested: AtomicBool::new(false),
            done: Mutex::new(false),
            finished: Condvar::new(),
        }
    }

    /// Ask the main loop to quit.
    pub fn request(&self) {
        self.requested.store(true, Ordering::SeqCst);
    }

    /// Read by the main loop on each pass.
    pub fn requested(&self) -> bool {
        self.requested.load(Ordering::SeqCst)
    }

    /// The main loop has quit and left the display in its final state.
    pub fn finish(&self) {
        *self.done.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.finished.notify_all();
    }

    /// Wait until `finish` or `timeout`; `true` when the main loop finished.
    pub fn wait(&self, timeout: Duration) -> bool {
        let done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        let (done, _) = self
            .finished
            .wait_timeout_while(done, timeout, |done| !*done)
            .unwrap_or_else(|e| e.into_inner());
        *done
    }
}

/// The one instance the hidden window and the main loop share.
pub static SHUTDOWN: Shutdown = Shutdown::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Start the hidden window on its own thread. Without it GxOled works as before; only these requests are missed.
pub fn watch() {
    let started = std::thread::Builder::new()
        .name("gxoled-session".into())
        .spawn(|| unsafe { run() });
    if let Err(err) = started {
        eprintln!("Could not watch for the end of the session: {err}");
    }
}

unsafe fn run() {
    unsafe {
        let class = wide(CLASS);
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        if RegisterClassW(&wc) == 0 {
            return;
        }
        // Top-level, never shown. A message-only window (HWND_MESSAGE) would not get the session messages.
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Never hold up the end of the session: whether it really ends is only known at WM_ENDSESSION.
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wparam != 0 {
                SHUTDOWN.request();
                SHUTDOWN.wait(END_WAIT);
            }
            0
        }
        // Quit instead of letting DefWindowProc destroy this window; the main loop takes the tray icon away.
        WM_CLOSE => {
            SHUTDOWN.request();
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, SendMessageW};

    #[test]
    fn a_request_is_seen_and_the_end_waits_for_the_main_loop() {
        let s = Arc::new(Shutdown::new());
        assert!(!s.requested());
        s.request();
        assert!(s.requested());
        let main_loop = {
            let s = s.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                s.finish();
            })
        };
        assert!(
            s.wait(Duration::from_secs(5)),
            "the wait ends when the main loop finishes"
        );
        main_loop.join().unwrap();
        assert!(s.wait(Duration::ZERO), "a finish before the wait counts too");
    }

    #[test]
    fn the_end_of_the_session_does_not_wait_for_ever() {
        let s = Shutdown::new();
        let start = Instant::now();
        assert!(!s.wait(Duration::from_millis(80)));
        assert!(start.elapsed() >= Duration::from_millis(80));
    }

    /// The hidden window of this process (not that of a GxOled that runs on the same PC).
    fn own_window() -> Option<HWND> {
        let class = wide(CLASS);
        let mut after: HWND = std::ptr::null_mut();
        loop {
            let hwnd = unsafe { FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), std::ptr::null()) };
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == unsafe { GetCurrentProcessId() } {
                return Some(hwnd);
            }
            after = hwnd;
        }
    }

    #[test]
    fn the_hidden_window_turns_close_and_session_end_into_a_quit() {
        watch();
        let deadline = Instant::now() + Duration::from_secs(5);
        let hwnd = loop {
            if let Some(hwnd) = own_window() {
                break hwnd;
            }
            assert!(Instant::now() < deadline, "the hidden window was not created");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(
            unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, 0, 0) },
            1,
            "the session may end"
        );
        assert!(!SHUTDOWN.requested(), "asking is not ending");
        assert_eq!(unsafe { SendMessageW(hwnd, WM_ENDSESSION, 0, 0) }, 0);
        assert!(!SHUTDOWN.requested(), "a session that goes on asks for nothing");
        assert_eq!(unsafe { SendMessageW(hwnd, WM_CLOSE, 0, 0) }, 0);
        assert!(SHUTDOWN.requested(), "WM_CLOSE asks the main loop to quit");
        assert!(own_window().is_some(), "and does not destroy the window");
        // The main loop has finished: the end of the session returns at once.
        SHUTDOWN.finish();
        let start = Instant::now();
        assert_eq!(unsafe { SendMessageW(hwnd, WM_ENDSESSION, 1, 0) }, 0);
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
