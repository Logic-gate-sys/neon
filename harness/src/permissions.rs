//! Policy gate for observation, reversible actions and sensitive operations.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutonomyTier {
    Observe,
    Preview,
    ReversibleWithCheckpoint,
    ApprovalRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRisk {
    Observe,
    PreviewOnly,
    Reversible,
    Destructive,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    RequirePreview,
    RequireCheckpoint,
    RequireApproval,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionPolicy {
    pub maximum_tier: AutonomyTier,
    /// External actions remain disabled unless the user has enabled them.
    pub allow_external: bool,
}

impl Default for PermissionPolicy {
    fn default() -> Self {
        Self {
            maximum_tier: AutonomyTier::Preview,
            allow_external: false,
        }
    }
}

impl PermissionPolicy {
    pub fn decide(
        &self,
        risk: ActionRisk,
        has_checkpoint: bool,
        approved: bool,
    ) -> PermissionDecision {
        match risk {
            ActionRisk::Observe => PermissionDecision::Allow,
            ActionRisk::PreviewOnly if self.maximum_tier >= AutonomyTier::Preview => {
                PermissionDecision::RequirePreview
            }
            ActionRisk::PreviewOnly => PermissionDecision::Deny,
            ActionRisk::Reversible
                if self.maximum_tier < AutonomyTier::ReversibleWithCheckpoint =>
            {
                PermissionDecision::Deny
            }
            ActionRisk::Reversible if !has_checkpoint => PermissionDecision::RequireCheckpoint,
            ActionRisk::Reversible => PermissionDecision::Allow,
            ActionRisk::Destructive
                if self.maximum_tier < AutonomyTier::ApprovalRequired =>
            {
                PermissionDecision::Deny
            }
            ActionRisk::Destructive if approved => PermissionDecision::Allow,
            ActionRisk::Destructive => PermissionDecision::RequireApproval,
            ActionRisk::External if !self.allow_external => PermissionDecision::Deny,
            ActionRisk::External
                if self.maximum_tier < AutonomyTier::ApprovalRequired =>
            {
                PermissionDecision::Deny
            }
            ActionRisk::External if approved => PermissionDecision::Allow,
            ActionRisk::External => PermissionDecision::RequireApproval,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversible_requires_checkpoint_and_sensitive_actions_require_approval() {
        let policy = PermissionPolicy {
            maximum_tier: AutonomyTier::ApprovalRequired,
            allow_external: true,
        };
        assert_eq!(
            policy.decide(ActionRisk::Reversible, false, false),
            PermissionDecision::RequireCheckpoint
        );
        assert_eq!(
            policy.decide(ActionRisk::Reversible, true, false),
            PermissionDecision::Allow
        );
        assert_eq!(
            policy.decide(ActionRisk::Destructive, true, false),
            PermissionDecision::RequireApproval
        );
        assert_eq!(
            policy.decide(ActionRisk::External, true, false),
            PermissionDecision::RequireApproval
        );
        assert_eq!(
            policy.decide(ActionRisk::External, true, true),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn external_actions_remain_denied_when_the_user_has_disabled_them() {
        let policy = PermissionPolicy {
            maximum_tier: AutonomyTier::ApprovalRequired,
            allow_external: false,
        };
        assert_eq!(
            policy.decide(ActionRisk::External, true, false),
            PermissionDecision::Deny
        );
        assert_eq!(
            policy.decide(ActionRisk::External, true, true),
            PermissionDecision::Deny
        );
    }
}
