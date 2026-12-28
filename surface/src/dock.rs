//! Product-level entry modes exposed by the Layer Dock.

/// The three peer entry modes of the Neon Layer Dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockMode {
    Voice,
    Interact,
    Conversation,
}

impl DockMode {
    /// Stable display order used by native surfaces.
    pub const ALL: [Self; 3] = [Self::Voice, Self::Interact, Self::Conversation];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Voice => "Voice",
            Self::Interact => "Interact",
            Self::Conversation => "Conversation",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Voice => "Speak a goal and stay hands-free.",
            Self::Interact => "Work directly with the visible computer context.",
            Self::Conversation => "Explore, clarify and shape an idea with Neon.",
        }
    }
}

/// A top-level choice from the Layer Dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockAction {
    Mode(DockMode),
    ManageModels,
}

/// A user's Interact-mode selection from the native target picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSelection {
    pub target_id: String,
    pub goal: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_modes_are_peer_entries_in_the_product_order() {
        assert_eq!(
            DockMode::ALL.map(DockMode::label),
            ["Voice", "Interact", "Conversation"]
        );
    }

    #[test]
    fn model_management_is_a_secondary_dock_action() {
        assert_ne!(
            DockAction::ManageModels,
            DockAction::Mode(DockMode::Interact)
        );
    }

    #[test]
    fn every_mode_has_a_distinct_description() {
        let descriptions = DockMode::ALL.map(DockMode::description);
        assert_ne!(descriptions[0], descriptions[1]);
        assert_ne!(descriptions[1], descriptions[2]);
        assert_ne!(descriptions[0], descriptions[2]);
    }
}
