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
    "advanced/tests/test_advanced_page_find.py":
        "PageTests.test_the_list_is_on_history_s_card_on_a_ground_and_no_plain_panel_holds_it",
    "advanced/tests/test_advanced_autoswitch_security.py":
        "TheCardOffTouchesNothingOfCodex.test_the_card_off_with_no_store_word_still_offers_delete",
    "advanced/tests/test_advanced_rule_copies.py": "AnchorTimeEncoding",
    "advanced/tests/test_advanced_steer_send.py": "StructureTests",
    "advanced/tests/test_advanced_compact_continue.py": "NoSlashTextTests",
    "tests/test_rtl_values_kept.py": "SourceTests",
    "tests/test_document_characters.py": "DocumentCharacterTests",
    "tests/test_hook_launcher.py": "SourceTests.test_the_c_sharp_launcher_is_gone_and_the_standard_workspace_has_none",
    "tests/test_source.py": "StaticQueryTests",
    "tests/test_smoke_archive.py": "ContractTests.test_the_product_never_remaps_the_registry",
    "tests/test_compat_surfaces.py": "ReleaseTests",
    "tests/test_release_list_bound.py": "BoundTests",
    "tests/test_remote_debug_off.py": "StaticTests",
    "tests/test_structural_invariants.py": "OneSenderTests.test_nothing_injects_items_into_a_conversation",
    "tests/test_private_release.py":
        "TheProductNamesThePublicRepositoryWhereverItWasBuiltTests.test_no_rust_source_reads_the_repository_a_run_is_in",
    "advanced/tests/test_advanced_package.py": (
        "NeutralTests.test_nothing_in_the_package_sends",
        "NeutralTests.test_only_the_report_s_github_module_names_gh",
        "ShippedFileTests",
    ),
    "tests/test_fastcheck_parts.py": "FastCheckPartsTests.test_the_jobs_together_run_every_step_once",
    "tests/test_repeat_coverage.py": "CoverageTests.test_everything_that_repeats_has_an_answer_and_every_answer_is_for_something",
    "tests/test_rust_deep_threads.py": "DeepThreadsTests.test_every_thread_that_can_hold_a_document_is_deep",
    "tests/test_rust_vet.py": "StoreTests.test_the_store_is_checked_out_with_lf",
    "tests/test_rust_windows_languages.py": "WindowsLanguagesTests.test_no_language_choice_is_handed_an_empty_list",
    "tests/test_reproducible.py": "BuildScriptTests",
}
# These development files temporarily lived in a directory read as shipped
# source. Both sides omit them when proving the product's input selection.
MIGRATION_FILES = {"scripts/move_sources.py", "scripts/migration_gate.py", "scripts/test_move_sources.py"}
AUDIT_ADDITIONS = {"tests/source_tree.py", "tests/migration/build_layout.py", "tests/migration/frozen_gate.py",
                   "tests/migration/scope_audit.py", "tests/migration/source_layout_move.py",
                   "tests/migration/test_move_sources.py", "tests/migration/overlay_proof.py",
                   "tests/migration/selection_roots.py"}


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
                                  "before_sites": old["sites"],
                                  "after_sites": new["sites"],
                                  "listing_added": sorted(new_listed - old_listed),
                                  "listing_removed": sorted(old_listed - new_listed)}
                print(path, len(old_files), len(new_files), "added", len(new_files - old_files),
                      "removed", len(old_files - new_files), "failures", new["failures"], flush=True)
    return evidence


def inventory(root):
    """Account for enumeration sites even when their entry points cannot safely run here."""
    import re
    import warnings
    from selection_roots import is_file_selector

    selectors = {}
    for name in layout.names(root):
        if name.startswith("tests/migration/") or name in MIGRATION_FILES:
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
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", SyntaxWarning)
                    tree = ast.parse(source, filename=name)
            except SyntaxError as exc:
                sites.add((exc.lineno or 0, "unparsed Python source"))
            else:
                nodes = list(ast.walk(tree))
                sites.update((node.lineno, node.func.attr) for node in nodes if is_file_selector(node))
                docs = {owner.body[0].value for owner in nodes
                        if isinstance(owner, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef))
                        and ast.get_docstring(owner, clean=False) is not None}
                for node in nodes:
                    if not isinstance(node, ast.Constant) or not isinstance(node.value, str) or node in docs:
                        continue
                    if node.value == "ls-files" or ("\n" in node.value
                            and re.search(r"(?m)^\s*git [^\r\n]*\bls-files\b", node.value)):
                        sites.add((node.lineno, "ls-files"))
                    if re.search(r"(?m)^\s*(?:[^#\r\n]*[|=(]\s*)?Get-ChildItem\b", node.value):
                        sites.add((node.lineno, "Get-ChildItem"))
        else:
            for index, line in enumerate(source.splitlines(), 1):
                if line.lstrip().startswith("#"):
                    continue
                if re.match(r"\s*paths(?:-ignore)?\s*:", line):
                    sites.add((index, line.split(":", 1)[0].strip() + ":"))
                for term in ("ls-files", "Get-ChildItem"):
                    if re.search(rf"\b{term}\b", line):
                        sites.add((index, term))
        if sites:
            selectors[name] = sorted(sites)
    return selectors


def coverage(before, after, measurements):
    from selection_roots import resolve_inventory

    sites = inventory(after)
    observed = {tuple(site) for result in measurements.values() for site in result.get("after_sites", [])}
    witnessed_old = {tuple(site) for result in measurements.values() for site in result.get("before_sites", [])}
    settled, removed, deltas = resolve_inventory(before, after, sites, witnessed_old, excluded=MIGRATION_FILES)
    installed = {"build/install/install.ps1", "build/rust_install/install.ps1", "scripts/bootstrap.ps1"}
    old_names, new_names = map(layout.names, (before, after))
    korean = {name for name in old_names if name.endswith(".ko.md")}
    unchanged_korean = korean == {layout.old_path(name) for name in new_names if name.endswith(".ko.md")}
    for name, choices in sites.items():
        old_name = layout.old_path(name)
        if old_name in installed:
            import re

            old = (before / old_name).read_text(encoding="utf-8-sig")
            new = (after / name).read_text(encoding="utf-8-sig")
            spelling = re.sub(r'(?<![\w/-])(?:src/(?=(?:advanced/)?gui/)|scripts/(?=build/))', '', new)
            for physical, original in (("window", "setup"), ("python", "install"), ("rust", "rust_install")):
                spelling = spelling.replace(f"src/setup/{physical}/", f"build/{original}/")
            if old == spelling:
                for line, kind in choices:
                    if kind == "Get-ChildItem":
                        settled[name, line, kind] = "same installed script after reversing source path spellings"
        if name.startswith(".github/workflows/"):
            for line, kind in choices:
                source = (after / name).read_text(encoding="utf-8").splitlines()[line - 1]
                if kind == "ls-files" and "'*.ko.md'" in source and unchanged_korean:
                    settled[name, line, kind] = "same tracked Korean documents"
                if (name.endswith("/release.yml") and kind == "Get-ChildItem"
                        and source.strip() == "@(Get-ChildItem build -Filter *.exe) + @(Get-ChildItem build/advanced -Filter *.exe)"):
                    old = (before / name).read_text(encoding="utf-8")
                    if source in old:
                        settled[name, line, kind] = "same executable output folders"
    pending = {}
    for name, selectors in sites.items():
        remaining = [(line, selector) for line, selector in selectors
                     if (name, line) not in observed and (name, line, selector) not in settled]
        if remaining:
            pending[name] = remaining
    return {"unmeasured": pending, "removed_unmeasured": removed, "candidate_changes": deltas,
            "settled_by_root": [{"path": name, "line": line, "selector": kind, "reason": reason}
                                for (name, line, kind), reason in sorted(settled.items())]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=CASES)
    parser.add_argument("root", type=Path)
    parser.add_argument("--before", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--case", choices=CASES, action="append", help="limit the comparison to these files")
    parser.add_argument("--jobs", type=int, choices=(1, 2), default=2)
    parser.add_argument("--inventory", action="store_true")
    parser.add_argument("--decide", action="store_true", help="compare enumeration roots without executing tests")
    parser.add_argument("--paths", action="store_true", help="list computed paths, partial copies and shell path operands")
    args = parser.parse_args()
    root = args.root.resolve()
    if args.paths:
        from selection_roots import path_shapes

        evidence = json.dumps(sorted(path_shapes(root)), indent=2) + "\n"
        if args.output:
            args.output.write_text(evidence, encoding="utf-8")
        else:
            print(evidence, end="")
        return
    if args.decide:
        if not args.before or not args.output:
            parser.error("--decide requires --before and --output")
        evidence = coverage(args.before.resolve(), root, {})
        args.output.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
        print("SELECTION COVERAGE", {key: len(value) for key, value in evidence.items()})
        if evidence["unmeasured"] or evidence["removed_unmeasured"]:
            raise SystemExit("enumeration sites still require proof")
        return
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
