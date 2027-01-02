"""Standards for the Rust release and for an existing installation with missing files."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import languages

ROOT = Path(__file__).resolve().parents[1]
BUILD = str(ROOT / "scripts" / "build")
if BUILD not in sys.path:
    sys.path.insert(0, BUILD)

import make_release  # noqa: E402
import rust_release  # noqa: E402


class ReleaseTests(unittest.TestCase):
    def test_the_staged_baseline_must_validate_in_both_editions(self):
        collect = rust_release.collect_tree

        def damage(stage, *args, **kwargs):
            collect(stage, *args, **kwargs)
            baseline = stage / "payload/app" / make_release.REQUIRED_APP_FILES[0]
            if baseline.exists():
                baseline.write_bytes(b"{}")

        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition), tempfile.TemporaryDirectory() as folder:
                with patch.object(rust_release, "collect_tree", damage):
                    with self.assertRaisesRegex(SystemExit, "bundled compatibility data"):
                        rust_release.collect_app(Path(folder), edition, rust_release.version())

    def test_a_well_formed_citation_must_support_the_version_and_capability(self):
        collect = rust_release.collect_tree

        def miscite(stage, *args, **kwargs):
            collect(stage, *args, **kwargs)
            path = stage / "payload/app" / make_release.REQUIRED_APP_FILES[0]
            if path.is_file():
                value = json.loads(path.read_bytes())
                claim = value["engines"][0]["capabilities"]["engine_present"]
                self.assertEqual(claim["state"], "VERIFIED")
                claim["evidence"] = ["docs/evidence/compat/missing.json"]
                path.write_text(json.dumps(value), encoding="utf-8")

        with tempfile.TemporaryDirectory() as folder, patch.object(rust_release, "collect_tree", miscite):
            with self.assertRaisesRegex(SystemExit, "compatibility evidence"):
                rust_release.collect_app(Path(folder), "standard", rust_release.version())

    def test_a_recording_must_be_from_the_version_being_claimed(self):
        source = ROOT / make_release.REQUIRED_APP_FILES[0]
        rust_release.check_evidence(source)
        value = json.loads(source.read_bytes())
        first, other = value["engines"][:2]
        claim = first["capabilities"]["engine_present"]
        claim["evidence"] = other["capabilities"]["engine_present"]["evidence"]
        with tempfile.TemporaryDirectory() as folder:
            damaged = Path(folder) / source.name
            damaged.write_text(json.dumps(value), encoding="utf-8")
            with self.assertRaisesRegex(SystemExit, "invalid compatibility evidence"):
                rust_release.check_evidence(damaged)

    def test_release_checks_the_rust_entries_after_the_bootstrap_entries(self):
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        code = re.sub(r"(?m)^\s*#.*$", "", workflow)
        entries = re.search(r"foreach \(\$required in @\((.*?)\)\)\s*\{", code, re.S)
        self.assertIsNotNone(entries)
        required = set(re.findall("'([^']+)'", entries.group(1)))
        rust = {*rust_release.EDITION_BINARIES.values(), *rust_release.LINK_BINARIES.values(),
                *rust_release.LEGACY_BINARIES.values(), rust_release.MARKER, rust_release.SETUP,
                "payload/app/bin/CodexAutoResume.exe"}
        self.assertFalse(rust - required, rust - required)
        for path in rust_release.ADVANCED_BINARIES.values():
            self.assertIn("'" + path + "'", code)


def isolated(script, folder):
    """Only selected definitions, operating on inert files. Never run the bootstrap itself."""
    exe = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    return subprocess.run([str(exe), "-NoProfile", "-NonInteractive", "-Command", script], check=True,
                          stdout=subprocess.PIPE, cwd=folder, creationflags=subprocess.CREATE_NO_WINDOW,
                          timeout=30).stdout.decode("ascii").splitlines()


class UpdateTests(unittest.TestCase):
    def test_a_damaged_installation_does_not_become_an_absent_one(self):
        bootstrap = (ROOT / "scripts/bootstrap.ps1").read_text(encoding="utf-8")
        script = re.search(r"(?ms)^function Get-InstalledVersion .*?^}", bootstrap).group() + r"""
$ErrorActionPreference = 'Stop'
foreach ($home_ in 'fresh','no-shim','no-core','unreadable','missing') {
    $word = Get-InstalledVersion -Home_ (Join-Path $PWD $home_)
    if ($word) { $word } else { 'absent' }
}
"""
        with tempfile.TemporaryDirectory() as folder:
            for case in ("no-shim", "no-core", "unreadable", "missing"):
                app = Path(folder) / case / "app"
                (app / "bin").mkdir(parents=True)
                (app / ".codex-plugin").mkdir()
                if case != "no-core":
                    (app / "bin/codex-auto-resume.exe").write_bytes(b"stub")
                if case != "missing":
                    text = "{" if case == "unreadable" else '{"version":"0.6.29-beta.4"}'
                    (app / ".codex-plugin/plugin.json").write_text(text, encoding="ascii")
            self.assertEqual(isolated(script, folder),
                             ["absent", "0.6.29-beta.4", "0.6.29-beta.4", "unreadable", "unreadable"])


def document_languages():
    """Document suffix and whether its text is Korean, including generated ko."""
    yield ".md", languages.generated_ko_branch()
    if languages.both_languages():
        yield ".ko.md", True


class ClaimsTests(unittest.TestCase):
    def test_limits_precede_setup_in_both_readmes(self):
        for suffix, korean in document_languages():
            words = (("불러온", "실제 사용량 한도에서는", "테스트로만") if korean else
                     ("loaded", "after real usage limits", "only in tests"))
            opening = (ROOT / ("README" + suffix)).read_text(encoding="utf-8").split("| --- | --- |", 1)[0]
            for word in words:
                self.assertIn(word, opening)

    def test_published_claims_name_the_archive_actually_checked(self):
        for suffix, _ in document_languages():
            rows = (ROOT / "docs" / ("FEATURE_MATRIX" + suffix)).read_text(encoding="utf-8").splitlines()
            for row in rows:
                if "| PUBLISHED |" in row and ("attestation-verified-" in row or "reproducible-build-" in row):
                    self.assertIn("v0.6.0", row.split("|")[1])

    def test_security_summary_names_the_other_requests_and_leaves_prompts_to_the_client(self):
        for suffix, korean in document_languages():
            if korean:
                download, prompt, pause = "가져오는 것뿐이며", "확인 창 없이", "일시 정지는 묻지 않고"
            else:
                download, prompt, pause = "The only download the", "without a prompt", "Pausing runs without a prompt"
            for name, claim in [("GUIDE", download), ("SECURITY", prompt), ("FEATURE_MATRIX", pause)]:
                lines = (ROOT / "docs" / (name + suffix)).read_text(encoding="utf-8").splitlines()
                self.assertEqual([line[:100] for line in lines if claim in line], [])



class CompatibilityTests(unittest.TestCase):
    def test_the_shipped_panel_names_the_gate_when_it_differs(self):
        from rustdiff import panelscript
        import test_mcpui_compat as card
        run = subprocess.run
        data = card.with_compat(card.summary(overall="verified", acting="incompatible"))
        with patch.object(card.mcpui, "_SCRIPT", panelscript.read(panelscript.SHIPPED)), \
                patch.object(subprocess, "run", lambda *a, **kw: run(*a, creationflags=subprocess.CREATE_NO_WINDOW, **kw)):
            seen = card.page(data)
            gate = card.run_page(card.LOOK + card.say(
                "compatCard().all(function(n) { return n.classList.contains('compat-acting'); })[0].textContent"
            ), data=data)
        self.assertIn(card.ENGLISH["panel.compat_acting_differs"], gate)
        self.assertIn(card.ENGLISH["compat.state.INCOMPATIBLE"], gate)
        self.assertEqual(seen["chip"], card.ENGLISH["compat.state.VERIFIED"])
        self.assertIn(card.ENGLISH["compat.state.INCOMPATIBLE"], seen["meta"])


class InstructionsTests(unittest.TestCase):
    def test_the_plugin_instructions_keep_the_limits_on_setup_and_reporting(self):
        skill = (ROOT / "skills/codex-auto-resume/SKILL.md").read_text(encoding="utf-8")
        prose = " ".join(skill.split())
        for rule in (
            "by its absolute path",
            r"check that `<plugin root>\.codex-plugin\plugin.json` exists and names `codex-auto-resume`",
            "If the user declines one, do not run the matching command below instead.",
            'Never offer it as a way to "force" a resume.',
            "say plainly that it does not exist by design and do not look for a way around it.",
            "Report what the command actually printed.",
            "Never state a digest yourself.",
            '"Removed completely" is only true after all four.',
        ):
            self.assertIn(rule, prose)


class ContrastTests(unittest.TestCase):
    def test_the_rust_colour_tables_meet_the_text_and_focus_thresholds(self):
        def luminance(rgb):
            channels = (int(rgb[i:i + 2], 16) / 255 for i in (1, 3, 5))
            linear = (c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in channels)
            return sum(c * weight for c, weight in zip(linear, (.2126, .7152, .0722)))

        tables = (ROOT / "src/rust/crates/car-brand/src/tables_gen.rs").read_text(encoding="utf-8")
        for design in ("", "CLASSIC_", "PLAIN_"):
            for light in ("LIGHT", "DARK"):
                name = design + light
                table = next(line for line in tables.splitlines() if line.startswith("pub static " + name + ":"))
                colours = dict(re.findall(r'\("(\w+)", D::S\("(#[A-Fa-f0-9]{6})"\)\)', table))
                for ground in ("canvas", "surface", "raised", "inset"):
                    for ink, minimum in [("ink", 7), ("muted", 4.5), ("accent", 4.5), ("focus", 3)]:
                        with self.subTest(table=name, ink=ink, ground=ground):
                            lo, hi = sorted(luminance(colours[k]) for k in (ink, ground))
                            self.assertGreaterEqual((hi + .05) / (lo + .05), minimum)
