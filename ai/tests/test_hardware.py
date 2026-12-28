from neon_ai.hardware import current_hardware_snapshot


def test_hardware_snapshot_reports_valid_system_memory_and_cpu():
    snapshot = current_hardware_snapshot()

    assert snapshot.total_memory_mb > 0
    assert 0 <= snapshot.available_memory_mb <= snapshot.total_memory_mb
    assert snapshot.cpu_cores >= 1
    assert snapshot.gpu_memory_mb == 0
    assert isinstance(snapshot.on_battery, bool)
    assert isinstance(snapshot.foreground_pressure, bool)
