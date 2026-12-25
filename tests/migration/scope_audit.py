"""Compare explicit repository reads in reviewed, headless source checks."""
from __future__ import annotations

import argparse
import ast
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import source_layout_move as layout


CASES = {
    "tests/test_srcscan.py": "ListingTests",
    "tests/test_layers.py": ("LayerTests", "CycleTests", "LazyImportTests"),
    "tests/test_sizes.py": "SizeTests",
    "tests/test_names.py": ("ImportTests", "NameTests"),
    "tests/test_ports.py": ("SeamTests", "NoComputedNameTests"),
    "tests/test_stack.py": ("PlacementTests", "CrateGraphTests"),
    "tests/test_guiscan.py": "ManifestTests",
    "tests/test_privacy_claims.py": "CodePropertyTests",
    "tests/test_privacy_bare_hosts.py": "BareHostTests",
    "tests/test_no_encoded_powershell.py": "NoEncodedPowerShellTests",
    "tests/test_no_console_windows.py": "StdlibTests.test_no_shipped_file_imports_a_module_that_starts_programs",
    "tests/test_chosen_runtime.py": "StandardEditionTests",
    "tests/test_edition.py": "SpellingTests.test_no_other_tree_the_standard_build_copies_names_it_or_carries_the_sentinel",
    "tests/test_gui_v0623_days.py": "TrayGateTests.test_one_place_asks_for_it_and_no_picture_generator_is_it",
    "tests/test_python315_lazy.py": "NothingRegistersAcrossModulesTests",
    "tests/test_python315_ready.py": "RemovedApiTests",
    "tests/test_pinned_stills.py": "NoTitleBarTests.test_the_kept_title_bars_are_gone_and_nothing_reads_them",
    "tests/test_repo_hygiene.py": "NamedTestFileTests",
    "tests/test_reported_counts.py": "KeptApartTests.test_nothing_shipped_names_the_counts_as_an_address",
    "tests/test_surface_properties.py": ("NoBrowserTests", "NoGuiAutomationTests", "JournalIsWriteOnlyTests"),
    "tests/test_settings_size.py": "BoundTests.test_the_window_reads_under_the_same_bound",
    "tests/test_tooling_round2.py": "MaintainerToolConsoleTests.test_no_build_tool_or_script_starts_a_console_child_plainly",
    "tests/test_typeface.py": "PersianFaceTests.test_no_font_file_is_bundled_or_shipped",
    "tests/test_unread_keys_removed.py": "UnreadKeysTests",
    "advanced/tests/test_advanced_hook_decl.py": "NoBypassTests",
}
# These development files temporarily lived in a directory read as shipped
# source. Both sides omit them when proving the product's input selection.
MIGRATION_FILES = {"scripts/move_sources.py", "scripts/migration_gate.py", "scripts/test_move_sources.py"}
AUDIT_ADDITIONS = {"tests/source_tree.py", "tests/migration/build_layout.py", "tests/migration/frozen_gate.py",
                   "tests/migration/scope_audit.py", "tests/migration/source_layout_move.py",
                   "tests/migration/test_move_sources.py"}
PYTHON_SELECTORS = {"glob", "rglob", "walk", "scandir", "listdir", "iterdir", "copytree"}


def canonical(name, inverse):
    # A fixed revision already has its own namespace. HEAD follows the view
    # being measured, including the layout of the checkout after a move.
    revision, colon, path = name.partition(":")
    if colon and revision != "HEAD":
        return name
    location = path if colon else name
    return (revision + colon if colon else "") + layout.old_path(inverse.get(location, location))


def run_case(root, path, home):
    env = layout.local_env(home)
    env.update(PYTHONPATH="", CODEX_AR_TREE="dev")
    if path.startswith("advanced/"):
        env["CODEX_AR_EDITION"] = "advanced"
    result = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--worker", path, str(root)],
                            cwd=root, env=env, capture_output=True, encoding="utf-8", errors="replace",
                            timeout=600, creationflags=layout.NO_WINDOW)
    if result.returncode:
        raise ValueError(path + " audit error: " + result.stderr + result.stdout)
    return json.loads(result.stdout.splitlines()[-1])


def compare(before, after, work, inverse=None, cases=CASES, jobs=2):
    """Run at most one test process per checkout. Return per-case evidence."""
    inverse = {} if inverse is None else inverse
    evidence = {}
    with tempfile.TemporaryDirectory(prefix="scope-reads-", dir=work) as home:
        homes = [Path(home) / name for name in ("before", "after")]
        for folder in homes:
            folder.mkdir()
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            for path in cases:
                left = pool.submit(run_case, before, path, homes[0])
                right = pool.submit(run_case, after, path, homes[1])
                try:
                    old, new = left.result(), right.result()
                except (ValueError, subprocess.TimeoutExpired) as exc:
                    evidence[path] = {"error": str(exc)}
                    print(path, str(exc), flush=True)
                    continue
                old_files = set(old["files"]) - MIGRATION_FILES
                new_files = {canonical(name, inverse) for name in new["files"]} - MIGRATION_FILES
                # Some repository-wide scans also check the new audit code.
                # Record it separately from relocation differences among
                # files already present in the baseline.
                new_audit_sources = (new_files - old_files) & AUDIT_ADDITIONS
                new_files -= new_audit_sources
                old_listed = set(old["listed"]) - MIGRATION_FILES
                new_listed = {canonical(name, inverse) for name in new["listed"]} - MIGRATION_FILES
                evidence[path] = {"reads": len(old_files), "sha256": layout.read_digest(sorted(old_files)),
                                  "added": sorted(new_files - old_files), "removed": sorted(old_files - new_files),
                                  "new_audit_sources": sorted(new_audit_sources),
                                  "before_failures": old["failures"], "after_failures": new["failures"],
                                  "before_cases": old["tests"], "after_cases": new["tests"],
                                  "before_skips": old["skipped"], "after_skips": new["skipped"],
                                  "before_pathspecs": old.get("pathspecs", []),
                                  "after_pathspecs": new.get("pathspecs", []),
                                  "after_sites": new["sites"],
                                  "listing_added": sorted(new_listed - old_listed),
                                  "listing_removed": sorted(old_listed - new_listed)}
                print(path, len(old_files), len(new_files), "added", len(new_files - old_files),
                      "removed", len(old_files - new_files), "failures", new["failures"], flush=True)
    return evidence


def inventory(root):
    """Account for enumeration sites even when their entry points cannot safely run here."""
    selectors = {}
    for name in layout.names(root):
        if name.startswith("tests/migration/"):
            continue
        if not name.startswith(("tests/", "scripts/", "build/", "src/", "advanced/", ".github/workflows/")):
            continue
        path = root / name
        if not path.is_file() or path.suffix not in (".py", ".ps1", ".sh", ".yml", ".yaml"):
            continue
        source = path.read_text(encoding="utf-8-sig")
        sites = set()
        if name.endswith(".py"):
            try:
                calls = ast.walk(ast.parse(source, filename=name))
            except SyntaxError as exc:
                sites.add((exc.lineno or 0, "unparsed Python source"))
            else:
                sites.update((node.lineno, node.func.attr) for node in calls
                             if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute)
                             and node.func.attr in PYTHON_SELECTORS)
        keys = ("ls-files", "Get-ChildItem", "paths:", "paths-ignore:")
        sites.update((index, term) for index, line in enumerate(source.splitlines(), 1)
                     for term in keys if term in line and not line.lstrip().startswith("#"))
        if sites:
            selectors[name] = sorted(sites)
    return selectors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=CASES)
    parser.add_argument("root", type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--case", choices=CASES, action="append", help="limit the comparison to these files")
    parser.add_argument("--jobs", type=int, choices=(1, 2), default=2)
    parser.add_argument("--inventory", action="store_true")
    args = parser.parse_args()
    root = args.root.resolve()
    if args.inventory:
        evidence = json.dumps(inventory(root), indent=2) + "\n"
        if args.output:
            args.output.write_text(evidence, encoding="utf-8")
        else:
            print(evidence, end="")
        return
    if args.worker:
        cases = CASES[args.worker]
        selected = (cases,) if isinstance(cases, str) else cases
        layout.READ_CASES[args.worker] = tuple(Path(args.worker).stem + "." + item for item in selected)
        layout.audit_case(root, args.worker)
        return
    if not args.before or not args.output:
        parser.error("comparison needs --before and --output")
    evidence = compare(args.before.resolve(), root, args.output.resolve().parent, cases=args.case or CASES, jobs=args.jobs)
    args.output.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    if any("error" in item or item["added"] or item["removed"] or item["before_cases"] != item["after_cases"]
           or item["before_skips"] != item["after_skips"] for item in evidence.values()):
        raise SystemExit("source read sets differ")


if __name__ == "__main__":
    main()
