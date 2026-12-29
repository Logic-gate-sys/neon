"""Validated declarative visual artifacts for surface/ui/.

This module emits data-only visual specifications. It intentionally has no
window handles, native calls, process execution, or arbitrary JavaScript.
"""
from __future__ import annotations

import json
import math
import re
from dataclasses import dataclass
from typing import Any


class VisualSpecError(ValueError):
    """A generated visual specification violates the surface contract."""


_ALLOWED_COMPONENTS = {"tabs", "plot", "svg", "latex", "slider"}
_ALLOWED_TOP_LEVEL_FIELDS = {"schema_version", "spec_id", "title", "components", "bindings"}
_ALLOWED_COMPONENT_FIELDS = {
    "tabs": {"id", "type", "tabs", "selected"},
    "plot": {"id", "type", "points", "label", "x_label", "y_label"},
    "svg": {"id", "type", "markup"},
    "latex": {"id", "type", "expression"},
    "slider": {"id", "type", "variable", "min", "max", "value", "step", "label"},
}
_ALLOWED_BINDING_FIELDS = {"source_anchor", "target_component", "direction", "variable"}
_FORBIDDEN_SVG = re.compile(
    r"<\s*(script|foreignObject)\b|\bon[a-z]+\s*=|"
    r"(?:href|src)\s*=\s*['\"]\s*(?:https?:|file:|javascript:)",
    re.IGNORECASE,
)
_FORBIDDEN_KEYS = {
    "hwnd", "window_handle", "window_management", "setwindowshookex",
    "createwindow", "native_command", "shell_command", "process_command",
}


@dataclass(frozen=True, slots=True)
class VisualSpec:
    spec_id: str
    title: str
    components: tuple[dict[str, Any], ...]
    bindings: tuple[dict[str, Any], ...]

    def to_dict(self) -> dict[str, Any]:
        return {
            "schema_version": "visual-spec.v1",
            "spec_id": self.spec_id,
            "title": self.title,
            "components": [dict(component) for component in self.components],
            "bindings": [dict(binding) for binding in self.bindings],
        }

    def to_json(self) -> str:
        return json.dumps(self.to_dict(), ensure_ascii=False, separators=(",", ":"))


def _reject_native_keys(value: Any) -> None:
    if isinstance(value, dict):
        for key, child in value.items():
            if str(key).lower() in _FORBIDDEN_KEYS:
                raise VisualSpecError(f"Native/window-management field is not allowed: {key}")
            _reject_native_keys(child)
    elif isinstance(value, (list, tuple)):
        for child in value:
            _reject_native_keys(child)


def validate_visual_spec(payload: dict[str, Any]) -> VisualSpec:
    if not isinstance(payload, dict):
        raise VisualSpecError("Visual specification must be an object.")
    _reject_native_keys(payload)
    unknown_top_level = set(payload) - _ALLOWED_TOP_LEVEL_FIELDS
    if unknown_top_level:
        raise VisualSpecError(f"Unsupported visual-spec fields: {sorted(unknown_top_level)}")
    if payload.get("schema_version", "visual-spec.v1") != "visual-spec.v1":
        raise VisualSpecError("Unsupported visual specification version.")
    spec_id, title = payload.get("spec_id"), payload.get("title")
    components, bindings = payload.get("components"), payload.get("bindings", [])
    if not isinstance(spec_id, str) or not spec_id.strip() or len(spec_id) > 100:
        raise VisualSpecError("spec_id must be a non-empty string of at most 100 characters.")
    if not isinstance(title, str) or not title.strip() or len(title) > 160:
        raise VisualSpecError("title must be a non-empty string of at most 160 characters.")
    if not isinstance(components, list) or not 1 <= len(components) <= 64:
        raise VisualSpecError("components must contain between 1 and 64 entries.")
    if not isinstance(bindings, list) or len(bindings) > 128:
        raise VisualSpecError("bindings must contain at most 128 entries.")

    ids: set[str] = set()
    normalized: list[dict[str, Any]] = []
    for component in components:
        if not isinstance(component, dict):
            raise VisualSpecError("Each component must be an object.")
        kind, component_id = component.get("type"), component.get("id")
        if not isinstance(kind, str) or kind not in _ALLOWED_COMPONENTS:
            raise VisualSpecError(f"Unsupported visual component type: {kind}")
        unknown_fields = set(component) - _ALLOWED_COMPONENT_FIELDS[kind]
        if unknown_fields:
            raise VisualSpecError(f"Unsupported {kind} component fields: {sorted(unknown_fields)}")
        if not isinstance(component_id, str) or not component_id or component_id in ids:
            raise VisualSpecError("Component IDs must be non-empty and unique.")
        ids.add(component_id)
        if kind == "tabs":
            tabs = component.get("tabs")
            if not isinstance(tabs, list) or not tabs or not all(
                isinstance(tab, str) and tab.strip() for tab in tabs
            ):
                raise VisualSpecError("Tabs require a non-empty list of labels.")
            if component.get("selected") is not None and component["selected"] not in tabs:
                raise VisualSpecError("Selected tab must match one of the declared labels.")
        elif kind == "plot":
            points = component.get("points")
            if not isinstance(points, list) or len(points) > 20_000:
                raise VisualSpecError("Plot points must be a bounded list.")
            for point in points:
                if (
                    not isinstance(point, (list, tuple))
                    or len(point) != 2
                    or not all(
                        isinstance(number, (int, float)) and math.isfinite(number)
                        for number in point
                    )
                ):
                    raise VisualSpecError("Plot points must be numeric [x, y] pairs.")
        elif kind == "svg":
            markup = component.get("markup")
            if not isinstance(markup, str) or len(markup) > 250_000:
                raise VisualSpecError("SVG markup must be a bounded string.")
            if _FORBIDDEN_SVG.search(markup):
                raise VisualSpecError("SVG contains active content or external references.")
        elif kind == "latex":
            expression = component.get("expression")
            if (
                not isinstance(expression, str)
                or len(expression) > 8_000
                or re.search(r"\\\\(?:input|include|write18|href|htmlClass)\\b", expression)
            ):
                raise VisualSpecError("LaTeX expression is invalid or contains unsupported commands.")
        elif kind == "slider":
            minimum, maximum, value = (
                component.get("min"), component.get("max"), component.get("value")
            )
            if not all(
                isinstance(number, (int, float)) and math.isfinite(number)
                for number in (minimum, maximum, value)
            ):
                raise VisualSpecError("Slider min, max and value must be numeric.")
            if minimum >= maximum or not minimum <= value <= maximum:
                raise VisualSpecError("Slider range or initial value is invalid.")
            if not isinstance(component.get("variable"), str) or not component["variable"]:
                raise VisualSpecError("Sliders must bind to a named variable.")
        normalized.append(dict(component))

    checked_bindings: list[dict[str, Any]] = []
    for binding in bindings:
        if not isinstance(binding, dict):
            raise VisualSpecError("Each binding must be an object.")
        unknown_fields = set(binding) - _ALLOWED_BINDING_FIELDS
        if unknown_fields:
            raise VisualSpecError(f"Unsupported binding fields: {sorted(unknown_fields)}")
        source, target = binding.get("source_anchor"), binding.get("target_component")
        if (
            not isinstance(source, str)
            or not source
            or not isinstance(target, str)
            or target not in ids
        ):
            raise VisualSpecError("Bindings must reference a source anchor and known component.")
        direction = binding.get("direction", "bidirectional")
        if not isinstance(direction, str) or direction not in {
            "source_to_target", "target_to_source", "bidirectional"
        }:
            raise VisualSpecError("Unsupported variable binding direction.")
        checked_bindings.append(dict(binding))

    return VisualSpec(spec_id, title, tuple(normalized), tuple(checked_bindings))


class VisualGenerationService:
    """Validates model-produced visual data before it reaches the surface."""

    def create(self, payload: dict[str, Any]) -> dict[str, Any]:
        return validate_visual_spec(payload).to_dict()
