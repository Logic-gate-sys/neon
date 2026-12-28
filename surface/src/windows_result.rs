//! Native Windows result surface for completed, rejected and failed workflows.

use crate::{ResultPresenter, SurfaceError, format_task_result};
use neon_proto::v1::{
    ActionOutcome, TaskPlan, TaskStatus, TaskVerificationSummary,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONINFORMATION, MB_OK, MB_TASKMODAL, MessageBoxW,
};

/// Displays a bounded summary after the harness has finished its workflow.
#[derive(Debug, Default)]
pub struct WindowsResultPresenter;

impl ResultPresenter for WindowsResultPresenter {
    fn present_result(
        &mut self,
        status: TaskStatus,
        plan: &TaskPlan,
        outcomes: &[ActionOutcome],
        verification: Option<&TaskVerificationSummary>,
    ) -> Result<(), SurfaceError> {
        let message = to_wide(&format_task_result(status, plan, outcomes, verification));
        let title = to_wide("Neon · Task result");
        let response = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONINFORMATION | MB_TASKMODAL,
            )
        };
        if response == 0 {
            Err(SurfaceError::new(
                "Windows could not display the Neon task result",
            ))
        } else {
            Ok(())
        }
    }
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
