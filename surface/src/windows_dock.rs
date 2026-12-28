//! Minimal native Windows Layer Dock entry surface.

use crate::{SurfaceError, dock::DockMode};
use std::sync::atomic::{AtomicU16, Ordering};
use windows_sys::Win32::{
    Foundation::GetLastError,
    Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        BN_CLICKED, BS_PUSHBUTTON, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
        DispatchMessageW, GetMessageW, GetSystemMetrics, HMENU, RegisterClassW, SM_CXSCREEN,
        SM_CYSCREEN, SW_SHOW, ShowWindow, TranslateMessage, WM_COMMAND, WM_DESTROY,
        WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED,
        WS_SYSMENU, WS_VISIBLE,
    },
};

const MODE_VOICE: u16 = 4101;
const MODE_INTERACT: u16 = 4102;
const MODE_CONVERSATION: u16 = 4103;
static SELECTED_MODE: AtomicU16 = AtomicU16::new(0);

/// Opens the compact, always-on-top entry dock and returns the selected mode.
///
/// Voice and Conversation are presented as peer modes; the current executable
/// only connects Interact to the first verified desktop workflow.
#[derive(Debug, Default)]
pub struct WindowsLayerDock;

impl WindowsLayerDock {
    pub fn select_mode(&mut self) -> Result<Option<DockMode>, SurfaceError> {
        SELECTED_MODE.store(0, Ordering::Relaxed);

        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        if instance.is_null() {
            return Err(SurfaceError::new(
                "Could not acquire the Windows application instance",
            ));
        }

        let class_name = to_wide("NeonLayerDockWindow");
        let window_title = to_wide("Neon · Layer Dock");
        let window_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: unsafe { GetSysColorBrush(COLOR_WINDOW) },
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };

        if unsafe { RegisterClassW(&window_class) } == 0 {
            // Win32 reports ERROR_CLASS_ALREADY_EXISTS (1410) when this
            // process has already registered the dock class.
            if unsafe { GetLastError() } != 1410 {
                return Err(SurfaceError::new(
                    "Could not register the Neon Layer Dock window",
                ));
            }
        }

        let width = 560;
        let height = 250;
        let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let x = if screen_width > width {
            (screen_width - width) / 2
        } else {
            CW_USEDEFAULT
        };
        let y = if screen_height > height {
            screen_height - height - 72
        } else {
            CW_USEDEFAULT
        };

        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class_name.as_ptr(),
                window_title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                x,
                y,
                width,
                height,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(SurfaceError::new(
                "Could not create the Neon Layer Dock window",
            ));
        }

        create_label(
            window,
            instance,
            "NEON  /  THE INTELLIGENT LAYER",
            22,
            18,
            500,
            24,
        );
        create_label(
            window,
            instance,
            "Choose how you want to work.",
            22,
            48,
            500,
            24,
        );

        create_mode_button(window, instance, "Voice", MODE_VOICE, 22);
        create_mode_button(window, instance, "Interact", MODE_INTERACT, 198);
        create_mode_button(window, instance, "Conversation", MODE_CONVERSATION, 374);

        create_label(window, instance, "Speak a goal", 22, 132, 160, 28);
        create_label(
            window,
            instance,
            "Work with your computer",
            198,
            132,
            160,
            28,
        );
        create_label(window, instance, "Think and shape ideas", 374, 132, 160, 28);
        create_label(
            window,
            instance,
            "Voice, Interact and Conversation are equal entry modes. Close this window to cancel.",
            22,
            184,
            510,
            30,
        );

        unsafe {
            ShowWindow(window, SW_SHOW);
        }

        let mut message = unsafe { std::mem::zeroed() };
        loop {
            let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
            if status == -1 {
                return Err(SurfaceError::new("The Layer Dock message loop failed"));
            }
            if status == 0 {
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        Ok(match SELECTED_MODE.load(Ordering::Relaxed) {
            MODE_VOICE => Some(DockMode::Voice),
            MODE_INTERACT => Some(DockMode::Interact),
            MODE_CONVERSATION => Some(DockMode::Conversation),
            _ => None,
        })
    }
}

fn create_label(
    parent: windows_sys::Win32::Foundation::HWND,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) {
    let class = to_wide("STATIC");
    let label = to_wide(text);
    unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            label.as_ptr(),
            WS_CHILD | WS_VISIBLE,
            x,
            y,
            width,
            height,
            parent,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
    }
}

fn create_mode_button(
    parent: windows_sys::Win32::Foundation::HWND,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    text: &str,
    identifier: u16,
    x: i32,
) {
    let class = to_wide("BUTTON");
    let label = to_wide(text);
    unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            label.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            x,
            88,
            164,
            36,
            parent,
            identifier as usize as HMENU,
            instance,
            std::ptr::null(),
        );
    }
}

unsafe extern "system" fn window_proc(
    window: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_COMMAND if ((wparam >> 16) & 0xffff) as u32 == BN_CLICKED => {
            let selected = (wparam & 0xffff) as u16;
            if matches!(selected, MODE_VOICE | MODE_INTERACT | MODE_CONVERSATION) {
                SELECTED_MODE.store(selected, Ordering::Relaxed);
                unsafe { DestroyWindow(window) };
                return 0;
            }
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_DESTROY => {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
