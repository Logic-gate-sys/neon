"""Dependency-free process resource measurements for local model runtimes."""
from __future__ import annotations

import ctypes
import os
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol


@dataclass(frozen=True, slots=True)
class ProcessResourceUsage:
    """A point-in-time measurement of an inference process."""

    process_id: int
    resident_memory_mb: int
    virtual_memory_mb: int
    cpu_time_seconds: float
    sampled_at_monotonic: float


class ProcessLike(Protocol):
    pid: int


def measure_process(process: ProcessLike) -> ProcessResourceUsage:
    """Measure RSS, virtual memory and cumulative CPU time for a child process.

    Linux reads procfs. Windows uses GetProcessMemoryInfo and GetProcessTimes.
    The function does not launch subprocesses or require psutil.
    """
    if process.pid <= 0:
        raise ValueError("A live process ID is required.")
    if sys.platform.startswith("linux"):
        resident, virtual, cpu = _linux_process_metrics(process.pid)
    elif os.name == "nt":
        resident, virtual, cpu = _windows_process_metrics(process)
    else:
        raise RuntimeError(f"Process telemetry is not supported on {sys.platform}.")
    return ProcessResourceUsage(
        process_id=process.pid,
        resident_memory_mb=resident,
        virtual_memory_mb=virtual,
        cpu_time_seconds=cpu,
        sampled_at_monotonic=time.monotonic(),
    )


def _linux_process_metrics(pid: int) -> tuple[int, int, float]:
    root = Path(f"/proc/{pid}")
    try:
        status = (root / "status").read_text(encoding="ascii")
        stat = (root / "stat").read_text(encoding="ascii")
    except OSError as exc:
        raise RuntimeError(f"Could not read process metrics for PID {pid}.") from exc

    memory: dict[str, int] = {}
    for line in status.splitlines():
        key, separator, value = line.partition(":")
        if separator and key in {"VmRSS", "VmSize"}:
            parts = value.split()
            if len(parts) >= 2 and parts[1] == "kB":
                memory[key] = int(parts[0])
    if "VmRSS" not in memory or "VmSize" not in memory:
        raise RuntimeError(f"Process memory metrics are unavailable for PID {pid}.")

    # comm is parenthesized and may itself contain spaces or parentheses.
    close = stat.rfind(")")
    if close < 0:
        raise RuntimeError(f"Process CPU metrics are malformed for PID {pid}.")
    fields = stat[close + 2 :].split()
    try:
        user_ticks = int(fields[11])
        system_ticks = int(fields[12])
        ticks_per_second = int(os.sysconf("SC_CLK_TCK"))
    except (IndexError, ValueError, OSError) as exc:
        raise RuntimeError(f"Could not parse process CPU metrics for PID {pid}.") from exc
    if ticks_per_second <= 0:
        raise RuntimeError("The operating system returned an invalid clock tick rate.")
    return (
        memory["VmRSS"] // 1024,
        memory["VmSize"] // 1024,
        (user_ticks + system_ticks) / ticks_per_second,
    )


def _windows_process_metrics(process: ProcessLike) -> tuple[int, int, float]:
    class ProcessMemoryCountersEx(ctypes.Structure):
        _fields_ = [
            ("cb", ctypes.c_ulong),
            ("PageFaultCount", ctypes.c_ulong),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
            ("PrivateUsage", ctypes.c_size_t),
        ]

    class FileTime(ctypes.Structure):
        _fields_ = [("low", ctypes.c_ulong), ("high", ctypes.c_ulong)]

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    psapi = ctypes.WinDLL("psapi", use_last_error=True)
    handle = getattr(process, "_handle", None)
    if handle is None:
        raise RuntimeError("The Windows process handle is unavailable.")

    counters = ProcessMemoryCountersEx()
    counters.cb = ctypes.sizeof(counters)
    if not psapi.GetProcessMemoryInfo(
        ctypes.c_void_p(handle),
        ctypes.byref(counters),
        counters.cb,
    ):
        raise ctypes.WinError(ctypes.get_last_error())

    creation, exit_time, kernel_time, user_time = FileTime(), FileTime(), FileTime(), FileTime()
    if not kernel32.GetProcessTimes(
        ctypes.c_void_p(handle),
        ctypes.byref(creation),
        ctypes.byref(exit_time),
        ctypes.byref(kernel_time),
        ctypes.byref(user_time),
    ):
        raise ctypes.WinError(ctypes.get_last_error())

    def filetime_seconds(value: FileTime) -> float:
        ticks = (value.high << 32) | value.low
        return ticks / 10_000_000

    mib = 1024 * 1024
    return (
        counters.WorkingSetSize // mib,
        counters.PrivateUsage // mib,
        filetime_seconds(kernel_time) + filetime_seconds(user_time),
    )
