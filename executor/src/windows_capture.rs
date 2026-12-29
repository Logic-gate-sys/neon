//! Window-scoped Windows.Graphics.Capture with dirty-region reporting.
//!
//! The callback receives an ephemeral in-process D3D texture handle and dirty
//! rectangles. It must consume the handle synchronously before returning;
//! neither pixels nor screenshot byte arrays cross the harness/UI IPC boundary.
//! Capture is always window-scoped and refuses Neon's own overlay HWND.

use std::{
    ffi::c_void,
    sync::Arc,
    time::Duration,
};
use windows::core::Interface;
use windows_capture::{
    capture::{CaptureControl, Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
    window::Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangedRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The D3D texture handle is borrowed for the duration of the callback only.
/// Do not store it or forward it to another thread without AddRef/ownership.
#[derive(Debug, Clone)]
pub struct CaptureFrameDescriptor {
    pub texture_handle: usize,
    pub width: u32,
    pub height: u32,
    pub changed_rects: Vec<ChangedRect>,
}

pub type CaptureFrameCallback =
    Arc<dyn Fn(CaptureFrameDescriptor) -> Result<(), String> + Send + Sync>;

struct CaptureFlags {
    callback: CaptureFrameCallback,
}

struct WindowCaptureHandler {
    callback: CaptureFrameCallback,
}

impl GraphicsCaptureApiHandler for WindowCaptureHandler {
    type Flags = CaptureFlags;
    type Error = String;

    fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            callback: context.flags.callback,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let changed_rects = frame
            .dirty_regions()
            .map_err(|error| format!("could not read WGC dirty regions: {error}"))?
            .into_iter()
            .map(|rect| ChangedRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            })
            .collect();

        let descriptor = CaptureFrameDescriptor {
            texture_handle: frame.as_raw_texture().as_raw() as usize,
            width: frame.width(),
            height: frame.height(),
            changed_rects,
        };
        (self.callback)(descriptor)
    }
}

pub struct WindowCaptureSession {
    control: Option<CaptureControl<WindowCaptureHandler, String>>,
}

impl WindowCaptureSession {
    /// Starts capture for one explicitly selected HWND. The overlay HWND is
    /// rejected, and secondary windows/cursor/border are excluded.
    pub fn start(
        target_hwnd: isize,
        neon_overlay_hwnd: isize,
        callback: CaptureFrameCallback,
    ) -> Result<Self, String> {
        if target_hwnd == 0 || target_hwnd == neon_overlay_hwnd {
            return Err("refusing to capture an invalid target or Neon's own overlay".into());
        }

        let window = Window::from_raw_hwnd(target_hwnd as *mut c_void);
        let settings = Settings::new(
            window,
            CursorCaptureSettings::WithoutCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Exclude,
            MinimumUpdateIntervalSettings::Custom(Duration::from_millis(16)),
            DirtyRegionSettings::ReportOnly,
            ColorFormat::Bgra8,
            CaptureFlags { callback },
        );

        let control = WindowCaptureHandler::start_free_threaded(settings)
            .map_err(|error| format!("could not start Windows.Graphics.Capture: {error}"))?;
        Ok(Self {
            control: Some(control),
        })
    }

    pub fn stop(mut self) -> Result<(), String> {
        self.control
            .take()
            .ok_or_else(|| "capture session is already stopped".to_owned())?
            .stop()
            .map_err(|error| format!("could not stop WGC session: {error}"))
    }
}
