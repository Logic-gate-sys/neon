//! Platform-neutral anchor update channel between the harness and surface UI.
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};

#[derive(Debug, Clone, PartialEq)]
pub struct CoordinateAnchor {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub display_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorUpdate {
    pub node_id: String,
    pub anchor: Option<CoordinateAnchor>,
    pub revision: u64,
}

pub trait AnchorUpdateSink {
    fn push_anchor_update(&mut self, update: AnchorUpdate);
}

pub struct SurfaceAnchorUpdateSender(Sender<AnchorUpdate>);
pub struct SurfaceAnchorUpdateReceiver(Receiver<AnchorUpdate>);

pub fn anchor_update_channel() -> (SurfaceAnchorUpdateSender, SurfaceAnchorUpdateReceiver) {
    let (sender, receiver) = mpsc::channel();
    (
        SurfaceAnchorUpdateSender(sender),
        SurfaceAnchorUpdateReceiver(receiver),
    )
}

impl AnchorUpdateSink for SurfaceAnchorUpdateSender {
    fn push_anchor_update(&mut self, update: AnchorUpdate) {
        let _ = self.0.send(update);
    }
}

impl SurfaceAnchorUpdateReceiver {
    pub fn try_recv(&self) -> Result<AnchorUpdate, TryRecvError> {
        self.0.try_recv()
    }

    pub fn recv_timeout(
        &self,
        timeout: std::time::Duration,
    ) -> Result<AnchorUpdate, RecvTimeoutError> {
        self.0.recv_timeout(timeout)
    }
}
