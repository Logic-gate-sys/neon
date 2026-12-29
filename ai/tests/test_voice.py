from neon_ai.capabilities import SpeechAudio, Transcript
from neon_ai.runtime import SharedLiveContext
from neon_ai.voice import VoiceLoop


class FakeVad:
    def __init__(self, speech=True):
        self.speech = speech

    def contains_speech(self, audio, sample_rate_hz):
        return self.speech


class FakeStt:
    def transcribe(self, request):
        assert request.audio == b"spoken"
        return Transcript("Explain this timeline", "en")


class FakeTts:
    def synthesize(self, request):
        return SpeechAudio(request.text.encode(), "audio/wav", 24000)


class FakeAssistant:
    def __init__(self):
        self.seen_context = None

    def respond(self, transcript, context):
        self.seen_context = context
        return f"Contextual answer to: {transcript}"


def test_voice_turn_uses_the_same_live_context_as_other_modes():
    context = SharedLiveContext()
    context.append("interact", "Selected the timeline clip")
    context.append("conversation", "The clip is 12 seconds long")
    assistant = FakeAssistant()
    voice = VoiceLoop(FakeVad(), FakeStt(), FakeTts(), assistant, context)

    turn = voice.turn(b"spoken")

    assert turn.transcript == "Explain this timeline"
    assert "Selected the timeline clip" in [event["content"] for event in assistant.seen_context]
    assert turn.speech.audio.startswith(b"Contextual answer")
    sources = [event["source"] for event in context.snapshot()]
    assert sources == ["interact", "conversation", "voice", "assistant"]


def test_voice_loop_skips_stt_and_tts_when_vad_finds_no_speech():
    class NeverCalled:
        def transcribe(self, _request):
            raise AssertionError("STT must not run")

    class NeverSpeak:
        def synthesize(self, _request):
            raise AssertionError("TTS must not run")

    voice = VoiceLoop(FakeVad(False), NeverCalled(), NeverSpeak(), FakeAssistant(), SharedLiveContext())

    assert voice.turn(b"silence") is None
