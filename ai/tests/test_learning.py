import pytest

from neon_ai.learning import (
    DemonstrationEvent,
    LearningError,
    SkillLearningService,
)


def test_demo_recording_requires_consent_and_filters_sensitive_events():
    service = SkillLearningService()

    with pytest.raises(LearningError, match="explicit user consent"):
        service.recorder.start("editor", user_authorized=False)

    service.recorder.start("editor", user_authorized=True)
    assert service.recorder.record(
        DemonstrationEvent("editor", "click", "button", "Export")
    )
    assert not service.recorder.record(
        DemonstrationEvent("editor", "invoke", "password", "secret")
    )
    assert not service.recorder.record(
        DemonstrationEvent("browser", "click", "button", "Other app")
    )
    assert len(service.recorder.stop()) == 1


def test_skill_is_reusable_only_after_verification_and_feedback_can_correct_it():
    service = SkillLearningService()
    events = (
        DemonstrationEvent("editor", "click", "button", "Export"),
        DemonstrationEvent("editor", "select", "menu_item", "MP4"),
    )
    skill = service.propose_skill("editor", "Export MP4", events)

    assert skill.status == "proposed"
    skill = service.verify_skill(skill.skill_id, lambda _skill: False)
    assert skill.status == "needs_review"
    assert not skill.verified

    skill = service.verify_skill(skill.skill_id, lambda _skill: True)
    assert skill.status == "verified"
    assert skill.verified

    skill = service.feedback(skill.skill_id, "Not right", "Choose H.264 before export.")
    assert skill.status == "needs_correction"
    assert not skill.verified
    assert skill.correction == "Choose H.264 before export."


def test_documentation_ingestion_splits_local_content_into_sections():
    service = SkillLearningService()

    count = service.ingest_documentation(
        "editor", "local-guide.md", "# Export\nChoose a format.\n# Timeline\nTrim a clip."
    )

    chunks = service.documentation_for("editor")
    assert count == 2
    assert [chunk.heading for chunk in chunks] == ["Export", "Timeline"]


def test_recorded_demo_is_the_only_bridge_skill_proposal_source():
    service = SkillLearningService()
    service.recorder.start("obs", user_authorized=True)
    service.recorder.record(
        DemonstrationEvent("obs", "click", "button", "Start recording")
    )
    service.recorder.stop()

    skill = service.propose_recorded_skill("obs", "Start recording")

    assert skill.status == "proposed"
    assert len(skill.steps) == 1
