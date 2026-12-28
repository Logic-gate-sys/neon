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
use neon_surface::{DockMode, WindowsApprovalPresenter, WindowsLayerDock};
#[cfg(target_os = "windows")]
use std::{
    error::Error,
    io::{self, Write},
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

    println!("NEON · Select a window");
    println!("This bootstrap build can focus one selected window. It will not read its contents.");
    println!();
    for (index, target) in targets.iter().enumerate() {
        println!(
            "{:>2}. {} — {}",
            index + 1,
            target.application,
            target.title
        );
    }

    print!("Window number: ");
    io::stdout().flush()?;
    let mut selection = String::new();
    io::stdin().read_line(&mut selection)?;
    let selected_index: usize = selection.trim().parse()?;
    let selected_index = selected_index.checked_sub(1).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Choose a valid window number")
    })?;
    let target = targets
        .get(selected_index)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Choose a valid window number"))?
        .clone();

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let task_id = TaskId::new(format!("neon-focus-{now}"))?;
    let request = TaskRequest {
        protocol_version: "v1".into(),
        task_id,
        goal: "Focus the selected window and bring it to the foreground.".into(),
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
    let mut surface = WindowsApprovalPresenter;
    println!("\nNeon is preparing a bounded plan for your review...");
    let result = run_workflow(&request, &mut planner, &mut computer, &mut surface)?;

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
