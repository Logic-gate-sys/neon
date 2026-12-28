"""Portable, dependency-free system resource snapshot for model admission."""
from __future__ import annotations

import ctypes
import os
import sys
from pathlib import Path

from .model_routing import HardwareSnapshot


_MIB = 1024 * 1024


def current_hardware_snapshot() -> HardwareSnapshot:
    """Read system RAM and CPU availability without installing telemetry agents.

    GPU memory remains zero until a platform-specific GPU probe is implemented;
    callers should therefore keep GPU admission disabled by default.
    """
    if os.name == "nt":
        total_memory, available_memory = _windows_memory()
        on_battery = _windows_on_battery()
    else:
        total_memory, available_memory = _sysconf_memory()
        on_battery = _linux_on_battery() if sys.platform.startswith("linux") else False

    cpu_cores = os.cpu_count() or 1
    foreground_pressure = available_memory < int(total_memory * 0.15)
    return HardwareSnapshot(
        total_memory_mb=total_memory,
        available_memory_mb=available_memory,
        cpu_cores=cpu_cores,
        gpu_memory_mb=0,
        on_battery=on_battery,
        foreground_pressure=foreground_pressure,
    )


def _sysconf_memory() -> tuple[int, int]:
    try:
        page_size = int(os.sysconf("SC_PAGE_SIZE"))
        total_pages = int(os.sysconf("SC_PHYS_PAGES"))
        available_pages = int(os.sysconf("SC_AVPHYS_PAGES"))
    except (AttributeError, OSError, ValueError) as exc:
        raise RuntimeError("Could not read system memory information.") from exc
    if page_size <= 0 or total_pages <= 0 or available_pages < 0:
        raise RuntimeError("Operating system returned invalid memory information.")
    return (total_pages * page_size // _MIB, available_pages * page_size // _MIB)


def _windows_memory() -> tuple[int, int]:
    class MemoryStatus(ctypes.Structure):
        _fields_ = [
            ("dwLength", ctypes.c_ulong),
            ("dwMemoryLoad", ctypes.c_ulong),
            ("ullTotalPhys", ctypes.c_ulonglong),
            ("ullAvailPhys", ctypes.c_ulonglong),
            ("ullTotalPageFile", ctypes.c_ulonglong),
            ("ullAvailPageFile", ctypes.c_ulonglong),
            ("ullTotalVirtual", ctypes.c_ulonglong),
            ("ullAvailVirtual", ctypes.c_ulonglong),
            ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
        ]

    status = MemoryStatus()
    status.dwLength = ctypes.sizeof(MemoryStatus)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
        raise RuntimeError("Windows could not report system memory information.")
    return (status.ullTotalPhys // _MIB, status.ullAvailPhys // _MIB)


def _windows_on_battery() -> bool:
    class PowerStatus(ctypes.Structure):
        _fields_ = [
            ("ACLineStatus", ctypes.c_ubyte),
            ("BatteryFlag", ctypes.c_ubyte),
            ("BatteryLifePercent", ctypes.c_ubyte),
            ("SystemStatusFlag", ctypes.c_ubyte),
            ("BatteryLifeTime", ctypes.c_ulong),
            ("BatteryFullLifeTime", ctypes.c_ulong),
        ]

    status = PowerStatus()
    if not ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(status)):
        return False
    return status.ACLineStatus == 0


def _linux_on_battery() -> bool:
    power_supplies = Path("/sys/class/power_supply")
    try:
        for status_file in power_supplies.glob("BAT*/status"):
            if status_file.read_text(encoding="utf-8").strip().lower() == "discharging":
                return True
    except OSError:
        return False
    return False
