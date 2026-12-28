//! Bootstrap Windows workflow: select a window, request an AI plan, approve and verify focus.

#[cfg(not(target_os = "windows"))]
compile_error!("The Neon bootstrap desktop executable currently targets Windows.");

#[cfg(target_os = "windows")]
use neon_executor::{perception::TargetDiscoveryAdapter, windows::WindowsDesktopAdapter};
#[cfg(target_os = "windows")]
use neon_harness::{PythonPlanningProvider, run_workflow};
#[cfg(target_os = "windows")]
use neon_proto::v1::{ApprovalDecision, ContextTarget, TaskContext, TaskId, TaskRequest};
#[cfg(target_os = "windows")]
use neon_surface::{
    DockMode, ResultPresenter, WindowsApprovalPresenter, WindowsLayerDock,
    WindowsResultPresenter,
};
#[cfg(target_os = "windows")]
use std::{
    error::Error,
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "windows")]
fn main() {
    if let Err(error) = run() {
        eprintln!("Neon could not complete the workflow: {error}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "windows")]
fn run() -> Result<(), Box<dyn Error>> {
    let mut dock = WindowsLayerDock;
    let Some(mode) = dock.select_mode()? else {
        println!("Neon Layer Dock closed without selecting a mode.");
        return Ok(());
    };
    if mode != DockMode::Interact {
        println!(
            "{} mode is visible in the Layer Dock but is not connected to the desktop workflow yet.",
            mode.label()
        );
        return Ok(());
    }

    let mut computer = WindowsDesktopAdapter::new();
    let targets = computer.discover_targets()?;
    if targets.is_empty() {
        println!("Neon did not find any visible application windows.");
        return Ok(());
    }

    let Some(selection) = dock.select_target(&targets)? else {
        println!("No application window was selected.");
        return Ok(());
    };
    let target = targets
        .iter()
        .find(|target| target.target_id == selection.target_id)
        .ok_or_else(|| std::io::Error::other("The selected window is no longer available"))?
        .clone();

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let task_id = TaskId::new(format!("neon-focus-{now}"))?;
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
                "Do not read or modify application content.".into(),
                "Only focus the explicitly selected window.".into(),
            ],
        },
        created_at_unix_ms: now,
    };

    let mut planner = PythonPlanningProvider::from_env();
    let mut approval_surface = WindowsApprovalPresenter;
    println!("\nNeon is preparing a bounded plan for your review...");
    let result = run_workflow(
        &request,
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
        println!("Plan rejected. No action was taken.");
        return Ok(());
    }

    println!("\nTask status: {:?}", result.status());
    if let Some(verification) = result.verification {
        println!("Verification: {}", verification.evidence_summary);
    }
    Ok(())
}
