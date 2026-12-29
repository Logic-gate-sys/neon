//! Windows.Media.Ocr adapter for surfaces supplied by the Windows Graphics
//! Capture pipeline. UI Automation remains the preferred structured path;
//! OCR is used only when a selected surface needs visual text extraction.
//!
//! Windows.Media.Ocr requires package identity on desktop. The MSIX packaging
//! step must provide that identity; callers should fall back to UIA if it is
//! unavailable rather than making OCR a startup requirement.

use crate::ExecutorError;
use windows::{
    Graphics::{DirectX::Direct3D11::IDirect3DSurface, Imaging::SoftwareBitmap},
    Media::Ocr::OcrEngine,
};

pub struct WindowsOcrAdapter {
    engine: OcrEngine,
    max_output_bytes: usize,
}

impl WindowsOcrAdapter {
    pub fn new(max_output_bytes: usize) -> Result<Self, ExecutorError> {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|error| {
            ExecutorError::new(format!(
                "Windows OCR is unavailable (the desktop package may lack package identity): {error}"
            ))
        })?;
        Ok(Self {
            engine,
            max_output_bytes,
        })
    }

    /// Recognize text from the current captured Direct3D surface. The surface
    /// is consumed in-process; no screenshot bytes are serialized to IPC.
    pub fn recognize_surface(&self, surface: &IDirect3DSurface) -> Result<String, ExecutorError> {
        let bitmap = SoftwareBitmap::CreateCopyFromSurfaceAsync(surface)
            .and_then(|operation| operation.join())
            .map_err(|error| {\n                ExecutorError::new(format!("could not prepare OCR surface: {error}"))\n            })?;
        let result = self
            .engine
            .RecognizeAsync(&bitmap)
            .and_then(|operation| operation.get())
            .map_err(|error| ExecutorError::new(format!("Windows OCR failed: {error}")))?;

        let lines = result
            .Lines()
            .map_err(|error| ExecutorError::new(format!("could not read OCR lines: {error}")))?;
        let mut output = String::new();
        for index in 0..lines.Size().unwrap_or(0) {
            let line = lines
                .GetAt(index)
                .and_then(|line| line.Text())
                .map_err(|error| ExecutorError::new(format!("could not read OCR line: {error}")))?;
            let line = line.to_string();
            let separator = if output.is_empty() { 0 } else { 1 };
            if output\n                .len()\n                .saturating_add(separator)\n                .saturating_add(line.len())\n                > self.max_output_bytes
            {
                break;
            }
            if separator == 1 {
                output.push('\n');
            }
            output.push_str(&line);
        }
        Ok(output)
    }
}
