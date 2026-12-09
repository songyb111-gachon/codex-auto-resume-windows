"""build/make_release.fetch_runtime under CAR_NO_REAL_NETWORK (seat refstand, 2026-12-10).

A guarded docs run printed "downloading https://www.python.org/.../python-...-embed-amd64.zip". That line is
fetch_runtime's own; tests/test_build_tooling_audit.py's RuntimeDownloadTests make it print with urlopen replaced,
so no network was reached there. Nothing else held the real urlopen back, though: a worktree with no build/cache
and any test that reached fetch_runtime would have downloaded 10 MB despite the guard. With the guard set the real
urlopen is refused, and the line is not printed for a download that is not made.

The network is cut here too (socket.getaddrinfo raises), so a build without the guard's fix fails this test
instead of fetching.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import os
from pathlib import Path
import socket
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]


def make_release():
    spec = importlib.util.spec_from_file_location("make_release_no_network", ROOT / "build" / "make_release.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class NoRealDownloadTests(unittest.TestCase):
    def setUp(self):
        self.release = make_release()
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.cache = Path(scratch.name)
        for patcher in (mock.patch.object(self.release, "CACHE", self.cache),
                        mock.patch.object(socket, "getaddrinfo", side_effect=OSError("network cut by the test")),
                        mock.patch.dict(os.environ, {"CAR_NO_REAL_NETWORK": "1"})):
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_the_guard_refuses_the_real_download_and_prints_no_download_line(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), self.assertRaises(SystemExit) as raised:
            self.release.fetch_runtime()
        self.assertIn("CAR_NO_REAL_NETWORK", str(raised.exception))
        self.assertIn(self.release.PYTHON_ZIP, str(raised.exception))
        self.assertNotIn("downloading", out.getvalue())
        self.assertEqual(list(self.cache.iterdir()), [], "nothing is written for a download that is not made")

    def test_a_replaced_urlopen_still_serves_under_the_guard(self):
        import io as _io
        import hashlib
        payload = b"the right runtime"
        with mock.patch.object(self.release, "PYTHON_SHA256", hashlib.sha256(payload).hexdigest()), \
                mock.patch.object(self.release.urllib.request, "urlopen", side_effect=lambda *a, **k: _io.BytesIO(payload)), \
                contextlib.redirect_stdout(io.StringIO()):
            archive = self.release.fetch_runtime()
        self.assertEqual(archive.read_bytes(), payload)

    def test_a_cached_runtime_needs_no_download_under_the_guard(self):
        import hashlib
        payload = b"cached runtime"
        (self.cache / self.release.PYTHON_ZIP).write_bytes(payload)
        with mock.patch.object(self.release, "PYTHON_SHA256", hashlib.sha256(payload).hexdigest()):
            self.assertEqual(self.release.fetch_runtime(), self.cache / self.release.PYTHON_ZIP)

    def test_without_the_guard_the_real_download_is_tried(self):
        with mock.patch.dict(os.environ):
            os.environ.pop("CAR_NO_REAL_NETWORK", None)
            with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(Exception) as raised:
                self.release.fetch_runtime()
        self.assertNotIsInstance(raised.exception, SystemExit)  # the cut network's error, not the guard's refusal


if __name__ == "__main__":
    unittest.main()
