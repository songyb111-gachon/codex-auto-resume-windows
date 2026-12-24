"""The Rust twins of checks v0.6.26's own tests lost to maintainer decisions (seat gate2twin; tests/tag_amendments.json).

* VersionResourceTests - D18 made the MCP launcher car-bin's, and tests/test_reproducible.py stopped reading its version
  resource. car-bin's build.rs writes one from the manifest; this reads it back through Windows' own reader
  (FileVersionInfo, as the tag's READ_VERSION did) from cargo's build of codex-auto-resume-mcp.exe - the release build
  where there is one (make_release.RUST_BUILT), else the debug one; skipped where cargo has built neither
  (src/rust/crates/car-bin/tests/mcp_launcher_image.rs reads the same fields from the image on every cargo test).
* InterpreterStartTests - S6.2a made the window start no interpreter, and tests/test_remote_debug_off.py stopped
  reading its starts; car-legacy starts none (src/rust/crates/car-legacy/tests/no_interpreter.rs). What still starts one in
  Rust is the core's port of the reference's own starts (the plug start route, the watcher's start): each gives
  NO_REMOTE_DEBUG right after the interpreter, as the reference's do, and the sign-in value keeps the form released
  versions read, as the reference's startup.command_line does (its launcher turns the option on itself).

    PYTHONPATH="src;tests" python -m unittest test_rust_launcher_twins
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
LAUNCHER = "codex-auto-resume-mcp.exe"
READ_VERSION = r"""
$ErrorActionPreference = 'Stop'
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($env:CAR_LAUNCHER)
@{
    FileVersion      = $info.FileVersion
    ProductVersion   = $info.ProductVersion
    ProductName      = $info.ProductName
    CompanyName      = $info.CompanyName
    LegalCopyright   = $info.LegalCopyright
    FileDescription  = $info.FileDescription
    FileMajorPart    = $info.FileMajorPart
    FileMinorPart    = $info.FileMinorPart
    FileBuildPart    = $info.FileBuildPart
} | ConvertTo-Json -Compress
"""


def built_launcher() -> Path | None:
    for profile in ("release", "debug"):
        path = ROOT / "src" / "rust" / "target" / profile / LAUNCHER
        if path.is_file():
            return path
    return None


@unittest.skipUnless(built_launcher(), "cargo has not built %s in src/rust/target" % LAUNCHER)
class VersionResourceTests(unittest.TestCase):
    """What Explorer's Properties, Details tab, SmartScreen and Smart App Control show for the launcher."""

    @classmethod
    def setUpClass(cls):
        manifest = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))
        cls.version = manifest["version"]
        cls.publisher = manifest["author"]["name"]
        cls.product = manifest["interface"]["displayName"]
        cls.path = built_launcher()
        read = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", READ_VERSION],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              env=dict(os.environ, CAR_LAUNCHER=str(cls.path)), creationflags=NO_WINDOW)
        cls.read = read
        cls.found = json.loads(read.stdout) if read.returncode == 0 and read.stdout.strip() else {}

    def setUp(self):
        if not self.found:
            self.fail("the version resource could not be read: " + self.read.stderr[-2000:])

    def test_every_field_a_person_reads_comes_from_the_manifest(self):
        # The tag's assertions, on the tag's launcher name (tests/test_reproducible.py of v0.6.26).
        found = self.found
        self.assertEqual(found["FileVersion"], self.version.split("-")[0] + ".0")
        self.assertEqual(found["ProductVersion"], self.version)
        self.assertEqual(found["ProductName"], self.product)
        self.assertEqual(found["CompanyName"], self.publisher)
        self.assertIn(self.publisher, found["LegalCopyright"])
        self.assertIn("MIT", found["LegalCopyright"])

    def test_the_launcher_describes_itself(self):
        self.assertEqual(self.found["FileDescription"], "Codex Auto Resume MCP launcher")

    def test_nothing_reports_the_zero_version_that_made_this_worth_doing(self):
        self.assertNotEqual(self.found["FileVersion"], "0.0.0.0")
        self.assertTrue(self.found["CompanyName"].strip(), "no publisher is what SmartScreen shows")
        numbers = [int(part) for part in self.version.split("-")[0].split(".")]
        self.assertEqual([self.found["FileMajorPart"], self.found["FileMinorPart"], self.found["FileBuildPart"]],
                         numbers, "the fixed part Windows reads carries the same numbers")


# The core's sources that port the product's own code (car-harness is the diff harness, not the product).
RUST_SOURCES = sorted(path for path in list((ROOT / "src" / "rust" / "crates").glob("*/src/**/*.rs"))
                      + list((ROOT / "src" / "advanced" / "rust" / "crates").glob("*/src/**/*.rs"))
                      if "car-harness" not in path.parts)
INTERPRETER = re.compile(r"\.(python_launcher|watcher_python)\(\)")
FUNCTION = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)", re.MULTILINE)
# Functions that find an interpreter and start nothing (the finders and a forwarding impl), and the sign-in value.
FINDERS = {"python_launcher", "watcher_python"}
SIGN_IN = ("src/rust/crates/car-control/src/lifecycle.rs", "set_startup_enabled")


def interpreter_sites():
    """(file, function, the function's text) of every function that asks for an interpreter to start."""
    for path in RUST_SOURCES:
        text = path.read_text(encoding="utf-8")
        starts = [(found.start(), found.group(1)) for found in FUNCTION.finditer(text)]
        for found in INTERPRETER.finditer(text):
            line = text[text.rfind("\n", 0, found.start()) + 1:found.start()]
            if line.lstrip().startswith("//"):
                continue                              # a comment naming the reference's call
            before = [start for start in starts if start[0] < found.start()]
            if not before:
                continue
            begin, name = before[-1]
            after = [start for start, _ in starts if start > found.start()]
            yield path.relative_to(ROOT).as_posix(), name, text[begin:after[0] if after else len(text)]


class InterpreterStartTests(unittest.TestCase):
    def test_every_interpreter_the_core_starts_is_given_the_option_right_after_it(self):
        seen = []
        for relative, name, body in interpreter_sites():
            if name in FINDERS:
                continue
            seen.append((relative, name))
            with self.subTest(site="%s (%s)" % (relative, name)):
                if (relative, name) == SIGN_IN:
                    # The sign-in value: the form released versions read, no options (startup.command_line's `*options`).
                    self.assertRegex(body, r"command_line\([^;]*&\[\],?\s*\)")
                    self.assertNotIn("NO_REMOTE_DEBUG", body)
                    continue
                self.assertIn("car_platform::startup::NO_REMOTE_DEBUG", body)
        # The scan reaches the starts it is about, so a renamed method cannot make it pass by seeing nothing.
        self.assertEqual(sorted(seen), [("src/rust/crates/car-control/src/codexstart.rs", "start_through_route"),
                                        ("src/rust/crates/car-control/src/lifecycle.rs", "launch_watcher"),
                                        ("src/rust/crates/car-control/src/lifecycle.rs", "set_startup_enabled")])

    def test_the_option_is_spelled_the_way_python_reads_it(self):
        text = (ROOT / "src" / "rust" / "crates" / "car-platform" / "src" / "startup.rs").read_text(encoding="utf-8")
        self.assertIn('pub const NO_REMOTE_DEBUG: [&str; 2] = ["-X", "disable-remote-debug"];', text)

    def test_the_option_goes_right_after_the_interpreter(self):
        """startup::command_line puts `options` after the launcher and before the script; the watcher's start pushes
        the interpreter, then the option, then the entry."""
        text = (ROOT / "src" / "rust" / "crates" / "car-platform" / "src" / "startup.rs").read_text(encoding="utf-8")
        line = text[text.index("pub fn command_line("):text.index("pub fn protocol_command_line(")]
        self.assertLess(line.index("vec![launcher.to_string()]"), line.index("argv.extend(options"))
        self.assertLess(line.index("argv.extend(options"), line.index("argv.push(resolved_path(entry_script))"))
        launch = dict((name, body) for _, name, body in interpreter_sites())["launch_watcher"]
        order = [launch.index(word) for word in ("vec![interpreter.to_string_lossy().into_owned()]",
                                                "car_platform::startup::NO_REMOTE_DEBUG",
                                                "arguments.push(entry.to_string_lossy().into_owned())")]
        self.assertEqual(order, sorted(order))


if __name__ == "__main__":
    unittest.main()
