//! Minimal native Windows Layer Dock entry surface.

use crate::{
    SurfaceError,
    dock::{DockAction, DockMode, TargetSelection},
};
use neon_proto::v1::{AvailableTarget, MAX_TASK_GOAL_CHARS};
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU16, AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, RECT},
    Graphics::Gdi::{
        BeginPaint, COLOR_WINDOW, CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, InvalidateRect,
        DeleteObject, DrawTextW, EndPaint, FillRect, GetSysColorBrush, PAINTSTRUCT, RoundRect,
        SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        BN_CLICKED, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow,
        DispatchMessageW, ES_AUTOHSCROLL, GetDlgItem, GetMessageW, GetSystemMetrics,
        GetWindowTextLengthW, GetWindowTextW, HMENU, LB_ADDSTRING, LB_GETCURSEL,
        LB_SETCURSEL, LBS_HASSTRINGS, LBS_NOTIFY, LWA_ALPHA, MA_NOACTIVATE, RegisterClassW,
        SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SW_SHOWNOACTIVATE, SendMessageW,
        SetLayeredWindowAttributes, ShowWindow, TranslateMessage, WM_COMMAND, WM_DESTROY,
        WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED, WS_POPUP,
        WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
    },
};

const MODE_VOICE: u16 = 4101;
const MODE_INTERACT: u16 = 4102;
const MODE_CONVERSATION: u16 = 4103;
const MODE_MANAGE_MODELS: u16 = 4104;
const TARGET_LIST_ID: u16 = 4301;
const TARGET_CONFIRM_ID: u16 = 4302;
const GOAL_EDIT_ID: u16 = 4303;
static DOCK_ACTION_SENDER: OnceLock<Sender<Option<DockAction>>> = OnceLock::new();
static DOCK_ACTION_RECEIVER: OnceLock<Mutex<Receiver<Option<DockAction>>>> = OnceLock::new();
static DOCK_THREAD_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static ACTIVE_MODE: AtomicU16 = AtomicU16::new(MODE_INTERACT);
static SELECTED_TARGET_INDEX: AtomicUsize = AtomicUsize::new(0);
static SELECTED_GOAL: Mutex<Option<String>> = Mutex::new(None);

/// Opens the compact, always-on-top entry dock and returns the selected mode.
///
/// Voice and Conversation are presented as peer modes; the current executable
/// only connects Interact to the first verified desktop workflow.
#[derive(Debug, Default)]
pub struct WindowsLayerDock;

impl WindowsLayerDock {
    pub fn select_mode(&mut self) -> Result<Option<DockAction>, SurfaceError> {
        if DOCK_ACTION_RECEIVER.get().is_none() {
            let (sender, receiver) = mpsc::channel::<Option<DockAction>>();
            let _ = DOCK_ACTION_SENDER.set(sender.clone());
            let _ = DOCK_ACTION_RECEIVER.set(Mutex::new(receiver));
            if !DOCK_THREAD_STARTED.swap(true, Ordering::SeqCst) {
                std::thread::Builder::new()
                    .name("neon-layer-dock".into())
                    .spawn(move || run_dock_window(sender))
                    .map_err(|_| SurfaceError::new("Could not start the persistent Layer Dock"))?;
            }
        }

        let receiver = DOCK_ACTION_RECEIVER
            .get()
            .ok_or_else(|| SurfaceError::new("The Layer Dock event channel is unavailable"))?;
        receiver
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .recv()
            .map_err(|_| SurfaceError::new("The Layer Dock event channel closed"))
    }

    /// Presents discovered windows in a native list and returns the selected index.
    pub fn select_target(
        &mut self,
        targets: &[AvailableTarget],
    ) -> Result<Option<TargetSelection>, SurfaceError> {
        if targets.is_empty() {
            return Ok(None);
        }
        SELECTED_TARGET_INDEX.store(0, Ordering::Relaxed);
        *SELECTED_GOAL
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;

        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        if instance.is_null() {
            return Err(SurfaceError::new(
                "Could not acquire the Windows application instance",
            ));
        }

        let class_name = to_wide("NeonTargetPickerWindow");
        let window_title = to_wide("Neon · Choose a window");
        let window_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(target_picker_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: unsafe { GetSysColorBrush(COLOR_WINDOW) },
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        if unsafe { RegisterClassW(&window_class) } == 0 && unsafe { GetLastError() } != 1410 {
            return Err(SurfaceError::new(
                "Could not register the Neon target-picker window",
            ));
        }

        let width = 700;
        let height = 560;
        let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let x = (screen_width - width).max(0) / 2;
        let y = (screen_height - height).max(0) / 2;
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
                "Could not create the Neon target-picker window",
            ));
        }

        create_label(
            window,
            instance,
            "Choose a window and describe what you want Neon to do.",
            22,
            18,
            640,
            28,
        );
        create_label(
            window,
            instance,
            "Task goal (up to 512 characters)",
            22,
            50,
            260,
            22,
        );
        if let Err(error) = create_goal_edit(window, instance) {
            unsafe { DestroyWindow(window) };
            return Err(error);
        }
        let list_class = to_wide("LISTBOX");
        let listbox = unsafe {
            CreateWindowExW(
                0,
                list_class.as_ptr(),
                std::ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_VSCROLL
                    | LBS_NOTIFY as u32
                    | LBS_HASSTRINGS as u32,
                22,
                100,
                640,
                340,
                window,
                TARGET_LIST_ID as usize as HMENU,
                instance,
                std::ptr::null(),
            )
        };
        if listbox.is_null() {
            unsafe { DestroyWindow(window) };
            return Err(SurfaceError::new(
                "Could not create the Neon application-window list",
            ));
        }

        for target in targets {
            let label = to_wide(&format!(
                "{}  —  {}",
                display_safe(&target.application),
                display_safe(&target.title)
            ));
            let result =
                unsafe { SendMessageW(listbox, LB_ADDSTRING, 0, label.as_ptr() as LPARAM) };
            if result < 0 {
                unsafe { DestroyWindow(window) };
                return Err(SurfaceError::new(
                    "Could not populate the Neon application-window list",
                ));
            }
        }
        unsafe { SendMessageW(listbox, LB_SETCURSEL, 0, 0) };

        create_label(
            window,
            instance,
            "Current desktop action support is limited to focusing a selected window.",
            22,
            452,
            470,
            28,
        );
        if let Err(error) = create_picker_button(window, instance) {
            unsafe { DestroyWindow(window) };
            return Err(error);
        }

        unsafe { ShowWindow(window, SW_SHOW) };
        let mut message = unsafe { std::mem::zeroed() };
        loop {
            let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
            if status == -1 {
                unsafe { DestroyWindow(window) };
                return Err(SurfaceError::new(
                    "The Neon target-picker message loop failed",
                ));
            }
            if status == 0 {
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        let selected = SELECTED_TARGET_INDEX.load(Ordering::Relaxed);
        let goal = SELECTED_GOAL
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        Ok(match (selected.checked_sub(1), goal) {
            (Some(index), Some(goal)) => targets.get(index).map(|target| TargetSelection {
                target_id: target.target_id.clone(),
                goal,
            }),
            _ => None,
        })
    }
}

fn run_dock_window(sender: Sender<Option<DockAction>>) {
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        let _ = sender.send(None);
        return;
    }
    let class_name = to_wide("NeonLayerDockWindow");
    let window_class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    if unsafe { RegisterClassW(&window_class) } == 0 && unsafe { GetLastError() } != 1410 {
        let _ = sender.send(None);
        return;
    }

    let width = 520;
    let height = 96;
    let screen_width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = (screen_width - width).max(0) / 2;
    let y = (screen_height - height - 72).max(0);
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            to_wide("Neon Layer Dock").as_ptr(),
            WS_POPUP,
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
        let _ = sender.send(None);
        return;
    }

    unsafe {
        SetLayeredWindowAttributes(window, 0, 246, LWA_ALPHA);
        ShowWindow(window, SW_SHOWNOACTIVATE);
    }

    let mut message = unsafe { std::mem::zeroed() };
    loop {
        let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if status <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    let _ = sender.send(None);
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

fn create_goal_edit(parent: HWND, instance: HINSTANCE) -> Result<(), SurfaceError> {
    let class = to_wide("EDIT");
    let default_goal = to_wide("Focus the selected window and bring it to the foreground.");
    let edit = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            default_goal.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32,
            22,
            72,
            640,
            28,
            parent,
            GOAL_EDIT_ID as usize as HMENU,
            instance,
            std::ptr::null(),
        )
    };
    if edit.is_null() {
        Err(SurfaceError::new(
            "Could not create the Interact task-goal input",
        ))
    } else {
        Ok(())
    }
}

fn create_picker_button(parent: HWND, instance: HINSTANCE) -> Result<(), SurfaceError> {
    let class = to_wide("BUTTON");
    let label = to_wide("Use selected window");
    let button = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            label.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            494,
            480,
            168,
            38,
            parent,
            TARGET_CONFIRM_ID as usize as HMENU,
            instance,
            std::ptr::null(),
        )
    };
    if button.is_null() {
        Err(SurfaceError::new(
            "Could not create the target-picker confirmation button",
        ))
    } else {
        Ok(())
    }
}

fn display_safe(value: &str) -> String {
    let normalized = value
        .chars()
        .map(|character| {
            if character.is_control() || character.is_whitespace() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut characters = normalized.chars();
    let bounded: String = characters.by_ref().take(180).collect();
    if characters.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    }
}

unsafe extern "system" fn target_picker_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_COMMAND
            if ((wparam >> 16) & 0xffff) as u32 == BN_CLICKED
                && (wparam & 0xffff) as u16 == TARGET_CONFIRM_ID =>
        {
            let listbox = unsafe { GetDlgItem(window, TARGET_LIST_ID as i32) };
            let goal_edit = unsafe { GetDlgItem(window, GOAL_EDIT_ID as i32) };
            if listbox.is_null() || goal_edit.is_null() {
                return 0;
            }
            let selected = unsafe { SendMessageW(listbox, LB_GETCURSEL, 0, 0) };
            let goal_length = unsafe { GetWindowTextLengthW(goal_edit) };
            if selected < 0 || goal_length <= 0 || goal_length as usize > MAX_TASK_GOAL_CHARS {
                return 0;
            }

            let mut goal_buffer = vec![0u16; goal_length as usize + 1];
            let copied = unsafe {
                GetWindowTextW(
                    goal_edit,
                    goal_buffer.as_mut_ptr(),
                    goal_buffer.len() as i32,
                )
            };
            if copied <= 0 {
                return 0;
            }
            let goal = String::from_utf16_lossy(&goal_buffer[..copied as usize])
                .trim()
                .to_owned();
            if goal.is_empty() {
                return 0;
            }

            SELECTED_TARGET_INDEX.store(selected as usize + 1, Ordering::Relaxed);
            *SELECTED_GOAL
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = Some(goal);
            unsafe { DestroyWindow(window) };
            0
        }
        WM_DESTROY => {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                paint_dock(dc);
                unsafe { EndPaint(window, &paint) };
            }
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_LBUTTONUP => {
            let x = (lparam as u16) as i16 as i32;
            let y = ((lparam >> 16) as u16) as i16 as i32;
            let selected = if x >= 78 && x < 205 && y >= 18 && y < 82 {
                MODE_VOICE
            } else if x >= 210 && x < 335 && y >= 18 && y < 82 {
                MODE_INTERACT
            } else if x >= 340 && x < 478 && y >= 18 && y < 82 {
                MODE_CONVERSATION
            } else if x >= 484 && x < 510 && y >= 18 && y < 82 {
                MODE_MANAGE_MODELS
            } else {
                0
            };
            let action = match selected {
                MODE_VOICE => Some(DockAction::Mode(DockMode::Voice)),
                MODE_INTERACT => Some(DockAction::Mode(DockMode::Interact)),
                MODE_CONVERSATION => Some(DockAction::Mode(DockMode::Conversation)),
                MODE_MANAGE_MODELS => Some(DockAction::ManageModels),
                _ => None,
            };
            if let Some(action) = action {
                if let DockAction::Mode(mode) = action {
                    ACTIVE_MODE.store(
                        match mode {
                            DockMode::Voice => MODE_VOICE,
                            DockMode::Interact => MODE_INTERACT,
                            DockMode::Conversation => MODE_CONVERSATION,
                        },
                        Ordering::Relaxed,
                    );
                }
                unsafe { InvalidateRect(window, std::ptr::null(), 1) };
                if let Some(sender) = DOCK_ACTION_SENDER.get() {
                    let _ = sender.send(Some(action));
                }
            }
            0
        }
        WM_DESTROY => {
            if let Some(sender) = DOCK_ACTION_SENDER.get() {
                let _ = sender.send(None);
            }
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn paint_dock(dc: windows_sys::Win32::Graphics::Gdi::HDC) {
    unsafe {
        let background = CreateSolidBrush(rgb(25, 28, 35));
        let surface = RECT {
            left: 0,
            top: 0,
            right: 520,
            bottom: 96,
        };
        FillRect(dc, &surface, background);
        let previous_brush = SelectObject(dc, background as _);
        RoundRect(dc, 0, 0, 520, 96, 28, 28);
        SelectObject(dc, previous_brush);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, rgb(145, 158, 177));
        draw_text(
            dc,
            "NEON",
            RECT {
                left: 18,
                top: 10,
                right: 70,
                bottom: 32,
            },
        );
        let inactive = CreateSolidBrush(rgb(39, 44, 54));
        let active = CreateSolidBrush(rgb(69, 79, 112));
        let selected_mode = ACTIVE_MODE.load(Ordering::Relaxed);
        FillRect(
            dc,
            &RECT {
                left: 78,
                top: 18,
                right: 205,
                bottom: 82,
            },
            if selected_mode == MODE_VOICE {
                active
            } else {
                inactive
            },
        );
        FillRect(
            dc,
            &RECT {
                left: 210,
                top: 18,
                right: 335,
                bottom: 82,
            },
            if selected_mode == MODE_INTERACT {
                active
            } else {
                inactive
            },
        );
        FillRect(
            dc,
            &RECT {
                left: 340,
                top: 18,
                right: 478,
                bottom: 82,
            },
            if selected_mode == MODE_CONVERSATION {
                active
            } else {
                inactive
            },
        );
        FillRect(
            dc,
            &RECT {
                left: 484,
                top: 18,
                right: 510,
                bottom: 82,
            },
            inactive,
        );
        SetTextColor(dc, rgb(238, 242, 248));
        draw_text(
            dc,
            "Voice",
            RECT {
                left: 78,
                top: 18,
                right: 205,
                bottom: 82,
            },
        );
        draw_text(
            dc,
            "Interact",
            RECT {
                left: 210,
                top: 18,
                right: 335,
                bottom: 82,
            },
        );
        draw_text(
            dc,
            "Conversation",
            RECT {
                left: 340,
                top: 18,
                right: 478,
                bottom: 82,
            },
        );
        SetTextColor(dc, rgb(160, 178, 201));
        draw_text(
            dc,
            "···",
            RECT {
                left: 484,
                top: 18,
                right: 510,
                bottom: 82,
            },
        );
        DeleteObject(background as _);
        DeleteObject(inactive as _);
    }
}

fn draw_text(dc: windows_sys::Win32::Graphics::Gdi::HDC, value: &str, mut rect: RECT) {
    let wide = to_wide(value);
    unsafe {
        DrawTextW(
            dc,
            wide.as_ptr(),
            wide.len() as i32 - 1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
