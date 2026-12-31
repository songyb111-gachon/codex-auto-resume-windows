"""cargo-vet says who has read the code of our dependencies (blocking from v0.6.29).

Each of the two Rust workspaces keeps a supply-chain/ folder: the audits imported from organisations that publish theirs
(imports.lock), and an exemption, at its exact version, for each crate nobody has read (config.toml). The verdict itself is
`cargo vet --locked` in rust.yml's `rust` job; these tests hold what it cannot say about itself:

* WorkflowTests - rust.yml pins one version, installs it with --locked, and runs the check in both workspaces, blocking.
* StoreTests - every exemption names a crate and version its workspace's Cargo.lock holds, no audit is our own, every import
  is a source cargo-vet's registry names and one that covers a crate we use, the files have the
  LF cargo-vet insists on, and both workspaces keep the same rules.
"""
from __future__ import annotations

from pathlib import Path
import re
import tomllib
import unittest

ROOT = Path(__file__).resolve().parent.parent
WORKSPACES = ("src/rust", "src/advanced/rust")
VERSION = "0.10.5"
# The published audits we import, at the addresses cargo-vet's own registry.toml gives.
SOURCES = {
    "bytecode-alliance": "https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/supply-chain/audits.toml",
    "google": "https://raw.githubusercontent.com/google/supply-chain/main/audits.toml",
    "mozilla": "https://raw.githubusercontent.com/mozilla/supply-chain/main/audits.toml",
    "zcash": "https://raw.githubusercontent.com/zcash/rust-ecosystem/main/supply-chain/audits.toml",
}


def _toml(path: Path) -> dict:
    return tomllib.loads(path.read_text(encoding="utf-8"))


def _locked(workspace: str) -> set[tuple[str, str]]:
    """Every crate of a workspace's lock that comes from a registry, with its version."""
    return {(package["name"], package["version"])
            for package in _toml(ROOT / workspace / "Cargo.lock")["package"] if "source" in package}


def _exempted(config: dict) -> list[tuple[str, str]]:
    return [(name, entry["version"]) for name, entries in config.get("exemptions", {}).items() for entry in entries]


def _step(job: str, name: str) -> str:
    found = re.search(r"(?m)^      - name: %s\n((?:        [^\n]*\n)+)" % re.escape(name), job)
    if not found:
        raise AssertionError("rust.yml's rust job has no step %r" % name)
    return found.group(1)


class WorkflowTests(unittest.TestCase):
    def setUp(self):
        self.source = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
        self.job = re.search(r"(?m)^  rust:\n((?:(?:    [^\n]*)?\n)+)", self.source).group(1)

    def test_one_version_is_pinned_and_installed_with_its_own_lock(self):
        self.assertEqual(re.findall(r'(?m)^  CARGO_VET_VERSION: "([^"]+)"$', self.source), [VERSION])
        install = _step(self.job, "Install cargo-vet")
        self.assertIn('cargo install --locked cargo-vet --version "$CARGO_VET_VERSION"', install)
        self.assertIn("${{ env.CARGO_VET_VERSION }}", _step(self.job, "Restore cargo-vet"),
                      "a raised version must not find the old program in the cache")

    def test_the_check_runs_in_both_workspaces_and_blocks(self):
        self.assertIn("        workspace: [%s]\n" % ", ".join(WORKSPACES), self.job)
        self.assertIn("        working-directory: ${{ matrix.workspace }}\n", self.job)
        check = _step(self.job, "cargo vet")
        self.assertRegex(check, r"(?m)^        run: cargo vet --locked$")
        self.assertNotRegex(check, r"(?m)^        working-directory:")
        # In both workspaces, and where an earlier check failed too.
        self.assertEqual(re.findall(r"(?m)^        if: (.+)$", check),
                         ["${{ !cancelled() && steps.flags.outcome == 'success' }}"])
        self.assertNotIn("continue-on-error", self.job)


class StoreTests(unittest.TestCase):
    def test_every_exemption_is_a_crate_the_lock_holds_at_that_version(self):
        for workspace in WORKSPACES:
            with self.subTest(workspace):
                exempted = _exempted(_toml(ROOT / workspace / "supply-chain" / "config.toml"))
                self.assertEqual(sorted(set(exempted) - _locked(workspace)), [],
                                 "the lock has moved on: run `cargo vet` in %s/ and commit supply-chain/" % workspace)
                self.assertEqual(len(exempted), len(set(exempted)))

    def test_the_store_is_checked_out_with_lf(self):
        """cargo-vet refuses its own files with CRLF ("not correctly formatted"), and .gitattributes gives CRLF by default."""
        for workspace in WORKSPACES:
            for file in sorted((ROOT / workspace / "supply-chain").iterdir()):
                with self.subTest(file=file.name, workspace=workspace):
                    self.assertNotIn(b"\r", file.read_bytes())

    def test_no_audit_is_our_own(self):
        """We have read none of these crates. A person who has may change this test in the commit that says so."""
        for workspace in WORKSPACES:
            with self.subTest(workspace):
                audits = _toml(ROOT / workspace / "supply-chain" / "audits.toml")
                self.assertEqual({name: value for name, value in audits.items() if value}, {})

    def test_every_import_is_a_known_source_that_covers_a_crate_we_use(self):
        for workspace in WORKSPACES:
            with self.subTest(workspace):
                store = ROOT / workspace / "supply-chain"
                imports = _toml(store / "config.toml")["imports"]
                self.assertTrue(imports)
                names = {name for name, _ in _locked(workspace)}
                held = _toml(store / "imports.lock")["audits"]
                for source, entry in imports.items():
                    self.assertEqual(entry, {"url": SOURCES.get(source)}, source)
                    covered = {name for kind in ("audits", "wildcard-audits", "trusted")
                               for name in held[source].get(kind, {})}
                    self.assertTrue(covered & names, "%s covers no crate we use" % source)

    def test_no_rule_is_relaxed_and_both_workspaces_keep_the_same(self):
        configs = [_toml(ROOT / workspace / "supply-chain" / "config.toml") for workspace in WORKSPACES]
        for config in configs:
            self.assertNotIn("policy", config)
            self.assertNotIn("default-criteria", config)
        self.assertEqual(configs[0]["imports"], configs[1]["imports"])


if __name__ == "__main__":
    unittest.main()
