//! Native Windows plan-review surface with explicit approval and rejection controls.

use crate::{ApprovalPresenter, SurfaceError, format_plan_review};
use neon_proto::v1::{ApprovalDecision, ApprovalResponse, TaskPlan};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::{
    Foundation::{GetLastError, HINSTANCE, HWND},
    Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush},
    System::LibraryLoader::GetModuleHandleW,
    UI::Input::KeyboardAndMouse::SetFocus,
    UI::WindowsAndMessaging::{
        BN_CLICKED, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW,
        DestroyWindow, DispatchMessageW, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GetMessageW, GetSystemMetrics,
        HMENU, RegisterClassW, SetFocus, ShowWindow, TranslateMessage, WNDCLASSW, WM_COMMAND,
        WM_DESTROY, SM_CXSCREEN, SM_CYSCREEN, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL, SW_SHOW,
    },
};

const APPROVE_BUTTON: u16 = 4201;
const REJECT_BUTTON: u16 = 4202;
const DECISION_APPROVED: u16 = 1;
const DECISION_REJECTED: u16 = 2;
static REVIEW_DECISION: AtomicU16 = AtomicU16::new(0);

/// A native Windows review window with the complete bounded plan visible.
///
/// Reject is focused by default. Closing the window is equivalent to rejection;
/// only an explicit click on Approve authorizes the exact plan revision.
#[derive(Debug, Default)]
pub struct WindowsApprovalPresenter;

impl ApprovalPresenter for WindowsApprovalPresenter {
    fn request_approval(&mut self, plan: &TaskPlan) -> Result<ApprovalResponse, SurfaceError> {
        REVIEW_DECISION.store(0, Ordering::Relaxed);

        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        if instance.is_null() {
            return Err(SurfaceError::new(
                "Could not acquire the Windows application instance",
            ));
        }

        let class_name = to_wide("NeonPlanReviewWindow");
        let window_title = to_wide("Neon · Review proposed action");
        let window_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(review_window_proc),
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
                "Could not register the Neon plan-review window",
            ));
        }

        let width = 760;
        let height = 540;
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
                "Could not create the Neon plan-review window",
            ));
        }

        let review_text = format_plan_review(plan);
        let controls_result: Result<HWND, SurfaceError> = (|| {
            let _edit = create_control(
                window,
                instance,
                "EDIT",
                &review_text,
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_VSCROLL
                    | ES_MULTILINE as u32
                    | ES_READONLY as u32
                    | ES_AUTOVSCROLL as u32,
                20,
                20,
                700,
                410,
                None,
            )?;

            let _approve = create_control(
                window,
                instance,
                "BUTTON",
                "Approve plan",
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                480,
                450,
                112,
                36,
                Some(APPROVE_BUTTON),
            )?;
            create_control(
                window,
                instance,
                "BUTTON",
                "Reject",
                WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON as u32,
                608,
                450,
                112,
                36,
                Some(REJECT_BUTTON),
            )
        })();
        let reject = match controls_result {
            Ok(button) => button,
            Err(error) => {
                unsafe { DestroyWindow(window) };
                return Err(error);
            }
        };

        unsafe {
            ShowWindow(window, SW_SHOW);
            SetFocus(reject);
        }

        let mut message = unsafe { std::mem::zeroed() };
        loop {
            let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
            if status == -1 {
                unsafe { DestroyWindow(window) };
                return Err(SurfaceError::new(
                    "The Neon plan-review message loop failed",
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

        let decision = if REVIEW_DECISION.load(Ordering::Relaxed) == DECISION_APPROVED {
            ApprovalDecision::Approved
        } else {
            ApprovalDecision::Rejected
        };

        Ok(ApprovalResponse {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            decision,
            decided_at_unix_ms: now_unix_ms(),
        })
    }
}

fn create_control(
    parent: HWND,
    instance: HINSTANCE,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    identifier: Option<u16>,
) -> Result<HWND, SurfaceError> {
    let class_name = to_wide(class);
    let control_text = to_wide(text);
    let menu = identifier.map_or(std::ptr::null_mut(), |id| id as usize as HMENU);
    let control = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            control_text.as_ptr(),
            style,
            x,
            y,
            width,
            height,
            parent,
            menu,
            instance,
            std::ptr::null(),
        )
    };
    if control.is_null() {
        Err(SurfaceError::new(format!(
            "Could not create the native {class} control"
        )))
    } else {
        Ok(control)
    }
}

unsafe extern "system" fn review_window_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_COMMAND if ((wparam >> 16) & 0xffff) as u32 == BN_CLICKED => {
            let selected = (wparam & 0xffff) as u16;
            match selected {
                APPROVE_BUTTON => REVIEW_DECISION.store(DECISION_APPROVED, Ordering::Relaxed),
                REJECT_BUTTON => REVIEW_DECISION.store(DECISION_REJECTED, Ordering::Relaxed),
                _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
            }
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

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
