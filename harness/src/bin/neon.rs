//! Windows Layer Dock workflow loop with persistent AI/runtime lifecycle.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
compile_error!("The Neon bootstrap desktop executable currently targets Windows.");

#[cfg(target_os = "windows")]
use neon_executor::{perception::TargetDiscoveryAdapter, windows::WindowsDesktopAdapter};
#[cfg(target_os = "windows")]
use neon_harness::{PythonModelManager, PythonPlanningProvider, run_workflow_with_policy};
#[cfg(target_os = "windows")]
use neon_proto::v1::{
    ApprovalDecision, ContextTarget, PerceptionPolicy, TaskContext, TaskId, TaskRequest,
};
#[cfg(target_os = "windows")]
use neon_surface::{
    DockAction, DockMode, ResultPresenter, WindowsApprovalPresenter, WindowsLayerDock,
    WindowsModelManager, WindowsResultPresenter,
};
#[cfg(target_os = "windows")]
use std::{
    error::Error,
    fmt::Display,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

#[cfg(target_os = "windows")]
fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn main() {
    if let Err(error) = run() {
        log_message(format!("Fatal: {error}"));
        let title = to_wide("Neon");
        let message = to_wide(&format!(
            "Neon could not start or complete the workflow.\\n\\n{error}\\n\\nSee the Neon log in your local application data folder."
        ));
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}

#[cfg(target_os = "windows")]
fn log_message(message: impl Display) {
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let directory = PathBuf::from(root).join("Neon").join("logs");
    if fs::create_dir_all(&directory).is_err() {
        return;
    }
    let path = directory.join("neon.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

#[cfg(target_os = "windows")]
fn run() -> Result<(), Box<dyn Error>> {
    let mut dock = WindowsLayerDock;
    // The Python worker and any selected local model stay warm across tasks.
    // Dropping this provider at application exit closes its worker stdin,
    // allowing the Python worker to unload the model and stop llama-server.
    let mut planner = PythonPlanningProvider::from_env();

    loop {
        let Some(action) = dock.select_mode()? else {
            log_message("Neon Layer Dock closed.");
            break;
        };
        if action == DockAction::ManageModels {
            let manager = PythonModelManager::from_env();
            let mut model_surface = WindowsModelManager;
            loop {
                let snapshot = manager.list_models()?;
                let Some(selection) = model_surface.select_artifact(&snapshot)? else {
                    break;
                };
                log_message(format!(
                    "Starting explicit model download: {} / {}",
                    selection.model_id, selection.artifact_filename
                ));
                let mut download =
                    manager.start_download(&selection.model_id, &selection.artifact_filename)?;
                let status = download.wait()?;
                if status.success() {
                    log_message("Model artifact download and registration completed.");
                } else {
                    log_message(format!(
                        "Model artifact download exited with status {status}."
                    ));
                }
            }
            continue;
        }
        let DockAction::Mode(mode) = action else {
            continue;
        };
        if mode != DockMode::Interact {
            log_message(format!(
                "{} mode is visible in the Layer Dock but is not connected to the desktop workflow yet.",
                mode.label()
            ));
            continue;
        }

        let mut computer = WindowsDesktopAdapter::new();
        let targets = computer.discover_targets()?;
        if targets.is_empty() {
            log_message("Neon did not find any visible application windows.");
            continue;
        }

        let Some(selection) = dock.select_target(&targets)? else {
            log_message("No application window was selected.");
            continue;
        };
        let Some(target) = targets
            .iter()
            .find(|target| target.target_id == selection.target_id)
            .cloned()
        else {
            log_message("The selected application window is no longer available.");
            continue;
        };

        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
        let task_id = TaskId::new(format!("neon-task-{now}"))?;
        let accessibility_enabled =
            std::env::var("NEON_ENABLE_ACCESSIBILITY").is_ok_and(|value| value == "1");
        if accessibility_enabled {
            log_message(
                "Accessibility observation is enabled for this task. Neon will inspect bounded control structure and selected control labels, not field values or document text.",
            );
        }
        let request = TaskRequest {
            protocol_version: "v1".into(),
            task_id,
            goal: selection.goal,
            context: TaskContext {
                selected_targets: vec![ContextTarget {
                    target_id: target.target_id,
                    application: Some(target.application),
                    description: target.title,
                }],
                constraints: vec![
                    "Do not read document text, editable field values, or password content.".into(),
                    "Only observe the explicitly selected window.".into(),
                    "Only focus the explicitly selected window.".into(),
                ],
            },
            created_at_unix_ms: now,
        };

        let mut approval_surface = WindowsApprovalPresenter;
        println!("\nNeon is preparing a bounded plan for your review...");
        let result = run_workflow_with_policy(
            &request,
            PerceptionPolicy {
                include_accessibility: accessibility_enabled,
                ..PerceptionPolicy::default()
            },
            &mut planner,
            &mut computer,
            &mut approval_surface,
        )?;

        let mut result_surface = WindowsResultPresenter;
        result_surface.present_result(
            result.status(),
            &result.plan,
            &result.action_outcomes,
            result.verification.as_ref(),
        )?;

        if result.approval.decision == ApprovalDecision::Rejected {
            log_message("Plan rejected. No action was taken.");
            continue;
        }

        println!("\nTask status: {:?}", result.status());
        if let Some(verification) = result.verification.as_ref() {
            log_message(format!("Verification: {}", verification.evidence_summary));
        }
        log_message("Return to the Layer Dock to start another task.");
    }

    Ok(())
}
