//! Windows-native desktop target discovery and selected-window metadata.
//!
//! This adapter deliberately does not capture pixels, read document contents,
//! or expose HWND values through shared contracts. Discovery is metadata-only;
//! observation is restricted to target IDs returned by this adapter.

use crate::{
    ExecutorError,
    perception::{PerceptionAdapter, TargetDiscoveryAdapter},
};
use neon_proto::v1::{
    AvailableTarget, ObservedTarget, PerceptionPolicy, PerceptionSnapshot, TaskContext,
};
use std::{
    collections::HashMap,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    },
};

/// Native Windows implementation of target discovery and bounded metadata observation.
#[derive(Default)]
pub struct WindowsDesktopAdapter {
    handles: HashMap<String, HWND>,
    next_target_id: u64,
}

impl WindowsDesktopAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    fn window_title(hwnd: HWND) -> String {
        let length = unsafe { GetWindowTextLengthW(hwnd) }.max(0) as usize;
        if length == 0 {
            return "Untitled window".to_owned();
        }

        let mut buffer = vec![0u16; length + 1];
        let copied = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        if copied <= 0 {
            return "Untitled window".to_owned();
        }
        OsString::from_wide(&buffer[..copied as usize])
            .to_string_lossy()
            .into_owned()
    }

    fn process_name(hwnd: HWND) -> String {
        let mut process_id = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
        if process_id == 0 {
            return "Unknown application".to_owned();
        }

        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
        if process.is_null() {
            return "Unknown application".to_owned();
        }

        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        let success =
            unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) };
        unsafe { CloseHandle(process) };

        if success == 0 || length == 0 {
            return "Unknown application".to_owned();
        }

        let path = OsString::from_wide(&buffer[..length as usize])
            .to_string_lossy()
            .into_owned();
        path.rsplit(['\\', '/'])
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("Unknown application")
            .to_owned()
    }

    fn selected_handle(&self, target_id: &str) -> Option<HWND> {
        self.handles.get(target_id).copied()
    }
}

unsafe extern "system" fn collect_visible_windows(hwnd: HWND, parameter: LPARAM) -> i32 {
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }

    let windows = unsafe { &mut *(parameter as *mut Vec<HWND>) };
    windows.push(hwnd);
    1
}

impl TargetDiscoveryAdapter for WindowsDesktopAdapter {
    fn discover_targets(&mut self) -> Result<Vec<AvailableTarget>, ExecutorError> {
        let mut windows = Vec::new();
        let succeeded = unsafe {
            EnumWindows(
                Some(collect_visible_windows),
                &mut windows as *mut Vec<HWND> as LPARAM,
            )
        };
        if succeeded == 0 {
            return Err(ExecutorError::new(
                "Windows could not enumerate desktop windows",
            ));
        }

        self.handles.clear();
        let mut targets = Vec::with_capacity(windows.len());
        for hwnd in windows {
            let title = Self::window_title(hwnd);
            if title == "Untitled window" {
                continue;
            }

            self.next_target_id += 1;
            let target_id = format!("windows-window-{}", self.next_target_id);
            let application = Self::process_name(hwnd);
            self.handles.insert(target_id.clone(), hwnd);
            targets.push(AvailableTarget {
                target_id,
                application,
                title,
            });
        }
        Ok(targets)
    }
}

impl PerceptionAdapter for WindowsDesktopAdapter {
    fn observe(
        &mut self,
        selected: &TaskContext,
        policy: PerceptionPolicy,
    ) -> Result<PerceptionSnapshot, ExecutorError> {
        let mut snapshot = PerceptionSnapshot::default();
        if policy.max_targets == 0 {
            return Ok(snapshot);
        }

        for target in selected.selected_targets.iter().take(policy.max_targets) {
            let Some(hwnd) = self.selected_handle(&target.target_id) else {
                snapshot.warnings.push(format!(
                    "Selected window '{}' is no longer available; rediscover targets.",
                    target.target_id
                ));
                continue;
            };

            if unsafe { IsWindowVisible(hwnd) } == 0 {
                snapshot.warnings.push(format!(
                    "Selected window '{}' is no longer visible.",
                    target.target_id
                ));
                continue;
            }

            snapshot.targets.push(ObservedTarget {
                target_id: target.target_id.clone(),
                application: Some(Self::process_name(hwnd)),
                title: Some(Self::window_title(hwnd)),
                content_excerpt: None,
                observed_at_unix_ms: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
            });
        }

        if policy.include_content {
            snapshot.warnings.push(
                "Windows metadata adapter does not read application content; use an explicit accessibility integration.".to_owned(),
            );
        }
        if selected.selected_targets.len() > policy.max_targets {
            snapshot.warnings.push(format!(
                "Observation was limited to {} selected windows.",
                policy.max_targets
            ));
        }
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_starts_without_exposing_native_handles() {
        let adapter = WindowsDesktopAdapter::new();
        assert!(adapter.handles.is_empty());
        assert_eq!(adapter.next_target_id, 0);
    }

    #[test]
    fn zero_target_policy_returns_an_empty_snapshot() {
        let mut adapter = WindowsDesktopAdapter::new();
        let snapshot = adapter
            .observe(
                &TaskContext::default(),
                PerceptionPolicy {
                    max_targets: 0,
                    max_excerpt_bytes: 0,
                    include_content: false,
                },
            )
            .unwrap();
        assert!(snapshot.targets.is_empty());
    }
}
