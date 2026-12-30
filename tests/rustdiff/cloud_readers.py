"""Open the current Cloud ledger through archived readers on a scratch home.

PYTHONPATH=tests python -X utf8 -m unittest rustdiff.cloud_readers
"""
import io
from pathlib import Path
import sqlite3
import subprocess
import tarfile
import tempfile
import unittest

from rustdiff import advref

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "src/advanced/rust/target"
OLD = """
from codex_auto_resume.config import Paths
from codex_auto_resume_advanced.state import AdvancedState
from codex_auto_resume_advanced.registry import REGISTRY
import sys
state = AdvancedState(Paths(sys.argv[1]), registry=REGISTRY, clock=lambda: 100)
assert state.meta() == {"generation": 0, "global_hourly": 7}
assert state.arming() == {}
assert state.records_on("11111111-1111-4111-8111-111111111111") == []
state.close()
"""


def archive(tag, folder):
    blob = subprocess.check_output(["git", "archive", tag, "src/rust", "src/advanced/rust"],
                                   cwd=ROOT, creationflags=advref.NO_WINDOW)
    with tarfile.open(fileobj=io.BytesIO(blob)) as tree:
        tree.extractall(folder, filter="data")


def probe(folder, source, home, mode, client=Path(__file__).with_suffix(".rs")):
    """Compile the same small client against each tree, offline and without editing the reader."""
    manifest = folder / "Cargo.toml"
    crates = {"car-adv-store": "advanced/rust", "car-adv-policy": "advanced/rust",
              "car-config": "rust", "car-machine": "rust"}
    dependencies = [f'{name} = {{ path = "{(source / "src" / area / "crates" / name).as_posix()}" }}'
                    for name, area in crates.items()]
    manifest.write_text("\n".join([
        '[workspace]', '[package]', 'name = "cloud-reader"', 'version = "0.0.0"', 'edition = "2024"',
        '[[bin]]', 'name = "cloud-reader"', f'path = "{client.as_posix()}"',
        '[features]', 'current = []', '[profile.dev]', 'debug = "line-tables-only"', '[dependencies]',
        *dependencies, 'rusqlite = "0.43"']), encoding="utf-8")
    args = ["cargo", "run", "--offline", "-j", "8", "--quiet", "--target-dir", str(TARGET),
            "--manifest-path", str(manifest)]
    if source == ROOT:
        args += ["--features", "current"]
    done = subprocess.run([*args, "--", str(home), mode], cwd=ROOT, capture_output=True,
                          creationflags=advref.NO_WINDOW)
    if done.returncode:
        raise AssertionError(done.stderr.decode("utf-8", "replace"))


class CloudReaders(unittest.TestCase):
    def test_older_readers_keep_the_ledger(self):
        TARGET.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=TARGET) as scratch:
            folder = Path(scratch)
            home = folder / "home"
            home.mkdir()
            # Keep the client beside the archives so Cargo uses each tag's
            # workspace.package and lint settings for its own member crates.
            client = folder / "client"
            client.mkdir()
            probe(client, ROOT, home, "write")
            path = home / "config/advanced/advanced.sqlite"
            self.assertTrue(path.is_file())

            def snapshot():
                db = sqlite3.connect(path)
                try:
                    self.assertEqual(db.execute("PRAGMA user_version").fetchone(), (9,))
                    ledger = db.execute("SELECT * FROM sqliteCloud_recoveries").fetchall()
                    self.assertEqual(len(ledger), 1)
                    return list(db.iterdump()), ledger
                finally:
                    db.close()

            original = snapshot()
            result = advref.run(OLD, str(home), profile=home, tag="v0.6.26")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(snapshot(), original)
            for tag in ("v0.6.29", "v0.6.30"):
                with self.subTest(tag=tag):
                    root = folder / tag
                    archive(tag, root)
                    probe(client, root, home, "read")
                    self.assertEqual(snapshot(), original)
            probe(client, ROOT, home, "reopen")
            self.assertEqual(snapshot(), original)
