"""The native edition boundary.

Partial-method declaration, erasure and call syntax belonged to csc. Cargo
links the edition through WindowPlug. Both crates' tests/program.rs read the
actual PE resources, subsystem and the edition-only command strings. The
release rebuild compares the complete standard file with and without the
edition tree, and the advanced one across two independent builds.
"""
import dataclasses
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/build"))
import edition_audit as audit  # noqa: E402
import rust_edition_audit as native  # noqa: E402
import rust_release  # noqa: E402


class PointTests(unittest.TestCase):
    def test_the_standard_window_declares_the_points_and_gives_none_a_body(self):
        common = ROOT / "src/rust/crates/car-window"
        plug = (common / "src/plug.rs").read_text(encoding="utf-8")
        self.assertIn("impl WindowPlug for NoPlug {}", plug)
        self.assertNotIn("car-adv", (common / "Cargo.toml").read_text(encoding="utf-8"))
        interface = plug.split("pub trait WindowPlug", 1)[1].split("pub struct NoPlug", 1)[0]
        methods = re.findall(r"\bfn (\w+)\(", interface)
        self.assertCountEqual(methods, """
            page_state held_tabs adopt_listing pages take_target adopt_catalog catalog opens
            kept_catalog keep_catalog forget_catalog diagnostics_cards take_read split_page tab_text
            shared_flag closing hold_reopen built snapshot usage_asked overview_cards hero usage_note
            list_ext timeline_line argument reopen_arguments replacement_state restore_view render_state
        """.split())
        overlay = (ROOT / "src/advanced/rust/crates/car-adv-window/src/lib.rs").read_text(encoding="utf-8")
        body = overlay.split("impl WindowPlug for Advanced {", 1)[1].split("\n}", 1)[0]
        self.assertCountEqual(re.findall(r"\bfn (\w+)\(", body), [m for m in methods if m != "built"])

    def test_each_entry_selects_one_edition(self):
        for path, plug in [("src/rust/crates/car-window", "car_window::plug::NoPlug"),
                           ("src/advanced/rust/crates/car-adv-window", "car_adv_window::Advanced::default()")]:
            main = (ROOT / path / "src/main.rs").read_text(encoding="utf-8")
            self.assertEqual(main.count("car_window::app::run("), 1)
            self.assertIn("car_window::app::run(&args, &" + plug + ")", main)
            self.assertIn('#![windows_subsystem = "windows"]', main)


class WindowTests(unittest.TestCase):
    def test_the_standard_window_is_the_file_it_would_be_without_the_points(self):
        script = (ROOT / "src/advanced/rust/tools/check_rebuild.sh").read_text(encoding="utf-8")
        standard = next(line for line in script.splitlines() if line.startswith('compare "$work/with/${prefix}rust"'))
        self.assertIn('"$work/without/${prefix}rust"', standard)
        self.assertIn("CodexAutoResumeSettings.exe", standard.split())
        self.assertNotIn("CodexAutoResumeSettingsAdvanced.exe", standard.split())
        self.assertIn('compare "$work/with/${prefix}advanced/rust" "$second" codex-auto-resume-hook.exe '
                      'CodexAutoResumeSettingsAdvanced.exe', script)
        for workspace in ["src/rust", "src/advanced/rust"]:
            flags = (ROOT / workspace / ".cargo/config.toml").read_text(encoding="utf-8")
            self.assertIn('"link-arg=/Brepro"', flags)
            self.assertIn('"link-arg=/PDBALTPATH:%_PDB%"', flags)

    def test_the_audit_reads_the_two_windows_the_same_way(self):
        names, literals = native.rust_declared('pub struct EditionProbe; const LINE: &str = "the advanced window was built";')
        self.assertIn("EditionProbe", names)
        self.assertIn("the advanced window was built", literals)
        tree = dataclasses.replace(audit.Inventory.build({}, ()), window={"EditionProbe"}, literals=literals)
        files = dict.fromkeys(native.RUST_EXECUTABLES, b"MZ standard")
        # No standard crate in this fixture has declared the planted literal.
        class Core:
            @staticmethod
            def rust_all(_literals):
                return set()

        self.assertEqual(native.check_executables(files, tree, Core())[0], [])
        for encoding in ("utf-8", "utf-16le"):
            files[rust_release.WINDOW] = "EditionProbe\0the advanced window was built\0".encode(encoding)
            found, _ = native.check_executables(files, tree, Core())
            self.assertTrue(any("EditionProbe" in f for f in found), found)
            self.assertTrue(any("the advanced window was built" in f for f in found), found)


if __name__ == "__main__":
    unittest.main()
