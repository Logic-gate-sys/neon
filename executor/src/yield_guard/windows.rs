//! Windows low-level input hooks. The callback only flips an atomic pause
//! flag and sends a bounded event; it never performs executor or UI work.

use super::{UserInputObserver, YieldReason, YieldState};
use crate::ExecutorError;
use std::{
    ptr::null_mut,
    sync::{Mutex, OnceLock, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
        WM_MOUSEMOVE, WM_QUIT, WM_SYSKEYDOWN,
    },
};

static ACTIVE_STATE: OnceLock<Mutex<Option<YieldState>>> = OnceLock::new();

unsafe extern "system" fn low_level_input(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        let reason = match message as u32 {
            WM_MOUSEMOVE => Some(YieldReason::MouseMoved),
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(YieldReason::KeyboardInput),
            _ => None,
        };
        if let Some(reason) = reason {
            if let Some(lock) = ACTIVE_STATE.get() {
                if let Ok(guard) = lock.try_lock() {
                    if let Some(state) = guard.as_ref() {
                        state.yield_to_user(reason);
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

/// Installs WH_MOUSE_LL and WH_KEYBOARD_LL on a dedicated thread with a
/// message pump. Drop/stop always unhooks before joining the thread.
#[derive(Default)]
pub struct WindowsUserInputObserver {
    thread_id: Option<u32>,
    thread: Option<JoinHandle<()>>,
}

impl WindowsUserInputObserver {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UserInputObserver for WindowsUserInputObserver {
    fn start(&mut self, state: YieldState) -> Result<(), ExecutorError> {
        if self.thread.is_some() {
            return Err(ExecutorError::new("user-input observer is already running"));
        }

        let active = ACTIVE_STATE.get_or_init(|| Mutex::new(None));
        *active
            .lock()
            .map_err(|_| ExecutorError::new("user-input hook state is poisoned"))? = Some(state);

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);
        let thread = thread::Builder::new()
            .name("neon-user-input-hooks".to_owned())
            .spawn(move || {
                let thread_id = unsafe { GetCurrentThreadId() };
                let module = unsafe { GetModuleHandleW([0u16].as_ptr()) };
                if module.is_null() {
                    let _ = ready_tx.send(Err("GetModuleHandleW failed".to_owned()));
                    return;
                }

                let mouse =
                    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_input), module, 0) };
                if mouse.is_null() {
                    let _ = ready_tx.send(Err("could not install low-level mouse hook".to_owned()));
                    return;
                }
                let keyboard =
                    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_input), module, 0) };
                if keyboard.is_null() {
                    unsafe { UnhookWindowsHookEx(mouse) };
                    let _ =
                        ready_tx.send(Err("could not install low-level keyboard hook".to_owned()));
                    return;
                }

                let _ = ready_tx.send(Ok(thread_id));
                let mut message = unsafe { std::mem::zeroed::<MSG>() };
                while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
                    unsafe {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
                unsafe {
                    UnhookWindowsHookEx(keyboard);
                    UnhookWindowsHookEx(mouse);
                }
            })
            .map_err(|error| {
                ExecutorError::new(format!("could not start input hook thread: {error}"))
            })?;

        match ready_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Ok(thread_id)) => {
                self.thread_id = Some(thread_id);
                self.thread = Some(thread);
                Ok(())
            }
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(ExecutorError::new(error))
            }
            Err(error) => {
                let _ = thread.join();
                Err(ExecutorError::new(format!(
                    "input hooks did not initialize: {error}"
                )))
            }
        }
    }

    fn stop(&mut self) {
        if let Some(thread_id) = self.thread_id.take() {
            unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        if let Some(lock) = ACTIVE_STATE.get() {
            if let Ok(mut state) = lock.lock() {
                *state = None;
            }
        }
    }
}

impl Drop for WindowsUserInputObserver {
    fn drop(&mut self) {
        self.stop();
    }
}
