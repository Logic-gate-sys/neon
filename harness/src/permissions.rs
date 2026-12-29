//! Policy gate for observation, reversible actions and sensitive operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutonomyTier { Observe, Preview, ReversibleWithCheckpoint, ApprovalRequired }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRisk { Observe, PreviewOnly, Reversible, Destructive, External }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision { Allow, RequirePreview, RequireCheckpoint, RequireApproval, Deny }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionPolicy { pub maximum_tier:AutonomyTier, pub allow_external:bool }
impl Default for PermissionPolicy { fn default()->Self{Self{maximum_tier:AutonomyTier::Preview,allow_external:false}} }
impl PermissionPolicy {
 pub fn decide(&self,risk:ActionRisk,has_checkpoint:bool,approved:bool)->PermissionDecision{
  match risk {
   ActionRisk::Observe=>PermissionDecision::Allow,
   ActionRisk::PreviewOnly=>if self.maximum_tier>=AutonomyTier::Preview {PermissionDecision::RequirePreview}else{PermissionDecision::Deny},
   ActionRisk::Reversible=>if self.maximum_tier<AutonomyTier::ReversibleWithCheckpoint {PermissionDecision::Deny} else if !has_checkpoint {PermissionDecision::RequireCheckpoint}else{PermissionDecision::Allow},
   ActionRisk::Destructive=>if approved {PermissionDecision::Allow}else{PermissionDecision::RequireApproval},
   ActionRisk::External=>if !self.allow_external || !approved {PermissionDecision::RequireApproval}else{PermissionDecision::Allow},
  }
 }
}
#[cfg(test)] mod tests{
 use super::*;
 #[test] fn reversible_requires_checkpoint_and_destructive_requires_approval(){
  let p=PermissionPolicy{maximum_tier:AutonomyTier::ReversibleWithCheckpoint,allow_external:false};
  assert_eq!(p.decide(ActionRisk::Reversible,false,false),PermissionDecision::RequireCheckpoint);
  assert_eq!(p.decide(ActionRisk::Reversible,true,false),PermissionDecision::Allow);
  assert_eq!(p.decide(ActionRisk::Destructive,true,false),PermissionDecision::RequireApproval);
  assert_eq!(p.decide(ActionRisk::External,true,true),PermissionDecision::RequireApproval);
 }
}
