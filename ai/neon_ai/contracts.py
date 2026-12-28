"""Stable, provider-neutral contracts for AI capabilities."""
from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from typing import Any


class RiskLevel(StrEnum):
    LOW = "low"
    MODERATE = "moderate"
    HIGH = "high"


@dataclass(frozen=True, slots=True)
class ObservedTarget:
    target_id: str
    application: str | None = None
    title: str | None = None
    content_excerpt: str | None = None


@dataclass(frozen=True, slots=True)
class ObservedAccessibilityElement:
    target_id: str
    element_id: str
    parent_element_id: str | None
    role: str
    label: str | None
    depth: int
    is_password: bool
    is_enabled: bool | None = None
    is_offscreen: bool | None = None


@dataclass(frozen=True, slots=True)
class PlanningContext:
    task_id: str
    goal: str
    targets: tuple[ObservedTarget, ...]
    constraints: tuple[str, ...] = ()
    accessibility_elements: tuple[ObservedAccessibilityElement, ...] = ()


@dataclass(frozen=True, slots=True)
class PlannedAction:
    step_id: str
    description: str
    expected_outcome: str
    risk: RiskLevel
    requires_approval: bool = True
    command: dict[str, str] | None = None


@dataclass(frozen=True, slots=True)
class TaskPlan:
    task_id: str
    summary: str
    steps: tuple[PlannedAction, ...]
    revision: int = 1

    def to_dict(self) -> dict[str, Any]:
        return {
            "protocol_version": "v1",
            "task_id": self.task_id,
            "revision": self.revision,
            "summary": self.summary,
            "steps": [
                {
                    "step_id": step.step_id,
                    "description": step.description,
                    "expected_outcome": step.expected_outcome,
                    "risk": step.risk.value,
                    "requires_approval": step.requires_approval,
                    **({"command": step.command} if step.command is not None else {}),
                }
                for step in self.steps
            ],
        }
