//! Live, cross-application context links and surface anchor updates.
use std::collections::HashMap;

pub use neon_surface::{AnchorUpdate, AnchorUpdateSink, CoordinateAnchor};

#[derive(Debug, Clone, PartialEq)]
pub struct ContextNode {
    pub id: String,
    pub app_id: String,
    pub resource: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextEdge {
    pub from: String,
    pub to: String,
    pub relation: String,
}

#[derive(Default)]
pub struct ContextGraph {
    nodes: HashMap<String, ContextNode>,
    edges: Vec<ContextEdge>,
    anchors: HashMap<String, CoordinateAnchor>,
    revision: u64,
}

impl ContextGraph {
    pub fn upsert_node(&mut self, node: ContextNode) {
        self.nodes.insert(node.id.clone(), node);
        self.revision += 1;
    }

    pub fn remove_node(&mut self, id: &str) {
        self.nodes.remove(id);
        self.anchors.remove(id);
        self.edges.retain(|edge| edge.from != id && edge.to != id);
        self.revision += 1;
    }

    /// Removes a node and sends a clearing update when it had a surface anchor.
    pub fn remove_node_with_sink(
        &mut self,
        id: &str,
        sink: &mut impl AnchorUpdateSink,
    ) -> bool {
        if !self.nodes.contains_key(id) {
            return false;
        }
        self.remove_node(id);
        sink.push_anchor_update(AnchorUpdate {
            node_id: id.into(),
            anchor: None,
            revision: self.revision,
        });
        true
    }

    pub fn link(&mut self, from: &str, to: &str, relation: impl Into<String>) -> bool {
        if from == to || !self.nodes.contains_key(from) || !self.nodes.contains_key(to) {
            return false;
        }
        let edge = ContextEdge {
            from: from.into(),
            to: to.into(),
            relation: relation.into(),
        };
        if !self.edges.contains(&edge) {
            self.edges.push(edge);
            self.revision += 1;
        }
        true
    }

    pub fn unlink(&mut self, from: &str, to: &str, relation: &str) {
        self.edges
            .retain(|edge| !(edge.from == from && edge.to == to && edge.relation == relation));
        self.revision += 1;
    }

    pub fn related(&self, id: &str) -> Vec<&ContextNode> {
        let mut ids = Vec::new();
        for edge in &self.edges {
            if edge.from == id {
                ids.push(edge.to.as_str());
            } else if edge.to == id {
                ids.push(edge.from.as_str());
            }
        }
        ids.into_iter()
            .filter_map(|key| self.nodes.get(key))
            .collect()
    }

    pub fn set_anchor(
        &mut self,
        id: &str,
        anchor: Option<CoordinateAnchor>,
        sink: &mut impl AnchorUpdateSink,
    ) -> bool {
        if !self.nodes.contains_key(id) {
            return false;
        }
        match &anchor {
            Some(value) => {
                self.anchors.insert(id.into(), value.clone());
            }
            None => {
                self.anchors.remove(id);
            }
        }
        self.revision += 1;
        sink.push_anchor_update(AnchorUpdate {
            node_id: id.into(),
            anchor,
            revision: self.revision,
        });
        true
    }

    pub fn node(&self, id: &str) -> Option<&ContextNode> {
        self.nodes.get(id)
    }

    pub fn edges(&self) -> &[ContextEdge] {
        &self.edges
    }

    pub fn anchor(&self, id: &str) -> Option<CoordinateAnchor> {
        self.anchors.get(id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_resources_across_apps_and_emits_anchor_updates() {
        let mut graph = ContextGraph::default();
        graph.upsert_node(ContextNode {
            id: "pdf".into(),
            app_id: "reader".into(),
            resource: "paper.pdf".into(),
            label: None,
        });
        graph.upsert_node(ContextNode {
            id: "timeline".into(),
            app_id: "editor".into(),
            resource: "video:00:10".into(),
            label: None,
        });

        assert!(graph.link("pdf", "timeline", "references"));
        assert_eq!(graph.related("pdf").len(), 1);

        let (mut sink, updates) = neon_surface::anchor_update_channel();
        assert!(graph.set_anchor(
            "pdf",
            Some(CoordinateAnchor {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0,
                display_id: None,
            }),
            &mut sink,
        ));
        let update = updates.try_recv().unwrap();
        assert_eq!(update.node_id, "pdf");
        assert!(update.anchor.is_some());

        assert!(graph.remove_node_with_sink("pdf", &mut sink));
        let cleared = updates.try_recv().unwrap();
        assert_eq!(cleared.node_id, "pdf");
        assert!(cleared.anchor.is_none());
    }
}
