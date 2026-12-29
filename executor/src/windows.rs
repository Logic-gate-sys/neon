//! Windows-native desktop target discovery and selected-window metadata.
//!
//! This adapter deliberately does not capture pixels, read document contents,
//! or expose HWND values through shared contracts. Discovery is metadata-only;
//! observation is restricted to target IDs returned by this adapter.

use crate::windows_capture::{CaptureFrameCallback, WindowCaptureSession};
use crate::{
    ExecutorError,
    perception::{PerceptionAdapter, TargetDiscoveryAdapter},
};
use neon_proto::v1::{
    ActionCommand, ActionOutcome, AvailableTarget, MAX_ACCESSIBILITY_DEPTH,
    MAX_ACCESSIBILITY_ELEMENTS, MAX_ACCESSIBILITY_LABEL_CHARS, ObservedElement, ObservedTarget,
    PerceptionPolicy, PerceptionSnapshot, TaskContext, TaskId, TaskPlan, TaskVerificationSummary,
};
use std::{
    collections::{HashMap, VecDeque},
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    time::{SystemTime, UNIX_EPOCH},
};
use uiautomation::{UIAutomation, types::Handle};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_MINIMIZE, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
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

    /// Start window-scoped Windows.Graphics.Capture for a target already
    /// discovered by this adapter. The overlay HWND is explicitly excluded.
    pub fn capture_selected_window(
        &self,
        target_id: &str,
        neon_overlay_hwnd: isize,
        callback: CaptureFrameCallback,
    ) -> Result<WindowCaptureSession, ExecutorError> {
        let hwnd = self
            .selected_handle(target_id)
            .ok_or_else(|| ExecutorError::new("capture target was not discovered and selected"))?;
        WindowCaptureSession::start(hwnd as isize, neon_overlay_hwnd, callback)
            .map_err(ExecutorError::new)
    }

    fn now_unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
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

/// UI Automation is isolated on a worker thread because Windows requires
/// clients to keep UIA calls off threads that own their own UI.
fn observe_accessibility(
    hwnd: isize,
    target_id: String,
    max_label_bytes: usize,
) -> Result<(Vec<ObservedElement>, Vec<String>), String> {
    std::thread::spawn(move || {
        let automation = UIAutomation::new().map_err(|error| error.to_string())?;
        let root = automation
            .element_from_handle(Handle::from(hwnd))
            .map_err(|error| error.to_string())?;
        let walker = automation
            .get_control_view_walker()
            .map_err(|error| error.to_string())?;

        let mut elements = Vec::new();
        let mut warnings = Vec::new();
        let mut element_limit_reached = false;
        let mut label_bytes_remaining = max_label_bytes;
        let mut pending = VecDeque::new();

        if let Ok(first) = walker.get_first_child(&root) {
            pending.push_back((first, None::<String>, 1_u8));
        }

        while let Some((element, parent_element_id, depth)) = pending.pop_front() {
            if elements.len() >= MAX_ACCESSIBILITY_ELEMENTS {
                element_limit_reached = true;
                break;
            }

            // Fail closed when the provider cannot tell us whether a control is
            // password-protected: never read its accessible name in that case.
            let is_password = element.is_password().unwrap_or(true);
            let role = element
                .get_localized_control_type()
                .unwrap_or_else(|_| "control".to_owned());
            let role = truncate_chars(&role, 64);
            let label = if !is_password && is_safe_label_role(&role) {
                element.get_name().ok().and_then(|name| {
                    let name = name.trim();
                    if name.is_empty() || label_bytes_remaining == 0 {
                        return None;
                    }
                    let bounded = truncate_utf8_bytes(
                        &truncate_chars(name, MAX_ACCESSIBILITY_LABEL_CHARS),
                        label_bytes_remaining,
                    );
                    if bounded.is_empty() {
                        return None;
                    }
                    label_bytes_remaining = label_bytes_remaining.saturating_sub(bounded.len());
                    Some(bounded)
                })
            } else {
                None
            };

            let element_id = format!("uia-{}", elements.len() + 1);
            elements.push(ObservedElement {
                target_id: target_id.clone(),
                element_id: element_id.clone(),
                parent_element_id,
                role,
                label,
                is_password,
                depth,
                is_enabled: element.is_enabled().ok(),
                is_offscreen: element.is_offscreen().ok(),
            });

            if depth < MAX_ACCESSIBILITY_DEPTH
                && elements.len() + pending.len() < MAX_ACCESSIBILITY_ELEMENTS
            {
                if let Ok(first_child) = walker.get_first_child(&element) {
                    let mut sibling = first_child;
                    loop {
                        if elements.len() + pending.len() >= MAX_ACCESSIBILITY_ELEMENTS {
                            element_limit_reached = true;
                            break;
                        }
                        pending.push_back((sibling.clone(), Some(element_id.clone()), depth + 1));
                        match walker.get_next_sibling(&sibling) {
                            Ok(next) => sibling = next,
                            Err(_) => break,
                        }
                    }
                }
            }
        }

        if element_limit_reached {
            warnings.push(format!(
                "Accessibility structure was capped at {MAX_ACCESSIBILITY_ELEMENTS} controls."
            ));
        }
        if label_bytes_remaining == 0 {
            warnings.push("Accessibility labels reached the configured text budget.".to_owned());
        }
        Ok((elements, warnings))
    })
    .join()
    .map_err(|_| "Windows UI Automation worker stopped unexpectedly".to_owned())?
}

fn is_safe_label_role(role: &str) -> bool {
    let role = role.to_ascii_lowercase();
    [
        "button",
        "check box",
        "radio button",
        "tab item",
        "menu item",
        "list item",
        "tree item",
        "hyperlink",
        "combo box",
        "tab",
        "menu",
        "toolbar",
    ]
    .iter()
    .any(|safe_role| role.contains(safe_role))
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn truncate_utf8_bytes(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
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

            if policy.include_accessibility {
                let used_label_bytes = snapshot
                    .accessibility_elements
                    .iter()
                    .filter_map(|element| element.label.as_ref())
                    .map(String::len)
                    .sum::<usize>();
                let remaining = policy.max_excerpt_bytes.saturating_sub(used_label_bytes);
                match observe_accessibility(hwnd as isize, target.target_id.clone(), remaining) {
                    Ok((mut elements, mut warnings)) => {
                        snapshot.accessibility_elements.append(&mut elements);
                        snapshot.warnings.append(&mut warnings);
                    }
                    Err(error) => snapshot.warnings.push(format!(
                        "Could not inspect accessibility structure for '{}': {error}",
                        target.target_id
                    )),
                }
            }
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
                    include_accessibility: false,
                },
            )
            .unwrap();
        assert!(snapshot.targets.is_empty());
    }
}

impl crate::interaction::InteractionAdapter for WindowsDesktopAdapter {
    fn execute(
        &mut self,
        task_id: &TaskId,
        step: &neon_proto::v1::ActionStep,
    ) -> Result<ActionOutcome, ExecutorError> {
        let Some(command) = &step.command else {
            return Err(ExecutorError::new(
                "Windows adapter requires a typed desktop command",
            ));
        };
        let target_id = match command {
            ActionCommand::FocusWindow { target_id }
            | ActionCommand::MinimizeWindow { target_id } => target_id,
        };
        let Some(hwnd) = self.selected_handle(target_id) else {
            return Err(ExecutorError::new(
                "focus_window target was not discovered and selected by this adapter",
            ));
        };
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return Err(ExecutorError::new(
                "focus_window target is no longer visible; rediscover targets",
            ));
        }

        let (succeeded, description) = match command {
            ActionCommand::FocusWindow { .. } => {
                if unsafe { IsIconic(hwnd) } != 0 {
                    unsafe { ShowWindow(hwnd, SW_RESTORE) };
                }
                unsafe { SetForegroundWindow(hwnd) };
                let focused = unsafe { GetForegroundWindow() } == hwnd;
                (
                    focused,
                    if focused {
                        format!("Focused selected window '{target_id}'")
                    } else {
                        format!("Windows did not grant foreground focus to '{target_id}'")
                    },
                )
            }
            ActionCommand::MinimizeWindow { .. } => {
                unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                let minimized = unsafe { IsIconic(hwnd) } != 0;
                (
                    minimized,
                    if minimized {
                        format!("Minimized selected window '{target_id}'")
                    } else {
                        format!("Windows did not minimize '{target_id}'")
                    },
                )
            }
        };

        Ok(ActionOutcome {
            task_id: task_id.clone(),
            step_id: step.step_id.clone(),
            description,
            succeeded,
            observed_at_unix_ms: Self::now_unix_ms(),
        })
    }
}

impl crate::verification::VerificationAdapter for WindowsDesktopAdapter {
    fn verify(
        &mut self,
        task_id: &TaskId,
        plan: &TaskPlan,
        outcomes: &[ActionOutcome],
    ) -> Result<TaskVerificationSummary, ExecutorError> {
        let foreground = unsafe { GetForegroundWindow() };
        let mut verified_step_ids = Vec::new();

        for step in &plan.steps {
            let Some(command) = &step.command else {
                continue;
            };
            let target_id = match command {
                ActionCommand::FocusWindow { target_id }
                | ActionCommand::MinimizeWindow { target_id } => target_id,
            };
            let Some(hwnd) = self.selected_handle(target_id) else {
                continue;
            };
            let has_successful_outcome = outcomes
                .iter()
                .any(|outcome| outcome.step_id == step.step_id && outcome.succeeded);
            let expected_state_matches = match command {
                ActionCommand::FocusWindow { .. } => foreground == hwnd,
                ActionCommand::MinimizeWindow { .. } => (unsafe { IsIconic(hwnd) }) != 0,
            };
            if has_successful_outcome && expected_state_matches {
                verified_step_ids.push(step.step_id.clone());
            }
        }

        let all_steps_verified =
            !plan.steps.is_empty() && verified_step_ids.len() == plan.steps.len();
        Ok(TaskVerificationSummary {
            task_id: task_id.clone(),
            plan_revision: plan.revision,
            verified_step_ids,
            all_steps_verified,
            evidence_summary: if all_steps_verified {
                "Windows window state matches each approved focus/minimize command for the explicitly selected target.".to_owned()
            } else {
                "One or more planned outcomes could not be confirmed from foreground-window state."
                    .to_owned()
            },
            checked_at_unix_ms: Self::now_unix_ms(),
        })
    }
}
