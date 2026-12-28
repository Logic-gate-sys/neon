//! Native Windows model catalogue selection surface.

use crate::{ModelArtifactSelection, ModelCatalogueEntry, ModelCatalogueSnapshot, SurfaceError};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, HINSTANCE, HWND, LPARAM},
    Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        BN_CLICKED, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow,
        DispatchMessageW, GetDlgItem, GetMessageW, LB_ADDSTRING, LB_GETCURSEL, LBS_HASSTRINGS,
        LBS_NOTIFY, RegisterClassW, SendMessageW, ShowWindow, TranslateMessage, WM_COMMAND,
        WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
    },
};

const MODEL_LIST_ID: u16 = 4501;
const MODEL_DOWNLOAD_ID: u16 = 4502;
static SELECTED_MODEL_INDEX: AtomicUsize = AtomicUsize::new(usize::MAX);
static MODEL_ENTRIES: Mutex<Option<Vec<ModelCatalogueEntry>>> = Mutex::new(None);
static SELECTED_ARTIFACT: Mutex<Option<ModelArtifactSelection>> = Mutex::new(None);

/// Native catalogue browser. The harness performs the actual download.
#[derive(Debug, Default)]
pub struct WindowsModelManager;

impl WindowsModelManager {
    /// Shows model availability and returns a user-confirmed missing artifact.
    pub fn select_artifact(
        &mut self,
        snapshot: &ModelCatalogueSnapshot,
    ) -> Result<Option<ModelArtifactSelection>, SurfaceError> {
        snapshot
            .validate()
            .map_err(|error| SurfaceError::new(format!("Invalid model catalogue: {error}")))?;
        SELECTED_MODEL_INDEX.store(usize::MAX, Ordering::Relaxed);
        *SELECTED_ARTIFACT
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        *MODEL_ENTRIES
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(snapshot.models.clone());

        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        if instance.is_null() {
            return Err(SurfaceError::new(
                "Could not acquire the Windows application instance",
            ));
        }

        let class_name = to_wide("NeonModelManagerWindow");
        let window_title = to_wide("Neon · Model Library");
        let window_class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(model_manager_proc),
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
                "Could not register the Neon model library window",
            ));
        }

        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class_name.as_ptr(),
                window_title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                180,
                120,
                820,
                590,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(SurfaceError::new(
                "Could not create the Neon model library window",
            ));
        }

        create_label(
            window,
            instance,
            "MODEL LIBRARY  /  LOCAL INTELLIGENCE",
            24,
            20,
            740,
            26,
        );
        create_label(
            window,
            instance,
            "Choose a model artifact to download. Nothing is installed until you confirm.",
            24,
            52,
            740,
            24,
        );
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
                24,
                92,
                752,
                360,
                window,
                MODEL_LIST_ID as usize as _,
                instance,
                std::ptr::null(),
            )
        };
        if listbox.is_null() {
            unsafe { DestroyWindow(window) };
            return Err(SurfaceError::new(
                "Could not create the Neon model catalogue list",
            ));
        }

        if snapshot.models.is_empty() {
            let label = to_wide("No models are currently listed in the curated catalogue.");
            unsafe { SendMessageW(listbox, LB_ADDSTRING, 0, label.as_ptr() as LPARAM) };
        } else {
            for model in &snapshot.models {
                let label = to_wide(&format_model_row(model));
                let result =
                    unsafe { SendMessageW(listbox, LB_ADDSTRING, 0, label.as_ptr() as LPARAM) };
                if result < 0 {
                    unsafe { DestroyWindow(window) };
                    return Err(SurfaceError::new(
                        "Could not populate the Neon model catalogue",
                    ));
                }
            }
            unsafe {
                SendMessageW(
                    listbox,
                    windows_sys::Win32::UI::WindowsAndMessaging::LB_SETCURSEL,
                    0,
                    0,
                )
            };
        }

        create_label(
            window,
            instance,
            "Local downloads are explicit. Hosted entries are not downloaded here.",
            24,
            466,
            520,
            26,
        );
        create_button(
            window,
            instance,
            "Download selected artifact",
            MODEL_DOWNLOAD_ID,
            552,
            500,
            224,
        );
        unsafe { ShowWindow(window, windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW) };

        let mut message = unsafe { std::mem::zeroed() };
        loop {
            let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
            if status == -1 {
                unsafe { DestroyWindow(window) };
                return Err(SurfaceError::new(
                    "The Neon model library message loop failed",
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

        *MODEL_ENTRIES
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        Ok(SELECTED_ARTIFACT
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take())
    }
}

fn format_model_row(model: &ModelCatalogueEntry) -> String {
    let status = if model.installation.installed {
        "INSTALLED · VERIFIED"
    } else if model.installation.verified {
        "PARTIALLY INSTALLED"
    } else if !model.installation.installed_artifacts.is_empty() {
        "INTEGRITY CHECK FAILED"
    } else {
        "AVAILABLE · NOT DOWNLOADED"
    };
    let size_bytes: u64 = model
        .artifacts
        .iter()
        .map(|artifact| artifact.size_bytes)
        .sum();
    let size_gib = size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!(
        "{}  |  {}  |  {:.2} GiB  |  {}",
        display_safe(&model.display_name),
        model.capabilities.join(", "),
        size_gib,
        status
    )
}

fn create_label(
    parent: HWND,
    instance: HINSTANCE,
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

fn create_button(
    parent: HWND,
    instance: HINSTANCE,
    text: &str,
    identifier: u16,
    x: i32,
    y: i32,
    width: i32,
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
            y,
            width,
            38,
            parent,
            identifier as usize as _,
            instance,
            std::ptr::null(),
        );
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
    let bounded: String = characters.by_ref().take(120).collect();
    if characters.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    }
}

unsafe extern "system" fn model_manager_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_COMMAND
            if ((wparam >> 16) & 0xffff) as u32 == BN_CLICKED
                && (wparam & 0xffff) as u16 == MODEL_DOWNLOAD_ID =>
        {
            let listbox = unsafe { GetDlgItem(window, MODEL_LIST_ID as i32) };
            if listbox.is_null() {
                return 0;
            }
            let selected = unsafe { SendMessageW(listbox, LB_GETCURSEL, 0, 0) };
            if selected < 0 {
                return 0;
            }
            let entries = MODEL_ENTRIES
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let Some(model) = entries
                .as_ref()
                .and_then(|models| models.get(selected as usize))
            else {
                return 0;
            };
            if model.location != "local" {
                return 0;
            }
            let Some(filename) = model.installation.missing_artifacts.first().cloned() else {
                return 0;
            };
            *SELECTED_ARTIFACT
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = Some(ModelArtifactSelection {
                model_id: model.id.clone(),
                artifact_filename: filename,
            });
            SELECTED_MODEL_INDEX.store(selected as usize, Ordering::Relaxed);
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
