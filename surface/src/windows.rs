//! Bootstrap Windows-native plan approval dialog.

use crate::{ApprovalPresenter, SurfaceError, format_plan_review};
use neon_proto::v1::{ApprovalDecision, ApprovalResponse, TaskPlan};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO, MessageBoxW,
};

/// A blocking native Windows review dialog.
///
/// The No button is selected by default. Closing the dialog is treated as a
/// rejection; only an explicit Yes response approves the exact plan revision.
#[derive(Debug, Default)]
pub struct WindowsApprovalPresenter;

impl ApprovalPresenter for WindowsApprovalPresenter {
    fn request_approval(&mut self, plan: &TaskPlan) -> Result<ApprovalResponse, SurfaceError> {
        let body = to_wide(&format_plan_review(plan));
        let title = to_wide("Neon — Review proposed action");
        let has_high_risk = plan
            .steps
            .iter()
            .any(|step| matches!(step.risk, neon_proto::v1::RiskLevel::High));
        let icon = if has_high_risk {
            MB_ICONWARNING
        } else {
            MB_ICONINFORMATION
        };

        let result = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body.as_ptr(),
                title.as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | icon,
            )
        };

        if result == 0 {
            return Err(SurfaceError::new(
                "Windows could not display the Neon plan review dialog",
            ));
        }

        Ok(ApprovalResponse {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            decision: if result == IDYES {
                ApprovalDecision::Approved
            } else {
                ApprovalDecision::Rejected
            },
            decided_at_unix_ms: now_unix_ms(),
        })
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
