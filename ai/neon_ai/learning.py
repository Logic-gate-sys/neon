"""Consent-aware app documentation and demonstration-to-skill learning."""
from __future__ import annotations

import hashlib
import time
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field
from typing import ClassVar


class LearningError(RuntimeError):
    """Learning input or skill state is invalid."""


@dataclass(frozen=True, slots=True)
class DocumentationChunk:
    app_id: str
    source: str
    heading: str
    text: str


@dataclass(frozen=True, slots=True)
class DemonstrationEvent:
    app_id: str
    action: str
    control_role: str
    target_label: str | None = None
    timestamp_ms: int = 0


@dataclass(slots=True)
class WorkflowSkill:
    skill_id: str
    app_id: str
    name: str
    steps: tuple[DemonstrationEvent, ...]
    status: str = "proposed"
    verified: bool = False
    feedback: list[str] = field(default_factory=list)
    correction: str | None = None


class DocumentationIngestor:
    """Ingests caller-provided local text; it does not fetch remote documents."""

    def ingest(self, app_id: str, source: str, content: str) -> tuple[DocumentationChunk, ...]:
        if not app_id or not source or not isinstance(content, str):
            raise ValueError("Documentation requires app_id, source and text content.")
        if len(content) > 2_000_000:
            raise ValueError("Documentation exceeds the 2 MiB ingestion limit.")
        chunks: list[DocumentationChunk] = []
        heading = "Overview"
        current: list[str] = []
        for line in content.splitlines():
            if line.lstrip().startswith("#"):
                if current:
                    chunks.append(DocumentationChunk(app_id, source, heading, "\n".join(current).strip()))
                    current = []
                heading = line.lstrip("# ").strip()[:160] or "Section"
            elif line.strip():
                current.append(line.strip())
        if current:
            chunks.append(DocumentationChunk(app_id, source, heading, "\n".join(current).strip()))
        if not chunks and content.strip():
            chunks.append(DocumentationChunk(app_id, source, heading, content.strip()))
        return tuple(chunks)


class DemoRecorder:
    """Records semantic control demonstrations only while explicit consent is active.

    Text entry, clipboard contents, passwords, raw key values, audio and screen
    pixels are intentionally excluded from the event contract.
    """

    _ALLOWED_ACTIONS: ClassVar[frozenset[str]] = frozenset({"click", "select", "drag", "navigate", "toggle", "invoke"})
    _SENSITIVE_ROLES: ClassVar[frozenset[str]] = frozenset({"password", "text_entry", "editable_text", "clipboard", "secret"})

    def __init__(self) -> None:
        self._recording_app: str | None = None
        self._events: list[DemonstrationEvent] = []
        self._last_events: tuple[DemonstrationEvent, ...] = ()

    def start(self, app_id: str, *, user_authorized: bool) -> None:
        if not user_authorized:
            raise LearningError("A demonstration can only be recorded with explicit user consent.")
        if not app_id:
            raise ValueError("app_id is required.")
        self._recording_app = app_id
        self._events = []
        self._last_events = ()

    def record(self, event: DemonstrationEvent) -> bool:
        if self._recording_app is None:
            return False
        if event.app_id != self._recording_app:
            return False
        if event.action not in self._ALLOWED_ACTIONS:
            return False
        if event.control_role.lower() in self._SENSITIVE_ROLES:
            return False
        safe_label = event.target_label
        if safe_label and len(safe_label) > 120:
            safe_label = safe_label[:120]
        self._events.append(
            DemonstrationEvent(
                event.app_id, event.action, event.control_role[:64],
                safe_label, event.timestamp_ms or int(time.time() * 1000),
            )
        )
        return True

    def stop(self) -> tuple[DemonstrationEvent, ...]:
        events = tuple(self._events)
        self._recording_app = None
        self._events = []
        self._last_events = events
        return events

    @property
    def last_events(self) -> tuple[DemonstrationEvent, ...]:
        return self._last_events


class SkillLearningService:
    """Turns observed demonstrations into skills only after replay verification."""

    def __init__(self) -> None:
        self.documentation = DocumentationIngestor()
        self.recorder = DemoRecorder()
        self._docs: dict[str, list[DocumentationChunk]] = {}
        self._skills: dict[str, WorkflowSkill] = {}

    def ingest_documentation(self, app_id: str, source: str, content: str) -> int:
        chunks = self.documentation.ingest(app_id, source, content)
        self._docs.setdefault(app_id, []).extend(chunks)
        return len(chunks)

    def documentation_for(self, app_id: str) -> tuple[DocumentationChunk, ...]:
        return tuple(self._docs.get(app_id, ()))

    def propose_skill(self, app_id: str, name: str,
                      events: Iterable[DemonstrationEvent]) -> WorkflowSkill:
        steps = tuple(events)
        if not app_id or not name.strip() or not steps:
            raise LearningError("A proposed skill needs an app, name and at least one step.")
        if any(step.app_id != app_id for step in steps):
            raise LearningError("A skill cannot combine demonstrations from different apps.")
        digest = hashlib.sha256(
            (app_id + name + repr(steps)).encode("utf-8")
        ).hexdigest()[:16]
        skill = WorkflowSkill(f"skill-{digest}", app_id, name.strip(), steps)
        self._skills[skill.skill_id] = skill
        return skill

    def propose_recorded_skill(self, app_id: str, name: str) -> WorkflowSkill:
        """Create a proposal only from the most recently consented recording."""
        events = self.recorder.last_events
        if not events:
            raise LearningError("No consented demonstration is available to turn into a skill.")
        if any(event.app_id != app_id for event in events):
            raise LearningError("The recorded demonstration belongs to a different app.")
        return self.propose_skill(app_id, name, events)

    def verify_skill(
        self, skill_id: str, replay_verifier: Callable[[WorkflowSkill], bool]
    ) -> WorkflowSkill:
        skill = self._require_skill(skill_id)
        if skill.status == "rejected":
            raise LearningError("Rejected skills cannot be verified.")
        if not replay_verifier(skill):
            skill.status = "needs_review"
            skill.verified = False
            return skill
        skill.status = "verified"
        skill.verified = True
        return skill

    def feedback(self, skill_id: str, feedback: str,
                 correction: str | None = None) -> WorkflowSkill:
        skill = self._require_skill(skill_id)
        normalized = feedback.strip().lower()
        if normalized in {"not right", "incorrect", "reject"}:
            skill.status = "needs_correction"
            skill.verified = False
            skill.correction = correction.strip() if correction else None
            skill.feedback.append("Not right")
        elif normalized in {"keep", "correct", "works"}:
            if not skill.verified:
                raise LearningError("A skill must pass replay verification before it can be kept.")
            skill.feedback.append("Keep")
        else:
            raise ValueError("Feedback must be Keep or Not right.")
        return skill

    def get_skill(self, skill_id: str) -> WorkflowSkill:
        return self._require_skill(skill_id)

    def _require_skill(self, skill_id: str) -> WorkflowSkill:
        try:
            return self._skills[skill_id]
        except KeyError as exc:
            raise LearningError(f"Unknown workflow skill: {skill_id}") from exc
