"""Changed-region UI grounding for custom GPU-rendered application canvases.

The detector consumes frames and dirty rectangles supplied by the executor. It
never captures windows, enumerates applications, or falls back to full-frame
scanning. The default ONNX output contract is rows of
[x1, y1, x2, y2, score, class_id] in model-input coordinates.
"""
from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any


class GroundingError(RuntimeError):
    """The local UI-element detector is unavailable or returned invalid data."""


@dataclass(frozen=True, slots=True)
class ChangedRegion:
    x: int
    y: int
    width: int
    height: int

    def __post_init__(self) -> None:
        if self.x < 0 or self.y < 0 or self.width <= 0 or self.height <= 0:
            raise ValueError("Changed regions require non-negative origins and positive size.")


@dataclass(frozen=True, slots=True)
class GroundedElement:
    label: str
    score: float
    bounds: ChangedRegion
    class_id: int


def _default_preprocess(crop: Any, width: int, height: int) -> Any:
    try:
        import numpy as np
    except ImportError as exc:
        raise GroundingError("UI grounding requires numpy and onnxruntime-directml.") from exc
    image = np.asarray(crop)
    if image.ndim != 3 or image.shape[2] < 3:
        raise GroundingError("Expected an HWC image with at least three color channels.")
    source_h, source_w = image.shape[:2]
    ys = np.linspace(0, source_h - 1, height).astype(np.int32)
    xs = np.linspace(0, source_w - 1, width).astype(np.int32)
    resized = image[ys][:, xs, :3][:, :, ::-1]
    tensor = resized.astype(np.float32) / 255.0
    return np.transpose(tensor, (2, 0, 1))[None, ...]


class OnnxUiElementDetector:
    """Runs a local ONNX detector against only executor-provided dirty regions."""

    def __init__(
        self,
        model_path: str | Path,
        *,
        session: Any | None = None,
        providers: Sequence[str] = ("DmlExecutionProvider",),
        input_size: tuple[int, int] = (640, 640),
        labels: Sequence[str] = (),
        score_threshold: float = 0.35,
        preprocessor: Callable[[Any, int, int], Any] = _default_preprocess,
    ) -> None:
        self.model_path = Path(model_path)
        self._session = session
        self.providers = tuple(providers)
        self.input_size = input_size
        self.labels = tuple(labels)
        self.score_threshold = score_threshold
        self._preprocess = preprocessor
        if not (0.0 <= score_threshold <= 1.0):
            raise ValueError("score_threshold must be between zero and one.")
        if len(input_size) != 2 or min(input_size) <= 0:
            raise ValueError("input_size must contain positive width and height.")

    @classmethod
    def from_env(cls, **kwargs: Any) -> OnnxUiElementDetector:
        import os

        model_path = os.environ.get("NEON_GROUNDING_ONNX")
        if not model_path:
            raise GroundingError("Set NEON_GROUNDING_ONNX to an installed local detector model.")
        return cls(model_path, **kwargs)

    def _get_session(self) -> Any:
        if self._session is not None:
            return self._session
        if not self.model_path.is_file():
            raise GroundingError(f"Local grounding model does not exist: {self.model_path}")
        try:
            import onnxruntime as ort
        except ImportError as exc:
            raise GroundingError(
                "Install the optional onnxruntime-directml dependency to use local UI grounding."
            ) from exc
        available = set(ort.get_available_providers())
        if "DmlExecutionProvider" not in available:
            raise GroundingError("ONNX Runtime DirectML is unavailable on this machine.")
        requested = [provider for provider in self.providers if provider in available]
        if "DmlExecutionProvider" not in requested:
            raise GroundingError("The configured providers must include DirectML.")
        try:
            self._session = ort.InferenceSession(str(self.model_path), providers=requested)
        except Exception as exc:
            raise GroundingError(f"Could not load the local ONNX detector: {exc}") from exc
        return self._session

    @staticmethod
    def _rows(output: Any) -> list[list[float]]:
        if hasattr(output, "tolist"):
            output = output.tolist()
        while (
            isinstance(output, list)
            and len(output) == 1
            and isinstance(output[0], list)
            and output[0]
            and isinstance(output[0][0], list)
        ):
            output = output[0]
        if not isinstance(output, list):
            raise GroundingError("Detector output must be a list of detection rows.")
        rows: list[list[float]] = []
        for row in output:
            if not isinstance(row, (list, tuple)) or len(row) < 6:
                raise GroundingError("Each detector row must contain six values.")
            try:
                rows.append([float(value) for value in row[:6]])
            except (TypeError, ValueError) as exc:
                raise GroundingError("Detector output contains a non-numeric value.") from exc
        return rows

    def detect_changed_regions(
        self,
        frame: Any,
        changed_regions: Sequence[ChangedRegion],
    ) -> tuple[GroundedElement, ...]:
        """Detect controls in dirty rectangles only; an empty list does no inference."""
        if not changed_regions:
            return ()
        frame_height, frame_width = frame.shape[:2]
        session = self._get_session()
        input_meta = session.get_inputs()[0]
        input_name = input_meta.name
        input_width, input_height = self.input_size
        found: list[GroundedElement] = []

        for region in changed_regions:
            left = min(region.x, frame_width)
            top = min(region.y, frame_height)
            right = min(region.x + region.width, frame_width)
            bottom = min(region.y + region.height, frame_height)
            if right <= left or bottom <= top:
                continue
            crop = frame[top:bottom, left:right]
            tensor = self._preprocess(crop, input_width, input_height)
            outputs = session.run(None, {input_name: tensor})
            if not outputs:
                continue
            for x1, y1, x2, y2, score, class_value in self._rows(outputs[0]):
                if score < self.score_threshold:
                    continue
                class_id = int(class_value)
                label = (
                    self.labels[class_id]
                    if 0 <= class_id < len(self.labels)
                    else f"element-{class_id}"
                )
                scale_x = (right - left) / input_width
                scale_y = (bottom - top) / input_height
                x = left + max(0, min(right - left, int(x1 * scale_x)))
                y = top + max(0, min(bottom - top, int(y1 * scale_y)))
                end_x = left + max(0, min(right - left, int(x2 * scale_x)))
                end_y = top + max(0, min(bottom - top, int(y2 * scale_y)))
                if end_x > x and end_y > y:
                    found.append(
                        GroundedElement(
                            label=label,
                            score=score,
                            bounds=ChangedRegion(x, y, end_x - x, end_y - y),
                            class_id=class_id,
                        )
                    )
        return tuple(found)


class _SharedMemoryFrame:
    def __init__(self, memory: Any, array: Any) -> None:
        self._memory = memory
        self._array = array
        self.shape = array.shape

    def __getitem__(self, key: Any) -> Any:
        return self._array[key]

    def close(self) -> None:
        self._memory.close()


class SharedMemoryFrameResolver:
    """Resolve executor-owned frame handles without serializing pixel buffers."""

    def resolve(
        self, frame_id: str, *, width: int, height: int, channels: int = 4
    ) -> _SharedMemoryFrame:
        if not frame_id or width <= 0 or height <= 0 or channels not in (3, 4):
            raise ValueError("Shared frame descriptor is invalid.")
        expected_bytes = width * height * channels
        if expected_bytes > 100_000_000:
            raise ValueError("Shared frame exceeds the 100 MB safety limit.")
        try:
            from multiprocessing import shared_memory

            import numpy as np
        except ImportError as exc:
            raise GroundingError("Shared-memory frame resolution requires numpy.") from exc
        memory = shared_memory.SharedMemory(name=frame_id, create=False)
        if memory.size < expected_bytes:
            memory.close()
            raise GroundingError("Shared-memory frame is smaller than its declared dimensions.")
        array = np.ndarray((height, width, channels), dtype=np.uint8, buffer=memory.buf)
        return _SharedMemoryFrame(memory, array)
