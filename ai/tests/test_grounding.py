from neon_ai.grounding import ChangedRegion, GroundedElement, OnnxUiElementDetector


class FakeFrame:
    shape = (100, 120, 3)

    def __getitem__(self, key):
        return key


class FakeSession:
    def __init__(self):
        self.calls = []

    def get_inputs(self):
        return [type("Input", (), {"name": "images"})()]

    def run(self, _outputs, inputs):
        self.calls.append(inputs["images"])
        return [[[10, 20, 50, 60, 0.92, 1]]]


def test_detector_runs_only_for_supplied_changed_regions_and_offsets_boxes():
    session = FakeSession()
    detector = OnnxUiElementDetector(
        "unused.onnx",
        session=session,
        labels=("button", "slider"),
        preprocessor=lambda crop, width, height: (crop, width, height),
    )

    result = detector.detect_changed_regions(
        FakeFrame(), [ChangedRegion(20, 30, 40, 40), ChangedRegion(80, 80, 50, 50)]
    )

    assert len(session.calls) == 2
    assert result == (
        GroundedElement("slider", 0.92, ChangedRegion(20, 31, 3, 2), 1),
        GroundedElement("slider", 0.92, ChangedRegion(80, 80, 3, 1), 1),
    )


def test_empty_dirty_region_list_does_not_load_or_run_model():
    detector = OnnxUiElementDetector("missing.onnx")

    assert detector.detect_changed_regions(FakeFrame(), []) == ()


def test_changed_region_requires_positive_dimensions():
    import pytest

    with pytest.raises(ValueError):
        ChangedRegion(0, 0, 0, 10)
