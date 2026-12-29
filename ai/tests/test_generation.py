import pytest

from neon_ai.generation import VisualGenerationService, VisualSpecError, validate_visual_spec


def valid_spec():
    return {
        "schema_version": "visual-spec.v1",
        "spec_id": "simulation-1",
        "title": "Damped oscillator",
        "components": [
            {"id": "tabs", "type": "tabs", "tabs": ["Explore", "Derive", "Animate"]},
            {"id": "plot", "type": "plot", "points": [[0, 1], [1, 0.7]]},
            {"id": "equation", "type": "latex", "expression": "x(t)=Ae^{-bt}"},
            {"id": "damping", "type": "slider", "variable": "damping", "min": 0, "max": 5, "value": 1},
        ],
        "bindings": [
            {"source_anchor": "pdf:gamma", "target_component": "damping", "direction": "bidirectional"}
        ],
    }


def test_generation_returns_validated_declarative_visual_spec():
    result = VisualGenerationService().create(valid_spec())

    assert result["schema_version"] == "visual-spec.v1"
    assert result["bindings"][0]["direction"] == "bidirectional"
    assert result["components"][1]["points"] == [[0, 1], [1, 0.7]]


def test_generation_rejects_native_window_management_fields():
    payload = valid_spec()
    payload["window_handle"] = 123

    with pytest.raises(VisualSpecError, match="Native/window-management"):
        validate_visual_spec(payload)


def test_generation_rejects_active_svg_content():
    payload = valid_spec()
    payload["components"].append({
        "id": "diagram", "type": "svg",
        "markup": '<svg onload="alert(1)"><script>alert(1)</script></svg>',
    })

    with pytest.raises(VisualSpecError, match="active content"):
        validate_visual_spec(payload)


def test_generation_rejects_unsupported_executable_component_fields_and_latex():
    payload = valid_spec()
    payload["components"][0]["onClick"] = "window.alert(1)"
    with pytest.raises(VisualSpecError, match="Unsupported tabs component fields"):
        validate_visual_spec(payload)

    payload = valid_spec()
    payload["components"][2]["expression"] = r"\\write18{curl example.invalid}"
    with pytest.raises(VisualSpecError, match="unsupported commands"):
        validate_visual_spec(payload)
