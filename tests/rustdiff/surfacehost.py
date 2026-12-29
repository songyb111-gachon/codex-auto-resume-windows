"""Tray questions over a private pipe to the car-tray test example."""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
CALLS: dict = {}


def executable() -> Path:
    """The probe: the one named, the one the rust-build job built with the release programs, else built here. rust_lanes.py
    asks before its tests start: an icon waits five seconds for its first words, and a first build takes a minute."""
    if os.environ.get("CODEX_AR_TRAY_PROBE_EXE"):
        return Path(os.environ["CODEX_AR_TRAY_PROBE_EXE"])
    workspace = ROOT / "src" / "rust"
    target = Path(os.environ.get("CARGO_TARGET_DIR") or workspace / "target").resolve()
    ready = target / "release" / "examples" / "surface_probe.exe"
    if os.environ.get("GITHUB_ACTIONS") == "true" and ready.is_file():
        return ready
    subprocess.run(["cargo", "build", "--locked", "-j", "3", "-p", "car-tray",
                    "--example", "surface_probe", "--target-dir", str(target)],
                   cwd=workspace, check=True, timeout=600, creationflags=NO_WINDOW)
    return target / "debug" / "examples" / "surface_probe.exe"


class Serve:
    """The probe as one process the run shares: `ask(name, **fields)` writes a line and reads the answer's. Ended with the run."""

    def __init__(self):
        self.process, self.lock = None, threading.Lock()

    def ask(self, name: str, **fields):
        """One question at a time: a window's own thread asks beside the test's."""
        with self.lock:
            return self._ask(name, fields)

    def _ask(self, name: str, fields: dict):
        import atexit
        CALLS[name] = CALLS.get(name, 0) + 1
        if self.process is None:
            environment = dict(os.environ, 
                               CODEX_AUTO_RESUME_CODEX_EXE=os.path.join(tempfile.gettempdir(), "car-no-codex", "codex.exe"))
            environment.pop("CODEX_AR_CORE", None)
            self.process = subprocess.Popen([str(executable())], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            env=environment, creationflags=NO_WINDOW)
            atexit.register(self.stop)
        self.process.stdin.write((json.dumps(dict(fields, call=name), ensure_ascii=True) + "\n").encode("utf-8"))
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError("the host probe ended")
        found = json.loads(line.decode("utf-8"))
        if "error" in found:
            raise RuntimeError("the host probe refused %s: %s" % (name, found["error"]))
        return found["ok"]

    def stop(self):
        process, self.process = self.process, None
        if process is not None:
            try:
                process.stdin.close()
                process.wait(timeout=20)
            except Exception:
                process.kill()


SERVE = Serve()
