"""Every program a run starts, in order, with whatever those start: Windows tells a debugger of each before it does anything.

Nothing of the product is asked or changed for it, and a program that ends at once is not missed, as it would be by looking
at the list of processes. The one thing a debugger of ours is not told of is a start through another program's service (WMI,
the task scheduler). Not a test module (no `test_` prefix), so discovery does not collect it.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import subprocess
import time

DEBUG_PROCESS = 0x1
EXCEPTION, CREATE_THREAD, CREATE_PROCESS, EXIT_THREAD, EXIT_PROCESS, LOAD_DLL = 1, 2, 3, 4, 5, 6
CONTINUE, NOT_HANDLED = 0x00010002, 0x80010001
BREAKPOINTS = (0x80000003, 0x4000001F)


class _Event(ctypes.Structure):
    # The union's first field is a handle, so on 64-bit Windows it stands at offset 16.
    _fields_ = [("code", wintypes.DWORD), ("pid", wintypes.DWORD), ("tid", wintypes.DWORD),
                ("union", ctypes.c_uint64 * 20)]


def _kernel():
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.WaitForDebugEvent.argtypes = [ctypes.POINTER(_Event), wintypes.DWORD]
    kernel.ContinueDebugEvent.argtypes = [wintypes.DWORD, wintypes.DWORD, wintypes.DWORD]
    kernel.GetFinalPathNameByHandleW.argtypes = [wintypes.HANDLE, wintypes.LPWSTR, wintypes.DWORD, wintypes.DWORD]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    return kernel


def recorded(command: list, limit: float, **options) -> tuple:
    """(the code `command` ended with, the full path of each program that was started, itself first). What still runs when
    it ends goes on without us."""
    kernel = _kernel()
    options["creationflags"] = options.get("creationflags", 0) | DEBUG_PROCESS
    root = subprocess.Popen(command, **options)
    kernel.DebugSetProcessKillOnExit(False)
    starts, watched, event = [], set(), _Event()
    deadline = time.monotonic() + limit
    try:
        while time.monotonic() < deadline:
            if not kernel.WaitForDebugEvent(ctypes.byref(event), 1000):
                continue
            answer, ended = CONTINUE, False
            if event.code == CREATE_PROCESS:
                watched.add(event.pid)
                name = ctypes.create_unicode_buffer(32768)
                kernel.GetFinalPathNameByHandleW(event.union[0], name, len(name), 0)
                starts.append(name.value.removeprefix("\\\\?\\"))
                kernel.CloseHandle(event.union[0])
            elif event.code == LOAD_DLL and event.union[0]:
                kernel.CloseHandle(event.union[0])
            elif event.code == EXCEPTION and event.union[0] & 0xFFFFFFFF not in BREAKPOINTS:
                answer = NOT_HANDLED
            elif event.code == EXIT_PROCESS:
                watched.discard(event.pid)
                ended = event.pid == root.pid
            kernel.ContinueDebugEvent(event.pid, event.tid, answer)
            if ended:
                return root.wait(60), starts
        root.kill()
        raise AssertionError("a run did not end; it had started %s" % starts)
    finally:
        for pid in watched:
            kernel.DebugActiveProcessStop(pid)
