use neon_executor::{
    ExecutorError,
    perception::{PerceptionAdapter, TargetDiscoveryAdapter},
};
use neon_proto::v1::{
    AvailableTarget, ContextTarget, ObservedTarget, PerceptionPolicy, PerceptionSnapshot,
    TaskContext,
};

struct FakeDesktop {
    candidates: Vec<AvailableTarget>,
}

impl TargetDiscoveryAdapter for FakeDesktop {
    fn discover_targets(&mut self) -> Result<Vec<AvailableTarget>, ExecutorError> {
        Ok(self.candidates.clone())
    }
}

impl PerceptionAdapter for FakeDesktop {
    fn observe(
        &mut self,
        selected: &TaskContext,
        policy: PerceptionPolicy,
    ) -> Result<PerceptionSnapshot, ExecutorError> {
        let targets = selected
            .selected_targets
            .iter()
            .take(policy.max_targets)
            .map(|target| ObservedTarget {
                target_id: target.target_id.clone(),
                application: target.application.clone(),
                title: Some(target.description.clone()),
                content_excerpt: None,
                observed_at_unix_ms: 1,
            })
            .collect();

        Ok(PerceptionSnapshot {
            targets,
            accessibility_elements: Vec::new(),
            accessibility_elements: Vec::new(),
            warnings: Vec::new(),
        })
    }
}

#[test]
fn discovery_returns_descriptors_without_reading_content() {
    let mut desktop = FakeDesktop {
        candidates: vec![AvailableTarget {
            target_id: "window-1".into(),
            application: "Editor".into(),
            title: "Draft".into(),
        }],
    };

    let targets = desktop.discover_targets().unwrap();

    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].target_id, "window-1");
    assert_eq!(targets[0].title, "Draft");
}

#[test]
fn perception_observes_only_explicitly_selected_targets() {
    let mut desktop = FakeDesktop {
        candidates: vec![
            AvailableTarget {
                target_id: "window-1".into(),
                application: "Editor".into(),
                title: "Draft".into(),
            },
            AvailableTarget {
                target_id: "window-2".into(),
                application: "Browser".into(),
                title: "Private tab".into(),
            },
        ],
    };
    let selected = TaskContext {
        selected_targets: vec![ContextTarget {
            target_id: "window-1".into(),
            application: Some("Editor".into()),
            description: "Draft".into(),
        }],
        constraints: Vec::new(),
    };

    let snapshot = desktop
        .observe(&selected, PerceptionPolicy::default())
        .unwrap();

    assert_eq!(snapshot.targets.len(), 1);
    assert_eq!(snapshot.targets[0].target_id, "window-1");
    assert!(snapshot.targets[0].content_excerpt.is_none());
}
