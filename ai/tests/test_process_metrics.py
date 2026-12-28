from neon_ai.process_metrics import measure_process


def test_linux_process_measurement_reads_current_process():
    import sys

    if not sys.platform.startswith("linux"):
        return
    import os

    usage = measure_process(type("CurrentProcess", (), {"pid": os.getpid()})())

    assert usage.process_id == os.getpid()
    assert usage.resident_memory_mb > 0
    assert usage.virtual_memory_mb >= usage.resident_memory_mb
    assert usage.cpu_time_seconds >= 0
    assert usage.sampled_at_monotonic > 0


def test_process_measurement_rejects_invalid_pid():
    import pytest

    with pytest.raises(ValueError, match="live process ID"):
        measure_process(type("InvalidProcess", (), {"pid": 0})())
