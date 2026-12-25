"""Prepare and check the source layout migration.

Run from a clean release checkout:
  python scripts/move_sources.py --compat keep --step migrate --dry-run
  python scripts/move_sources.py --compat keep --step migrate

The successful migration leaves renames staged and rewritten files unstaged.
The component steps remain available for a separately staged rehearsal.
"""
from __future__ import annotations

import argparse
import ast
from collections import Counter
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile


TREES = ("advanced", "gui", "rust")
RECORDS = "docs/rust"
COMPAT = "advanced/compat/codex_compat_advanced.json"
TAG = "v0.6.26"
SELF = {"scripts/move_sources.py", "tests/migration/source_layout_move.py", "tests/migration/frozen_gate.py", "tests/migration/test_move_sources.py", "MOVE-REPORT.md",
        "tests/tag_amendments.json"}
GATE = "tests/test_tag_amendments.py"
LEDGER = "tests/tag_amendments.json"
HISTORICAL = {"tests/rustdiff/advledger_s72a.py", "tests/rustdiff/advledger_s72d.py",
              "tests/rustdiff/advledger_s72e1.py", "tests/rustdiff/advledger_s72e2.py",
              "tests/rustdiff/diffs_stdfix_launcher.py"}
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
DECISION = "2026-12-22: the folder move: reads the same files (maintainer)"
STANDARDS = ("docs/STANDARDS.md", "docs/STANDARDS.ko.md")
READ_CASES = {
    "tests/srcscan.py": "test_srcscan.ListingTests",
    "tests/test_repo_hygiene.py": "test_repo_hygiene.NamedTestFileTests",
    "tests/test_compat_surfaces.py": "test_compat_surfaces.ReleaseTests",
    "tests/test_privacy_bare_hosts.py": "test_privacy_bare_hosts.BareHostTests",
    "tests/test_remote_debug_off.py": "test_remote_debug_off.StaticTests",
    "tests/test_release_list_bound.py": "test_release_list_bound.BoundTests",
    "tests/test_gui_v0623_days.py": "test_gui_v0623_days.TrayGateTests",
    "tests/test_source.py": "test_source.StaticQueryTests",
    "advanced/tests/test_advanced_schema_v8.py": "test_advanced_schema_v8.OlderReleaseTests",
    "tests/test_version_picker.py": ("test_version_picker.AdvancedStateSinceTests",
                                     "test_version_picker.ListingTests.test_the_versions_it_is_judged_by"),
}
RELEASED_GATE = "tests/test_released_calls.py"
STRUCTURE = ("test_srcscan", "test_layers", "test_sizes", "test_names", "test_ports", "test_stack",
             "test_structural_invariants", "test_rust_lanes", "test_workflow_privilege", "test_fastcheck_parts",
             "test_guiscan", "test_window_modules", "test_repeat_coverage", "test_repeat_check.EditionTests",
             "test_rust_ci_deal.TheRefreshWorkflowTests",
             "test_rust_structure", "test_korean", "test_repo_hygiene", "test_split_runs")


def git(root, *args, data=None):
    return subprocess.run(["git", "-C", str(root), *args], input=data,
                          check=True, stdout=subprocess.PIPE, creationflags=NO_WINDOW).stdout


def names(root, revision=None):
    args = ("ls-tree", "-r", "--name-only", "-z", revision) if revision else ("ls-files", "-z")
    return [name for name in git(root, *args).decode("utf-8").split("\0") if name]


def blobs(root, revision, paths):
    """Read tag/baseline contents in one git invocation, including missing blobs."""
    queries = [revision + ":" + path for path in paths]
    raw = git(root, "cat-file", "--batch", data=("\n".join(queries) + "\n").encode("utf-8"))
    offset = 0
    result = {}
    for path in paths:
        end = raw.index(b"\n", offset)
        header = raw[offset:end].split()
        offset = end + 1
        if header[-1] == b"missing":
            result[path] = None
            continue
        if header[1] != b"blob":
            raise ValueError(f"{path}: expected blob")
        size = int(header[2])
        result[path] = raw[offset:offset + size]
        offset += size + 1
    return result


def new_path(name, compat="keep"):
    if compat == "keep" and name in (COMPAT, "advanced/compat"):
        return name
    first, _, rest = name.partition("/")
    if first == "rust" and "/" not in rest and rest.endswith(".md"):
        return RECORDS + "/" + rest
    return "src/" + name if first in TREES else name


def old_path(name):
    if name.startswith("scripts/build/"):
        return "build/" + name.removeprefix("scripts/build/")
    for source, target in (("src/setup/window/", "build/setup/"), ("src/setup/python/", "build/install/"),
                           ("src/setup/rust/", "build/rust_install/")):
        if name.startswith(source):
            return target + name.removeprefix(source)
    if name.startswith(RECORDS + "/") and name.count("/") == 2 and name.endswith(".md"):
        return "rust/" + name.rsplit("/", 1)[1]
    if name.split("/")[:2] in [["src", tree] for tree in TREES]:
        return name[4:]
    return name


def normalize(data):
    return data.replace(b"\r\n", b"\n")


def digest(data):
    return hashlib.sha256(normalize(data)).hexdigest()


# Relative tokens are resolved against the original file's directory. This also
# preserves links between the advanced and core workspaces when both move.
RELATIVE = re.compile(r"(?:\.\.(?:/|\\{1,2})|\.(?:/|\\{1,2}))+(?:[\w.@+*-]+(?:/|\\{1,2}))*[\w.@+*-]+")
QUALIFIED = re.compile(r"(?<![\w./\\-])(?:advanced|gui|rust)"
                       r"(?:/(?:[\w.@+*-]+/)*[\w.@+*-]*|\\{1,2}(?:[\w.@+*-]+\\{1,2})*[\w.@+*-]+)")
ROOT_JOIN = re.compile(r"(?P<base>(?:\b(?:ROOT|REPO|REPOSITORY|root|repo|repository|checkout|tree)|Path\(__file__\)\.resolve\(\)\.parents\[\d+\])\s*/\s*)(?P<q>['\"])(?P<tree>advanced|gui|rust)(?P=q)")
ROOT_PS = re.compile(r"(?i)(Join-Path\s+(?:\$Root|\(Get-Location\)\.Path)\s+)(['\"])(advanced|gui|rust)\2")
ROOT_PARENTS = re.compile(r"(Path\(__file__\)\.resolve\(\)\.parents\[)(\d+)(\])")
BARE_SHELL = re.compile(r"(?P<pre>\bcd\s+|working-directory:\s*|workspace:\s*\[)(?P<tree>rust|advanced|gui)(?=[\s,\];)&]|$)")
BRANCH_LINK = re.compile(r"(https://github\.com/[^/\s]+/codex-auto-resume-windows/(?:blob|tree)/(?:main|dev)/)((?:rust|advanced|gui)/[\w./-]*)")
ROOT_RECORD = re.compile(r"(\b(?:ROOT|REPO|root|repo|tree)\s*/\s*)(['\"])rust\2(\s*/\s*)(['\"])([\w-]+\.md)\4")
ROOT_METHOD = re.compile(r"(\b(?:ROOT|REPO|root|repo|tree)\.(?:joinpath|glob|rglob)\(\s*)(['\"])(advanced|gui|rust)\2")
CARGO_ANCESTOR = re.compile(r'(env!\("CARGO_MANIFEST_DIR"\)\)\s*\.ancestors\(\)\s*\.nth\()(\d+)(\))')
HISTORICAL_LINE = re.compile(r'(?i)(?:\b(?:historical tag|installed layout|installed path)\b|'
                             r'(?<!\w)(?:git\s+|["\']git["\']\s*,\s*["\'])(?:show|archive|ls-tree|grep)\b.*'
                             r'(?:\btag\b|reference\.TAG|\bREFERENCE\b|v0\.6\.\d+)|'
                             r'\bv\d+\.\d+\.\d+(?:[-.\w]*)?:(?:gui|rust|advanced)/|'
                             r'\b(?:tag|reference|installed|installation|install|payload)_root\b)')


def path_rewrite(text, file, compat, inventory):
    """Rewrite repository paths, retaining original whitespace and line endings."""
    # The installer is compared function-for-function against its released
    # ancestor. Its moved-path mentions are comments, not runtime paths.
    if file == "build/rust_install/install.ps1":
        return text
    moved_file = new_path(file, compat)
    old_dir = posixpath.dirname(file)
    new_dir = posixpath.dirname(moved_file)
    # A path in an explicitly historical or installed layout is not a source
    # path. Preserve the entire line so a mixed expression cannot be partially
    # rewritten. Revision-aware readers are handled separately below.
    protected = {}
    lines = []
    for line in text.splitlines(keepends=True):
        if HISTORICAL_LINE.search(line):
            marker = f"\x00MOVE-PROTECTED-{len(protected)}\x00"
            protected[marker] = line.rstrip("\r\n")
            lines.append(marker + line[len(protected[marker]):])
        else:
            lines.append(line)
    text = "".join(lines)

    def relative(match):
        token = match.group()
        separator = "\\\\" if "\\\\" in token else "\\" if "\\" in token else "/"
        spelling = token.replace(separator, "/")
        base, destination = old_dir, new_dir
        # Rust's direct manifest-relative joins use the crate folder rather
        # than the directory of the source file containing the expression.
        manifest_prefix = r'CARGO_MANIFEST_DIR"\)(?:\)\s*\.join\(r?["\']|,\s*"/)$'
        if file.endswith(".rs") and re.search(manifest_prefix, text[max(0, match.start() - 100):match.start()]):
            for parent in PurePosixPath(file).parents:
                if str(parent / "Cargo.toml") in inventory:
                    base = str(parent)
                    destination = new_path(base, compat)
                    break
        target = posixpath.normpath(posixpath.join(base, spelling))
        if target not in inventory:
            return token
        result = posixpath.relpath(new_path(target, compat), destination or ".")
        old_relative = posixpath.relpath(target, base or ".")
        return token if result == old_relative else result.replace("/", separator)

    text = RELATIVE.sub(relative, text)

    def qualified(match):
        token = match.group()
        separator = "\\\\" if "\\\\" in token else "\\" if "\\" in token else "/"
        path = token.replace(separator, "/")
        # Only repository names, including directory prefixes and wildcards.
        first, _, rest = path.partition("/")
        child = first + "/" + rest.split("/")[0]
        if (rest and child not in inventory and child != "rust/target" and child != "advanced/rust"
                and not rest.startswith("*")):
            return token
        if compat == "keep" and path.rstrip("/") in (COMPAT, "advanced/compat"):
            return token
        return new_path(path, compat).replace("/", separator)

    # Resolve relative references first and don't match their inner components.
    text = QUALIFIED.sub(qualified, text)
    text = BRANCH_LINK.sub(lambda m: m[1] + new_path(m[2], compat), text)
    # Interpolated repository roots and the explicitly published main URL.
    text = re.sub(r'(\$\{?repo\}?|\$\{?GITHUB_WORKSPACE\}?|\$work/(?:with|without|twice)|\$third|\$folder|\}\}|\{0\})/(advanced|rust|gui)(?=/|["\s])',
                  r'\1/src/\2', text)
    # The maintained published URI remains the sole data source in keep mode.
    text = text.replace("/main/" + COMPAT, "/main/" + new_path(COMPAT, compat))
    text = ROOT_RECORD.sub(lambda m: m[1] + m[2] + RECORDS + m[2] + m[3] + m[4] + m[5] + m[4]
                           if "rust/" + m[5] in inventory else m[0], text)
    text = ROOT_JOIN.sub(lambda m: m[0] if compat == "keep" and m["tree"] == "advanced"
                         and re.match(r'\s*/\s*[\'\"]compat[\'\"]', text[m.end():]) else
                         m["base"] + m["q"] + "src" + m["q"] + " / " + m["q"] + m["tree"] + m["q"], text)
    text = ROOT_METHOD.sub(lambda m: m[1] + m[2] + "src/" + m[3] + m[2], text)
    text = ROOT_PS.sub(lambda m: m[1] + m[2] + "src/" + m[3] + m[2], text)
    if file.endswith((".sh", ".yml", ".yaml", ".md", ".py")):
        text = BARE_SHELL.sub(lambda m: m["pre"] + "src/" + m["tree"], text)
    # Paired source-root lists occur in workflow assertions and source scans.
    text = re.sub(r'([\'\"])(rust|gui)\1(?=\s*,\s*[\'\"]src/advanced/\2[\'\"])',
                  r'\1src/\2\1', text)
    # A parent index selecting the repository root grows by one for moved code.
    if (file != moved_file and file.endswith(".py")
            and file != "advanced/src/codex_auto_resume_advanced/registry.py"):
        depth = len(PurePosixPath(file).parts) - 1
        text = ROOT_PARENTS.sub(lambda m: m[1] + str(depth + 1) + m[3] if int(m[2]) == depth else m[0], text)
        for local_dir in re.findall(r'(?m)^([A-Za-z_]\w*)\s*=\s*Path\(__file__\)\.resolve\(\)\.parent\s*$', text):
            text = re.sub(r'(\b' + re.escape(local_dir) + r'\.parents\[)' + str(depth - 1) + r'(\])',
                          lambda m: m[1] + str(depth) + m[2], text)
    if file == "advanced/tests/test_advanced_measure_mqo.py":
        text = text.replace('Path(measure.__file__).resolve().parents[2].parent / "src"',
                            'Path(measure.__file__).resolve().parents[2].parent.parent / "src"')
    if file == "tests/guiscan.py":
        text = text.replace('"--", "gui"', '"--", "src/gui"')
    if file == "build/rust_edition_audit.py":
        text = text.replace('STANDARD_WORKSPACE = "rust"', 'STANDARD_WORKSPACE = "src/rust"')
    if file == "tests/test_release_rust_payload.py":
        text = text.replace('"Build the standard Rust workspace", "rust"',
                            '"Build the standard Rust workspace", "src/rust"')
    if file == "tests/test_edition_build.py":
        text = text.replace('target / "gui"', 'target / "src" / "gui"')
        text = text.replace('self.work / "without" / "advanced"', 'self.work / "without" / "src" / "advanced"')
        text = text.replace('self.assertNotIn("advanced", builder.APP_TREES)', 'self.assertNotIn("src/advanced", builder.APP_TREES)')
    if file == "tests/test_privacy_bare_hosts.py":
        text = text.replace('"build/install", "gui",', '"build/install", "src/gui",')
    if file == "tests/test_compat_surfaces.py":
        text = text.replace("the Rust lane's release build of src/rust/", "the Rust lane's release build of rust/")
    if file in ("tests/test_rust_install.py", "advanced/tests/test_advanced_state_options.py"):
        # These extract fixed pre-move releases. Keep the path in those trees.
        text = text.replace('"src/advanced/src/codex_auto_resume_advanced"],',
                            '"advanced/src/codex_auto_resume_advanced"],')
        if file.endswith("test_advanced_state_options.py"):
            text = text.replace('str(tree / "src" / "advanced" / "src")', 'str(tree / "advanced" / "src")')
    if file == "advanced/tests/test_advanced_usagestop_legacy_hold.py":
        text = text.replace('SOURCE = "src/advanced/src/', 'SOURCE = "advanced/src/')
    if file in (".github/workflows/rust.yml", ".github/workflows/rustdiff.yml"):
        # Artifact paths are relative to the least common ancestor of both
        # uploaded workspaces, now src/. The download must restore that root.
        text = re.sub(r'(name: (?:rust-release-build|rustdiff-build)\r?\n\s+path: )\.', r'\1src', text)
        text = text.replace("matrix.workspace == 'rust'", "matrix.workspace == 'src/rust'")
        text = text.replace('"${{ matrix.workspace }}" = rust ]', '"${{ matrix.workspace }}" = src/rust ]')
    if file == "tests/repeatcheck/repeatrust.py":
        text = text.replace('STANDARD, ADVANCED = ("rust",', 'STANDARD, ADVANCED = ("src/rust",')
    if file == ".github/workflows/sync-ko.yml":
        # A dispatch can still test an older main commit, whose artifact was
        # produced relative to the repository root instead of src/.
        text = re.sub(r'(name: rust-release-build\r?\n\s+path: )\.',
                      r"\1${{ hashFiles('src/rust/Cargo.toml') != '' && 'src' || '.' }}", text)
    if file in ("tests/test_rust_lanes.py", "tests/test_rust_diff_ci.py"):
        text = text.replace('"path: .\\n"', '"path: src\\n"')
        text = text.replace("matrix.workspace == 'rust'", "matrix.workspace == 'src/rust'")
    if file.endswith(".rs") and file != moved_file:
        for parent in PurePosixPath(file).parents:
            if str(parent / "Cargo.toml") in inventory:
                depth = len(parent.parts)
                text = CARGO_ANCESTOR.sub(lambda m: m[1] + str(depth + 1) + m[3] if int(m[2]) == depth else m[0], text)
                break
    for marker, line in protected.items():
        text = text.replace(marker, line)
    return text


def semantic_rewrite(text, file):
    """Known non-path edits necessary to keep scans and package boundaries intact.

    These require separate review; the frozen path-only proof rejects them.
    Exact anchors make a changed release tip stop for inspection.
    """
    newline = "\r\n" if "\r\n" in text else "\n"

    def replace(before, after):
        nonlocal text
        before = before.replace("\n", newline)
        after = after.replace("\n", newline)
        if text.count(before) != 1:
            raise ValueError(f"{file}: expected one migration anchor: {before!r}")
        text = text.replace(before, after)

    if file == ".github/workflows/rust.yml":
        expected = ('"${{ matrix.workspace }}" = src/rust ]',
                    '$GITHUB_WORKSPACE/src/rust/target/release/car_core.dll',
                    '$GITHUB_WORKSPACE/src/advanced/rust/target/release/car_core.dll')
        for anchor in expected:
            if text.count(anchor) != 1:
                raise ValueError(f"{file}: expected one relocated workspace consumer: {anchor!r}")
    elif file == "tests/repeatcheck/repeatrust.py":
        if text.count('STANDARD, ADVANCED = ("src/rust", "car-harness"), ("src/advanced/rust", "car-adv")') != 1:
            raise ValueError(f"{file}: the repeat workspace pair changed")
    elif file == "tests/rustdiff/advref.py":
        replace('ROOT = Path(__file__).resolve().parents[2]',
                'ROOT = Path(__file__).resolve().parents[2]\nsys.path.insert(0, str(ROOT / "scripts"))\nfrom move_sources import revision_path')
        replace('"src/advanced/src/codex_auto_resume_advanced", ".codex-plugin/plugin.json"],',
                'revision_path(ROOT, tag, "advanced/src/codex_auto_resume_advanced", missing_ok=True), ".codex-plugin/plugin.json"],')
        replace('return root / "src", root / "src" / "advanced" / "src"',
                'return root / "src", root / revision_path(ROOT, tag or reference.TAG, "advanced/src")')
        # package(tag) takes the requested revision, so use its extracted paths.
        text = re.sub(r'return package\(tag\) / (?:"src" / )?"advanced" / "src" / "codex_auto_resume_advanced" / "locales"',
                      'return trees(tag)[1] / "codex_auto_resume_advanced" / "locales"', text)
        replace('def environment(profile: Path, tag: str | None = None) -> dict:\n    root = package(tag)\n',
                'def environment(profile: Path, tag: str | None = None) -> dict:\n')
        replace('[str(root / "src"), str(root / "src" / "advanced" / "src")]), CODEX_AR_EDITION="advanced")',
                '[str(source) for source in trees(tag)]), CODEX_AR_EDITION="advanced")')
    elif file == "tests/rustdiff/advreport.py":
        replace('    archive = subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", tag or advref.reference.TAG,',
                '    prefix = advref.revision_path(ROOT, tag or advref.reference.TAG, "advanced/tests", missing_ok=True)\n'
                '    archive = subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", tag or advref.reference.TAG,')
        replace('"src/advanced/tests/reportfixtures.py", "src/advanced/tests/ghfake.py",',
                'prefix + "/reportfixtures.py", prefix + "/ghfake.py",')
        replace('"src/advanced/tests/advancedcase.py", "src/advanced/tests/golden/report"],',
                'prefix + "/advancedcase.py", prefix + "/golden/report"],')
        text = re.sub(r'(_TESTS\[tag or advref.reference.TAG\] = root / )(?:"src" / )?"advanced" / "tests"', r'\1prefix', text)
    elif file == "tests/rustdiff/soak_advanced.py":
        replace('ROOT = HERE.parents[1]', 'ROOT = HERE.parents[1]\nsys.path.insert(0, str(ROOT / "scripts"))\nfrom move_sources import revision_path')
        replace('    archive = subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", tag, "src/codex_auto_resume",',
                '    prefix = revision_path(ROOT, tag, "advanced/src")\n'
                '    archive = subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", tag, "src/codex_auto_resume",')
        replace('"src/advanced/src/" + PACKAGE,', 'prefix + "/" + PACKAGE,')
        text = re.sub(r'out / (?:"src" / )?"advanced" / "src" / PACKAGE', 'out / prefix / PACKAGE', text)
    elif file == "tests/rustdiff/diffs_edfix.py":
        text = re.sub(r'advref.package\(tag\) / (?:"src" / )?"advanced" / "src" / "codex_auto_resume_advanced"',
                      'advref.trees(tag)[1] / "codex_auto_resume_advanced"', text)
    elif file == "tests/rustdiff/diffs_covadv.py":
        replace('*SOURCES],', '*(covadv.advref.revision_path(covadv.ROOT, reference.TAG, name) for name in SOURCES)],')
        replace('"src/advanced/src/codex_auto_resume_advanced")', '"advanced/src/codex_auto_resume_advanced")')
        replace('self.assertEqual(advanced.parent.parent, root,',
                'self.assertEqual(advanced, root / covadv.advref.revision_path(covadv.ROOT, reference.TAG, "advanced/src"),')
    elif file == "tests/rustdiff/diffs_covinst.py":
        replace('"%s:%s" % (reference.TAG, relative)',
                '"%s:%s" % (reference.TAG, advref.revision_path(ROOT, reference.TAG, relative.removeprefix("src/") if relative.startswith("src/gui/") else relative))')
    elif file == "advanced/tests/test_advanced_schema_v8.py":
        replace('ROOT = Path(__file__).resolve().parents[3]',
                'ROOT = Path(__file__).resolve().parents[3]\nsys.path.insert(0, str(ROOT / "scripts"))\nfrom move_sources import revision_path')
        replace('"src/codex_auto_resume", "src/advanced/src/codex_auto_resume_advanced"],',
                '"src/codex_auto_resume", revision_path(ROOT, ref, "advanced/src/codex_auto_resume_advanced", missing_ok=True)],')
        text = re.sub(r'str\(tree / (?:"src" / )?"advanced" / "src"\)',
                      'str(tree / revision_path(ROOT, ref, "advanced/src"))', text)
    elif file == "tests/test_version_picker.py":
        replace('name = "src/advanced/src/codex_auto_resume_advanced/state/schema.py"',
                'name = "advanced/src/codex_auto_resume_advanced/state/schema.py"')
        replace('        path = Path(tree) / name\n        if not path.is_file():',
                '        path = Path(tree) / ("src/" + name if (Path(tree) / ("src/" + name)).is_file() else name)\n        if not path.is_file():')
        replace('        shown = subprocess.run(["git", "-C", str(tree), "show", "%s:%s" % (ref, name)],',
                '        sys.path.insert(0, str(ROOT / "scripts"))\n        from move_sources import revision_path\n'
                '        name = revision_path(tree, ref, name, missing_ok=True)\n'
                '        shown = subprocess.run(["git", "-C", str(tree), "show", "%s:%s" % (ref, name)],')
    elif file == "build/vocab_export.py":
        replace('    if kind == "advanced":\n        sys.path.insert(0, str(source / "advanced" / "src"))',
                '    advanced_source = source / ("src/advanced/src" if (source / "src/advanced/src").is_dir() else "advanced/src")\n'
                '    if kind == "advanced":\n        sys.path.insert(0, str(advanced_source))')
        replace('collect(source / "advanced" / "src", ADVANCED,', 'collect(advanced_source, ADVANCED,')
        replace('trees = ("src", "src/advanced/src") if advanced else ("src",)',
                'trees = ("src/codex_auto_resume",)\n        if advanced:\n'
                '            sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))\n'
                '            from move_sources import revision_path\n'
                '            trees += (revision_path(repo, commit, "advanced/src", missing_ok=True),)')
    elif file == "build/make_release.py":
        replace('APP_TREES = ("src",', 'APP_TREES = ("src/codex_auto_resume", "src/auto_resume.py",')
        replace('APP_FILES = ("LICENSE",', 'APP_FILES = ("src/auto_resume.py", "LICENSE",')
        replace('for tree in APP_TREES:\n        source = ROOT / tree',
                'for tree in APP_TREES:\n        # The entry script is also a declared root of the shipped-code audit.\n        if tree in APP_FILES:\n            if not (ROOT / tree).is_file():\n                raise SystemExit("missing required application file: %s" % tree)\n            continue\n        source = ROOT / tree')
        replace('if not source.is_dir():\n            continue', 'if not source.is_dir():\n            raise SystemExit("missing required application tree: %s" % tree)')
    elif file == "build/rust_release.py":
        replace('for name in make_release.APP_FILES:\n        source =',
                'for name in make_release.APP_FILES:\n        if name == "src/auto_resume.py":\n            continue\n        source =')
    elif file == "rust/tools/check_groundwork.py":
        replace('where = path.relative_to(root.parent).as_posix()',
                'where = "src/" + path.relative_to(root.parent).as_posix()')
    elif file == "tests/srcscan.py":
        replace('if name))', 'if name and not name.startswith(("src/advanced/", "src/rust/", "src/gui/"))))')
        replace('if "__pycache__" not in path.parts)', 'if "__pycache__" not in path.parts\n                  and path.relative_to(SRC).parts[0] not in ("advanced", "rust", "gui"))')
    elif file == "tests/test_compat_surfaces.py":
        replace('self.assertIn(Path(name).parts[0], self.builder.APP_TREES)',
                'self.assertIn(next((tree for tree in self.builder.APP_TREES if Path(name).is_relative_to(tree)), Path(name).parts[0]), self.builder.APP_TREES)')
    elif file == "tests/test_privacy_bare_hosts.py":
        replace('patterns.append(tree + "/*")',
                'patterns.append(tree if tree in make_release.APP_FILES else tree + "/*")')
    elif file == "tests/test_remote_debug_off.py":
        replace('sorted((ROOT / "src").rglob("*.py"))',
                '[ROOT / "src" / "auto_resume.py"] + sorted((ROOT / "src" / "codex_auto_resume").rglob("*.py"))')
    elif file == "tests/test_release_list_bound.py":
        replace('*sorted((ROOT / "src").rglob("*.py"))',
                'ROOT / "src" / "auto_resume.py", *sorted((ROOT / "src" / "codex_auto_resume").rglob("*.py"))')
    elif file in ("tests/test_gui_v0623_days.py", "tests/test_source.py"):
        pattern = "*.py" if file.endswith("test_gui_v0623_days.py") else "*"
        replace('(ROOT / "src").rglob("%s")' % pattern,
                '[ROOT / "src" / "auto_resume.py", *(ROOT / "src" / "codex_auto_resume").rglob("%s")]' % pattern)
    elif file == "tests/test_repo_hygiene.py":
        replace('SOURCES = ("src", "gui", "src/advanced/src", "src/advanced/gui", "scripts", "build")',
                'SOURCES = ("src/codex_auto_resume", "src/auto_resume.py", "src/gui",\n'
                '               "src/advanced/src", "src/advanced/gui", "scripts", "build")')
        replace('for base in self.SOURCES:\n            for path in sorted((ROOT / base).rglob("*")):',
                'for base in self.SOURCES:\n            source = ROOT / base\n'
                '            for path in ([source] if source.is_file() else sorted(source.rglob("*"))):')
        replace('(?:src/advanced/)?tests/', '(?:(?:src/)?advanced/)?tests/')
        replace('if not ((ROOT / name).is_file() or (ROOT / "src" / "advanced" / name).is_file()):',
                'if (path.relative_to(ROOT).as_posix() in ("scripts/move_sources.py", "scripts/migration_gate.py")\n'
                '                            and name.startswith("advanced/")):\n'
                '                        name = "src/" + name  # migration rules name the historical location\n'
                '                    if not ((ROOT / name).is_file() or (ROOT / "src" / "advanced" / name).is_file()):')
    elif file in ("build/edition_audit.py", "build/rust_edition_audit.py"):
        replace('shutil.rmtree(tree / "src" / "advanced", ignore_errors=True)',
                'shutil.rmtree(tree / "src" / "advanced")\n'
                '    legacy = tree / "advanced"\n'
                '    if legacy.exists():\n        shutil.rmtree(legacy)')
        if file == "build/edition_audit.py":
            replace('lowered.startswith(REPOSITORY_TREE)',
                    'lowered.startswith((REPOSITORY_TREE, "payload/app/src/advanced/",\n                                    "payload/app/src/rust/", "payload/app/src/gui/"))')
            replace('tracked(root, "src", "scripts")', 'tracked(root, "src/codex_auto_resume", "src/auto_resume.py", "scripts")')
            replace('tracked(root, "gui", "build/setup")', 'tracked(root, "src/gui", "build/setup")')
            replace('if not names:\n        raise SystemExit("git lists nothing under %s" % ", ".join(trees))',
                    'for tree in trees:\n        if not any(name == tree or name.startswith(tree.rstrip("/") + "/") for name in names):\n            raise SystemExit("git lists nothing under %s" % tree)')
    elif file == "tests/rustscan.py":
        replace('"standard": "rust"', '"standard": "src/rust"')
        replace('found |= {rel for rel in self.overrides if rel.startswith(folder + "/src/") and rel.endswith(".rs")}\n        return sorted(found)',
                'found |= {rel for rel in self.overrides if rel.startswith(folder + "/src/") and rel.endswith(".rs")}\n        if not found:\n            raise ScanError("no Rust source under %s/src" % folder)\n        return sorted(found)')
    elif file == "tests/windowscan.py":
        replace('GUI_TEXT = re.compile(r"""\\bguiscan\\b|["\']gui["\']|["\']gui[/\\\\]|host\\.sources|window\\.sources""")',
                'GUI_TEXT = re.compile(r"""\\bguiscan\\b|["\']gui["\']|["\'](?:src/(?:advanced/)?)?gui[/\\\\]|host\\.sources|window\\.sources""")')
    elif file == "build/runtime_keep.py":
        replace('sorted((ROOT / "src").rglob("*.py"))',
                '[ROOT / "src" / "auto_resume.py"] + sorted((ROOT / "src" / "codex_auto_resume").rglob("*.py"))')
    elif file == ".gitattributes":
        replace('src/rust/** text eol=lf', 'src/rust/** text eol=lf\ndocs/rust/** text eol=lf')
    elif file == "advanced/rust/crates/car-adv/src/product/mod.rs":
        replace('let tree = if advanced { above.parent()? } else { above };',
                'let source = if advanced { above.parent()? } else { above };\n'
                '    let tree = if source.file_name().is_some_and(|name| name.eq_ignore_ascii_case("src"))\n'
                '        && !source.join(".codex-plugin").join("plugin.json").is_file()\n    {\n'
                '        source.parent()?\n    } else {\n        source\n    };')
        replace('project_root.join("advanced").join("src")',
                'project_root.join("src").join("advanced").join("src")')
    elif file == "advanced/rust/crates/car-adv/src/product/source_tree_tests.rs":
        before = 'tree.join("advanced").join("src")'
        if text.count(before) != 2:
            raise ValueError(f"{file}: expected two source package fixture paths")
        text = text.replace(before, 'tree.join("src").join("advanced").join("src")')
    elif file == "advanced/rust/crates/car-adv-bin/examples/car-core-stub.rs":
        replace('PathBuf::from(named).join("advanced")', 'PathBuf::from(named).join("src").join("advanced")')
    elif file == "rust/crates/car-harness/src/ratchet.rs":
        replace('} else if holds(&folder.join("rust")) {\n            Some(folder.join("rust"))',
                '} else if holds(&folder.join("rust")) {\n            Some(folder.join("rust"))\n'
                '        } else if holds(&folder.join("src").join("rust")) {\n'
                '            Some(folder.join("src").join("rust"))')
    elif file == "rust/crates/car-harness/tests/ratchet.rs":
        replace('let inside = repository.0.join("rust");\n    std::fs::create_dir_all(&inside)',
                'let inside = repository.0.join("src").join("rust");\n    std::fs::create_dir_all(&inside)')
    elif file == "advanced/src/codex_auto_resume_advanced/evidence.py":
        replace('src/advanced/src/codex_auto_resume_advanced/evidence.py, four parents below the repository root.',
                'src/advanced/src/codex_auto_resume_advanced/evidence.py, five parents below the repository root.')
        replace('DEFAULT_DIRECTORY = Path(__file__).resolve().parents[4] / "docs" / "evidence" / "live"',
                '_source = Path(__file__).resolve()\n'
                '_depth = 4 if _source.parents[2].name == "advanced" and _source.parents[3].name == "src" else 3\n'
                'DEFAULT_DIRECTORY = _source.parents[_depth] / "docs" / "evidence" / "live"')
    elif file == "advanced/rust/tools/check_rebuild.sh":
        before = 'archive "$ref" rust advanced .codex-plugin'
        if text.count(before) != 2:
            raise ValueError(f"{file}: expected both full archive commands")
        text = text.replace(before, 'archive "$ref" src/rust src/advanced .codex-plugin')
        replace('archive "$ref" rust .codex-plugin', 'archive "$ref" src/rust .codex-plugin')
        replace('repo="$(git rev-parse --show-toplevel)"',
                'repo="$(git rev-parse --show-toplevel)"\n'
                'prefix=""\n'
                'if git -C "$repo" cat-file -e "$ref:src/rust/Cargo.toml" 2>/dev/null; then\n'
                '    prefix=src/\n'
                'else\n'
                '    git -C "$repo" cat-file -e "$ref:rust/Cargo.toml"\n'
                'fi')
        text = text.replace('archive "$ref" src/rust src/advanced', 'archive "$ref" "${prefix}rust" "${prefix}advanced"')
        text = text.replace('archive "$ref" src/rust ', 'archive "$ref" "${prefix}rust" ')
        for base in ('$work/with/', '$work/without/', '$work/twice/', '$third/', '$folder/'):
            for tree in ('advanced', 'rust'):
                text = text.replace(base + 'src/' + tree, base + '${prefix}' + tree)
    elif file == "rust/tools/legacy_lines.py":
        # This reader batches git grep across published Python tags and an
        # optional additional ref. Both pathspecs select files in each ref's
        # own tree without changing the historically published line table.
        replace('"src/gui/*.cs"):', '"gui/*.cs", "src/gui/*.cs"):')
        replace('launcher = show("gui/McpLauncher.cs")',
                'launcher = show("gui/McpLauncher.cs") or show("src/gui/McpLauncher.cs")')
        text = text.replace("src/gui/SettingsApp.cs", "gui/SettingsApp.cs").replace(
            "src/gui/Dashboard.cs", "gui/Dashboard.cs")
    return text


def path_inventory(files):
    files = set(files)
    result = set(files)
    for file in files:
        result.update(str(parent) for parent in PurePosixPath(file).parents)
    return result


def revision_path(root, revision, path, *, missing_ok=False):
    """Resolve a source path in the revision being read, never by today's disk layout."""
    original = old_path(path)
    targets = [path, original, new_path(original)]
    if original.startswith("build/"):
        from build_layout import destination

        targets.append(destination(original))
    candidates = tuple(dict.fromkeys(targets))
    present = [candidate for candidate in candidates if subprocess.run(
        ["git", "-C", str(root), "cat-file", "-e", revision + ":" + candidate],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode == 0]
    if not present and missing_ok:
        # Let the caller's original git archive error/skip handling run.
        return path
    if len(present) != 1:
        raise ValueError(f"{revision}:{path}: expected one source location, found {present}")
    return present[0]


def historical_rewrite(text, file):
    """The five reference readers must use the layout of the requested tree."""
    ending = "\r\n" if "\r\n" in text else "\n"

    def edit(before, after):
        nonlocal text
        before, after = before.replace("\n", ending), after.replace("\n", ending)
        if text.count(before) != 1:
            raise ValueError(f"{file}: historical anchor {before!r}")
        text = text.replace(before, after)

    if file.endswith("advledger_s72a.py"):
        edit('import tarfile', 'import tarfile\nfrom pathlib import Path\n\n_ROOT = Path(__file__).resolve().parents[2]\nsys.path.insert(0, str(_ROOT / "scripts"))\nfrom move_sources import revision_path')
        edit('tag, "advanced/tests"]', 'tag, revision_path(_ROOT, tag, "advanced/tests")]')
        edit('    source = subprocess.run(["git", "ls-tree", "-r", "--name-only", tag, "advanced/src/" + PACKAGE]',
             '    prefix = revision_path(_ROOT, tag, "advanced/src/" + PACKAGE)\n    source = subprocess.run(["git", "ls-tree", "-r", "--name-only", tag, prefix]')
        edit('len("advanced/src/" + PACKAGE)', 'len(prefix)')
    elif file.endswith("advledger_s72d.py"):
        edit('from advledger_s72a import ORDER, ledger', 'from advledger_s72a import ORDER, ledger, revision_path, _ROOT')
        edit('"%s:advanced/tests/%s" % (tag, row["file"])', '"%s:%s/%s" % (tag, revision_path(_ROOT, tag, "advanced/tests"), row["file"])')
    elif file.endswith("advledger_s72e1.py"):
        edit('    source = base.subprocess.run(["git", "ls-tree", "-r", "--name-only", tag, "advanced/src/" + base.PACKAGE]',
             '    prefix = base.revision_path(base._ROOT, tag, "advanced/src/" + base.PACKAGE)\n    source = base.subprocess.run(["git", "ls-tree", "-r", "--name-only", tag, prefix]')
        edit('len("advanced/src/" + base.PACKAGE)', 'len(prefix)')
    elif file.endswith("advledger_s72e2.py"):
        edit('ROOT = Path(__file__).resolve().parents[2]', 'ROOT = Path(__file__).resolve().parents[2]\nsys.path.insert(0, str(ROOT / "scripts"))\nfrom move_sources import revision_path')
        edit('"v0.6.26", "advanced/tests/"', '"v0.6.26", revision_path(ROOT, "v0.6.26", "advanced/tests")')
    elif file.endswith("diffs_stdfix_launcher.py"):
        edit('import subprocess\nimport unittest', 'import subprocess\nimport sys\nimport unittest')
        edit('ROOT = Path(__file__).resolve().parents[2]', 'ROOT = Path(__file__).resolve().parents[2]\nsys.path.insert(0, str(ROOT / "scripts"))\nfrom move_sources import revision_path')
        edit('"%s:gui/%s" % (reference.TAG, name)', '"%s:%s" % (reference.TAG, revision_path(ROOT, reference.TAG, "gui/" + name))')
    return text


def rewrite_text(text, file, compat, inventory):
    if file in HISTORICAL:
        return historical_rewrite(text, file)
    return semantic_rewrite(path_rewrite(text, file, compat, inventory), file)


def location_map(files, compat):
    """The complete, injective mapping of tracked source paths before the move."""
    moves = {name: new_path(name, compat) for name in files if new_path(name, compat) != name}
    targets = [new_path(name, compat) for name in files]
    if len(set(targets)) != len(targets) or any(old_path(target) != source for source, target in moves.items()):
        raise ValueError("ambiguous source path mapping")
    return moves


def path_only(original, moved, file, compat, inventory):
    """Reverse the exact rule-produced edits and compare every byte with the baseline.

    The baseline must itself be authenticated (tag blob or recorded digest).
    Deriving the inverse from it avoids treating an existing src/gui spelling as
    an inserted prefix. Any additional edit, including a comment, fails.
    """
    from difflib import SequenceMatcher

    original = normalize(original)
    moved = normalize(moved)
    # Reject indistinguishable old and new source locations, even if an
    # authenticated baseline could be used to guess which one was intended.
    try:
        location_map(inventory, compat)
    except ValueError:
        return False
    try:
        expected = path_rewrite(original.decode("utf-8"), file, compat, inventory).encode("utf-8")
    except UnicodeDecodeError:
        return False
    # A mismatch cannot be a rule-produced path-only change. Check before using
    # the expected offsets, so length-altering edits cannot shift the inverse.
    if moved != expected:
        return False
    original_lines = original.splitlines(keepends=True)
    expected_lines = expected.splitlines(keepends=True)
    matcher = SequenceMatcher(None, original_lines, expected_lines, autojunk=False)
    restored = moved.splitlines(keepends=True)
    for kind, start, end, new_start, new_end in reversed(matcher.get_opcodes()):
        if kind != "equal":
            restored[new_start:new_end] = original_lines[start:end]
    return b"".join(restored) == original


def authenticated(path, tagged, ledger, original):
    """Return the pre-move bytes and why they are authorized, or a failure reason."""
    if original is None:
        return None, "absent from baseline revision"
    if normalize(original) == normalize(tagged):
        return original, "tag"
    for section in ("amended", "dev", "restored"):
        entry = ledger.get(section, {}).get(path, {})
        if isinstance(entry, dict) and entry.get("sha256", entry.get("sha256_now")) == digest(original):
            return original, section
    return None, "baseline differs from tag and has no matching approved digest"


def read_digest(paths):
    return digest(json.dumps(sorted(set(paths)), ensure_ascii=False).encode("utf-8"))


def same_reads_ast(original, moved, path, compat, inventory):
    """Only the anchored, reviewed path computations can normalize an AST.

    Authenticate the input separately. Comparing the entire expected AST avoids
    wildcarding constants, calls or assertion arguments. The byte check also
    protects comments and messages outside the syntax tree.
    """
    if path not in READ_CASES:
        return False
    try:
        text = normalize(original).decode("utf-8")
        paths_only = path_rewrite(text, path, compat, inventory)
        expected = semantic_rewrite(paths_only, path)
        actual = normalize(moved).decode("utf-8")
        # In addition to the full AST comparison, hold assertion expressions
        # and test names across the semantic rule itself. Only the first
        # operand of the packaging membership assertion computes a new path.
        def protected(source):
            tree = ast.parse(source)
            names = [node.name for node in ast.walk(tree)
                     if isinstance(node, ast.FunctionDef) and node.name.startswith("test_")]
            assertions = []
            for node in ast.walk(tree):
                if isinstance(node, ast.Assert):
                    assertions.append(ast.dump(node))
                elif (isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute)
                      and (node.func.attr.startswith("assert") or node.func.attr == "fail")):
                    if (path == "tests/test_compat_surfaces.py" and node.func.attr == "assertIn"
                            and len(node.args) == 2 and ast.unparse(node.args[1]) == "self.builder.APP_TREES"):
                        node.args[0] = ast.Constant("repository path")
                    assertions.append(ast.dump(node))
            return names, assertions

        return (expected == actual and protected(paths_only) == protected(actual)
                and ast.dump(ast.parse(expected)) == ast.dump(ast.parse(actual)))
    except (ValueError, SyntaxError, UnicodeError):
        return False


def read_set_matches(entry, paths):
    return entry["files"] == sorted(set(paths)) and entry["sha256"] == read_digest(paths)


def repository_enumeration(target, inventory):
    return target in inventory or (any(mark in target for mark in "*?[")
                                   and str(PurePosixPath(target).parent) in inventory)


def audit_case(root, path):
    """Run the source-reading cases in an isolated process and trace explicit reads."""
    import io
    import tarfile
    import unittest

    tracked = set(names(root))
    inventory = path_inventory(tracked)
    reads, events, enumerations, pathspecs, listed, sites = set(), Counter(), set(), set(), set(), set()
    advanced = path.startswith("advanced/")
    source = root / ("src/advanced" if (root / "src/advanced").is_dir() else "advanced")
    sys.path[:0] = [str(root / "src"), str(root / "tests")]
    if advanced:
        sys.path[:0] = [str(source / "src"), str(source / "tests")]

    def record_site(frame):
        while frame:
            filename = frame.f_code.co_filename
            if os.path.isabs(filename):
                try:
                    relative = Path(filename).relative_to(root).as_posix()
                except ValueError:
                    pass
                else:
                    if relative in tracked and not relative.startswith("tests/migration/"):
                        sites.add((relative, frame.f_lineno))
                        return
            frame = frame.f_back

    def audit(event, args):
        if event in ("os.scandir", "os.listdir", "glob.glob", "glob.glob/2", "pathlib.Path.glob", "pathlib.Path.rglob"):
            events[event] += 1
            record_site(sys._getframe(1))
            # Directory walks may legitimately take another route through the
            # relocated tree. Record their targets as well as their counts;
            # the verdict compares the files actually opened or archived.
            if args and isinstance(args[0], (str, bytes, os.PathLike)):
                try:
                    target = Path(os.fsdecode(args[0])).absolute().relative_to(root).as_posix()
                except ValueError:
                    pass
                else:
                    if not repository_enumeration(target, inventory):
                        return
                    enumerations.add((event, target))
        if event != "open" or not isinstance(args[0], (str, bytes, os.PathLike)):
            return
        if args[2] & (os.O_WRONLY | os.O_RDWR):
            return
        # Python's import machinery loads code, rather than the test reading
        # repository inputs. Exclude that implementation-dependent bytecode I/O.
        frame = sys._getframe(1)
        if frame.f_globals.get("__name__", "").startswith(("_frozen_importlib", "importlib.")):
            return
        # unittest renders failing assertions through traceback/linecache.
        # The diagnostic line lookup is never an input to the check itself.
        caller = frame
        while caller and caller.f_globals.get("__name__", "") in ("tokenize", "linecache"):
            if caller.f_globals.get("__name__") == "linecache":
                return
            caller = caller.f_back
        try:
            relative = Path(os.fsdecode(args[0])).absolute().relative_to(root).as_posix()
        except ValueError:
            return
        if relative in tracked:
            reads.add(relative)

    sys.addaudithook(audit)
    # Git opens its object store in another process, outside Python's open
    # audit. Account for the actual archive members and successful blob reads
    # as revision-qualified inputs, rather than treating an archive as empty.
    run_git = subprocess.run

    def record_git(argv, *args, **kwargs):
        result = run_git(argv, *args, **kwargs)
        if not isinstance(argv, (list, tuple)) or not argv or Path(argv[0]).stem != "git" or result.returncode:
            return result
        if "archive" in argv and isinstance(result.stdout, bytes):
            command = argv.index("archive")
            ref = next(item for item in argv[command + 1:] if not item.startswith("-"))
            with tarfile.open(fileobj=io.BytesIO(result.stdout)) as archive:
                reads.update(ref + ":" + member.name for member in archive if member.isfile())
        elif "show" in argv:
            for item in argv[argv.index("show") + 1:]:
                if ":" in item and not item.startswith("-"):
                    reads.add(item)
        elif "ls-files" in argv:
            record_site(sys._getframe(1))
            pathspecs.add(tuple(argv[argv.index("ls-files") + 1:]))
            output = result.stdout
            if isinstance(output, bytes):
                output = output.decode("utf-8", "replace")
            if isinstance(output, str):
                for item in output.split("\0") if "\0" in output else output.splitlines():
                    name = item.rsplit("\t", 1)[-1]
                    if name in tracked:
                        listed.add(name)
        return result

    subprocess.run = record_git
    cases = READ_CASES[path]
    suite = unittest.defaultTestLoader.loadTestsFromNames((cases,) if isinstance(cases, str) else cases)
    result = unittest.TextTestRunner(stream=sys.stderr, verbosity=1).run(suite)
    if result.errors or result.testsRun == len(result.skipped):
        raise SystemExit("read audit did not pass: " + path)
    print(json.dumps({"files": sorted(reads), "events": dict(events), "enumerations": sorted(enumerations),
                      "pathspecs": sorted(pathspecs), "listed": sorted(listed), "sites": sorted(sites), "tests": result.testsRun,
                      "skipped": len(result.skipped), "failures": sorted(test.id() for test, _ in result.failures)}))


def measure_reads(root, compat, moved, paths=READ_CASES):
    """Collect per-case input sets, mapping physical moved paths back to old names."""
    folder = root / "build/cache"
    folder.mkdir(parents=True, exist_ok=True)
    evidence = {}
    for path in paths:
        with tempfile.TemporaryDirectory(prefix="move-reads-", dir=folder) as home:
            env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", PYTHONPATH="",
                       TEMP=home, TMP=home, LOCALAPPDATA=home, APPDATA=home, CODEX_HOME=home,
                       CODEX_AUTO_RESUME_HOME=home, USERPROFILE=home, HOME=home)
            env.pop("CODEX_AR_EDITION", None)
            env.pop("CODEX_AR_CORE", None)
            if path.startswith("advanced/"):
                env["CODEX_AR_EDITION"] = "advanced"
            run = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--checkout", str(root),
                                  "--audit-case", path], cwd=root, env=env, capture_output=True,
                                 encoding="utf-8", errors="replace", timeout=900, creationflags=NO_WINDOW)
        if run.returncode:
            evidence[path] = {"error": run.stderr + "\n" + run.stdout, "files": []}
            print("READ AUDIT ERROR", path, evidence[path]["error"], flush=True)
            continue
        result = json.loads(run.stdout.splitlines()[-1])
        def original(name):
            ref, separator, location = name.partition(":")
            return ref + separator + old_path(location) if separator else old_path(name)

        files = sorted(set(original(name) if moved else name for name in result["files"]))
        evidence[path] = {"files": files, "sha256": read_digest(files), "events": result["events"],
                          "enumerations": result["enumerations"],
                          "tests": result["tests"], "skipped": result["skipped"], "failures": result["failures"]}
        print("READS", path, len(files), "assertion failures", result["failures"], flush=True)
    return evidence


def released_gate_source(source, scan):
    ending = "\r\n" if "\r\n" in source else "\n"
    before = 'AMENDED_MODULES = {'
    after = before + ending + '    "srcscan": ("2026-12-22", "the folder move: reads the same files (maintainer)",' + ending + '                "' + digest(scan) + '"),'
    assert source.count(before) == 1
    source = source.replace(before, after)
    before = 'self.assertTrue(unchanged(name), "tests/%s.py is not the file %s has" % (name, TAG))'
    assert source.count(before) == 1
    source = source.replace(before, 'self.assertTrue(unchanged(name) or module_amended(name), "tests/%s.py is not the file %s has" % (name, TAG))')
    before = 'self.assertIn(name, neutral.MODULES)'
    assert source.count(before) == 1
    return source.replace(before, 'self.assertIn(name, (*neutral.MODULES, *HELPERS))')


def layout_rules(files, compat):
    """Compact path table; exact entries override the containing tree."""
    result = {tree + "/": "src/" + tree + "/" for tree in TREES}
    if compat == "keep":
        result["advanced/compat/"] = "advanced/compat/"
    for name in files:
        if new_path(name, compat).startswith(RECORDS + "/"):
            result[name] = new_path(name, compat)
    return result


def frozen_paths(root, revision=TAG):
    return [p for p in names(root, revision) if p.startswith(("tests/", "advanced/tests/"))
            and not p.startswith("tests/rustdiff/")]


def judge_layout(listing, tagged, baseline, current, files):
    """Authenticate old text, then prove the exact set of reversible path edits.

    Return only the originals of accepted entries. The existing tag judge
    receives those bytes instead of the relocated text, and still applies
    every decision, retirement and digest check it already had.
    """
    layout = listing["path_only"]
    compat = layout["compat"]
    problems, recovered = [], {}
    if compat not in ("keep", "move") or layout["moves"] != layout_rules(files, compat):
        return ["path-only table differs from the source move"], recovered
    try:
        location_map(files, compat)
    except ValueError as exc:
        return [str(exc)], recovered
    inventory = path_inventory(files)
    listed = layout["files"]
    if listed != sorted(set(listed)):
        problems.append("path-only files must be unique and sorted")
    for path in sorted(set(listed) - set(tagged)):
        problems.append(f"{path}: path-only entry is not a tag file")
    for path, tag_bytes in tagged.items():
        old, now = baseline.get(path), current.get(path)
        if path in listing["no_verdict"]:
            if path in listed:
                problems.append(f"{path}: no-verdict file cannot be path-only")
            continue
        changed = old is not None and now is not None and normalize(old) != normalize(now)
        original, reason = authenticated(path, tag_bytes, listing, old)
        valid = changed and original is not None and path_only(original, now, path, compat, inventory)
        if path in listed:
            if valid:
                recovered[path] = original
            else:
                problems.append(f"{path}: listed path-only edit is not an authenticated reversible change ({reason})")
        elif valid:
            problems.append(f"{path}: reversible path edit is missing from path-only list")
    return problems, recovered


FOLLOWUP_DECISION = 'maintainer 2026-12-25: "v0.6.26에서 고정한 테스트들 수정 필요한건 해도돼"'


def record_followup(root, section, baseline, edits, *, standards=None, ledger_bytes=None):
    """Append pinned move amendments without reserializing the old ledger."""
    original = (root / LEDGER).read_bytes() if ledger_bytes is None else ledger_bytes
    listing = json.loads(original)
    if section in listing:
        raise ValueError(f"the ledger already records {section}")
    frozen = set(frozen_paths(root, listing["tag"]))
    saved = blobs(root, baseline, list(edits))
    entries = {}
    for physical, (content, keeps) in sorted(edits.items()):
        tag_path = old_path(physical)
        if tag_path not in frozen:
            continue
        before = saved[physical]
        if before is None or digest(before) == digest(content) or not keeps:
            raise ValueError("invalid frozen amendment: " + physical)
        entries[tag_path] = {"before": digest(before), "after": digest(content), "keeps": keeps}
    if not entries:
        raise ValueError(f"no frozen amendments for {section}")
    record = {"decision": FOLLOWUP_DECISION, "baseline": baseline, "entries": entries}
    if standards:
        record["standards"] = standards
    newline = b"\r\n" if b"\r\n" in original else b"\n"
    text = json.dumps({section: record}, ensure_ascii=False, indent=2).encode("utf-8")
    body = text.split(b"\n", 1)[1].rsplit(b"\n", 1)[0].replace(b"\n", newline)
    closing = original.rindex(b"}")
    content = original[:closing].rstrip() + b"," + newline + body + newline + original[closing:]
    if json.loads(content) != {**listing, section: record}:
        raise ValueError("recording the follow-up changed an existing ledger entry")
    return content, entries


def prior_layout_text(root, followup, locations, current, problems):
    """Peel back a digest-pinned follow-up before applying the original judge."""
    if not followup:
        return {}
    reference = followup.get("baseline", "")
    entries = followup.get("entries", {})
    if (followup.get("decision") != FOLLOWUP_DECISION or not re.fullmatch(r"[0-9a-f]{40}", reference)
            or not entries or not set(entries).issubset(locations)):
        problems.append("invalid December 25 folder-layout amendments")
        return {}
    originals = blobs(root, reference, [locations[name] for name in entries])
    recovered = {}
    for name, entry in entries.items():
        source, actual = originals[locations[name]], current.get(name)
        if (source is None or actual is None or digest(source) != entry.get("before")
                or digest(actual) != entry.get("after") or normalize(source) == normalize(actual)
                or not entry.get("keeps")):
            problems.append(f"{name}: December 25 folder-layout amendment differs from its recorded edit")
            continue
        current[name] = source
        recovered[name] = source
    return recovered


def gate_inputs(root, listing, *, audit=True):
    layout = listing["path_only"]
    baseline = layout["baseline"]
    if not re.fullmatch(r"[0-9a-f]{40}", baseline):
        raise ValueError("path-only baseline must be a full commit id")
    git(root, "merge-base", "--is-ancestor", baseline, "HEAD")
    paths = frozen_paths(root, listing["tag"])
    tagged, old = blobs(root, listing["tag"], paths), blobs(root, baseline, paths)
    current, locations, problems = {}, {}, []
    for path in paths:
        destination = new_path(path, layout["compat"])
        locations[path] = destination
        target = root / destination
        current[path] = target.read_bytes() if target.is_file() else None
        if path != destination and (root / path).exists():
            problems.append(f"{path}: old frozen path still exists")
    build_edits = prior_layout_text(root, listing.get("build_followup"), locations, current, problems)
    ci_edits = prior_layout_text(root, listing.get("ci_path_followup"), locations, current, problems)
    source_edits = prior_layout_text(root, listing.get("source_scope_followup"), locations, current, problems)
    found, recovered = judge_layout(listing, tagged, old, current, names(root, baseline))
    inventory = path_inventory(names(root, baseline))
    # The published main and generated Korean views intentionally have one
    # language. Ask the repository's shared language check, which also refuses
    # a partially deleted set of translations.
    import importlib.util
    spec = importlib.util.spec_from_file_location("migration_languages", root / "tests/languages.py")
    languages = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(languages)
    korean = languages.generated_ko_branch()
    both = languages.both_languages()

    def projected_files(paths):
        return sorted(set(path for path in paths if both or ":" in path or not path.endswith(".ko.md")))
    same = listing.get("same_reads", {})
    if not same:
        found.append("same-reads decision is missing")
    else:
        entries = same["entries"]
        valid_decision = same["decision"] == DECISION and set(entries) == set(READ_CASES)
        if not valid_decision:
            found.append("same-reads decision or file set differs")
        valid = {}
        for path in sorted(set(entries) & set(READ_CASES)):
            entry = entries[path]
            original, reason = authenticated(path, tagged[path], listing, old[path])
            if (original is None or current[path] is None or path in recovered
                    or not same_reads_ast(original, current[path], path, layout["compat"], inventory)):
                found.append(f"{path}: same-reads AST differs ({reason})")
            elif not read_set_matches(entry, entry["files"]):
                found.append(f"{path}: same-reads recorded digest or file set differs")
            else:
                valid[path] = original
        # Do not execute an unapproved changed test (or an unapproved helper
        # that another test may import). Authenticate all ten ASTs first.
        if audit and valid_decision and set(valid) == set(READ_CASES):
            measured = measure_reads(root, layout["compat"], True)
            for path, original in valid.items():
                entry = entries[path]
                projection = projected_files(entry["files"])
                failures = entry["failures"]
                if path == "tests/test_privacy_bare_hosts.py" and listing.get("source_scope_followup"):
                    # The old failure named the migration implementation when
                    # it was under scripts/. Its traceback also loaded this
                    # test's own source. Neither is now a product finding.
                    projection = [name for name in projection if name != path]
                    failures = [name for name in failures if name !=
                                "test_privacy_bare_hosts.BareHostTests.test_no_shipped_file_names_a_host_the_product_has_no_reason_to"]
                projected = {"files": projection, "sha256": read_digest(projection)}
                if ("error" in measured[path] or not read_set_matches(projected, measured[path]["files"])
                        or any(entry[key] != measured[path][key] for key in ("tests", "skipped"))
                        or failures != measured[path]["failures"]):
                    missing = sorted(set(projection) - set(measured[path]["files"]))
                    extra = sorted(set(measured[path]["files"]) - set(projection))
                    found.append(f"{path}: same-reads audit differs; missing={missing}, extra={extra}")
                else:
                    recovered[path] = original
        else:
            found.append("same-reads audit requires all ten authenticated ASTs and recorded digests")
        original, reason = authenticated(RELEASED_GATE, tagged[RELEASED_GATE], listing, old[RELEASED_GATE])
        expected = released_gate_source(original.decode("utf-8"), current["tests/srcscan.py"]) if original else ""
        if (same.get("released_helper") != digest(expected.encode("utf-8"))
                or normalize(current[RELEASED_GATE]) != normalize(expected.encode("utf-8"))):
            found.append("v0.6.10 helper amendment gate differs")
        else:
            recovered[RELEASED_GATE] = original
    standards = listing.get("standards_paths", {})
    if not standards:
        found.append("standards path exception is missing")
    else:
        originals = blobs(root, baseline, STANDARDS)
        if set(standards) != set(STANDARDS):
            found.append("standards path exception has the wrong file set")
        for path in STANDARDS:
            if standards.get(path) != digest(originals[path]):
                found.append(f"{path}: standards baseline digest differs")
            if not both and path != STANDARDS[int(korean)]:
                continue
            destination = STANDARDS[0] if korean else path
            actual = (root / destination).read_bytes()
            build = listing.get("build_followup", {})
            if path in build.get("standards", {}):
                from build_layout import Rules

                older = blobs(root, build["baseline"], [path])[path]
                rule = Rules(names(root, build["baseline"]))
                transformed = rule.rewrite(path, older.decode("utf-8")).encode("utf-8")
                if digest(actual) != build["standards"][path] or normalize(actual) != normalize(transformed):
                    found.append(f"{path}: standards text differs beyond build-source paths")
                actual = older
            if not path_only(originals[path], actual, path, layout["compat"], inventory):
                found.append(f"{path}: standards text differs beyond paths")
    return locations, problems + found, build_edits | ci_edits | source_edits | recovered


def generate_gate(root, baseline, compat, inventory, indexed, changes, reads):
    """Generate the gate and its additive ledger section from the real patch."""
    from frozen_gate import gate_source, judge_baseline

    original_files = names(root, baseline)
    paths = frozen_paths(root)
    tagged = blobs(root, TAG, paths)
    old = blobs(root, baseline, paths)
    ledger = json.loads(indexed[LEDGER])
    if "path_only" in ledger:
        raise ValueError("path-only section already exists")

    def index_text(path):
        # The move's index is the original source, even if the generated
        # gate is being reproduced for a rehearsal. Keep checkout newlines.
        text = normalize(indexed[path]).decode("utf-8")
        return text.replace("\n", "\r\n") if b"\r\n" in (root / path).read_bytes() else text
    gate = index_text(GATE)
    problems = judge_baseline(gate, ledger, tagged, old, digest)
    if problems:
        raise ValueError("unapproved baseline differences:\n" + "\n".join(problems))
    changed = {path.relative_to(root).as_posix(): data for path, data in changes}
    current = {path: changed.get(new_path(path, compat), indexed.get(new_path(path, compat))) for path in paths}
    if reads is not None and (reads["baseline"] != baseline or set(reads["entries"]) != set(READ_CASES)):
        raise ValueError("read audit is not for this baseline and exact decision")
    original, reason = authenticated(RELEASED_GATE, tagged[RELEASED_GATE], ledger, old[RELEASED_GATE])
    if original is None:
        raise ValueError("released helper gate baseline: " + reason)
    helper = released_gate_source(index_text(RELEASED_GATE), current["tests/srcscan.py"]).encode("utf-8")
    current[RELEASED_GATE] = helper
    changes.append((root / RELEASED_GATE, helper))
    accepted, failures = [], []
    same = {}
    unchanged = absent = quiet = 0
    for path in paths:
        if path in ledger["no_verdict"]:
            quiet += 1
        elif old[path] is None and current[path] is None:
            absent += 1
        elif old[path] is not None and current[path] is not None and normalize(old[path]) == normalize(current[path]):
            unchanged += 1
        else:
            authorized, reason = authenticated(path, tagged[path], ledger, old[path])
            if authorized is not None and current[path] is not None and path_only(authorized, current[path], path, compat, inventory):
                accepted.append(path)
            elif (path in READ_CASES and authorized is not None and current[path] is not None
                  and same_reads_ast(authorized, current[path], path, compat, inventory)):
                if reads is None:
                    same[path] = None  # Preview only. No ledger is emitted.
                else:
                    entry = reads["entries"][path]
                    if not read_set_matches(entry, entry["files"]) or not entry["tests"] or "error" in entry:
                        raise ValueError("invalid baseline read evidence: " + path)
                    same[path] = dict(entry, enumerations=[event for event in entry["enumerations"]
                                                           if repository_enumeration(event[1], inventory)])
            elif path == RELEASED_GATE:
                pass
            else:
                failures.append(path)
                print("NEEDS THE MAINTAINER", path, reason if authorized is None else "more than paths")
    layout = {"baseline": baseline, "compat": compat, "moves": layout_rules(original_files, compat),
              "files": sorted(accepted)}
    ledger["path_only"] = layout
    if set(same) != set(READ_CASES):
        raise ValueError("same-reads rule did not produce the ten approved files: " + repr(set(READ_CASES) - set(same)))
    ledger["same_reads"] = {"decision": DECISION, "entries": same, "released_helper": digest(helper)}
    originals = blobs(root, baseline, STANDARDS)
    for path in STANDARDS:
        if not path_only(originals[path], changed.get(path, indexed[path]), path, compat, inventory):
            raise ValueError("standards change beyond paths: " + path)
    ledger["standards_paths"] = {path: digest(data) for path, data in originals.items()}
    problems, recovered = judge_layout(ledger, tagged, old, current, original_files)
    if problems or set(recovered) != set(accepted):
        raise ValueError("generated path-only ledger failed its own judge: " + repr(problems))
    print("Frozen proof:", len(paths), "unchanged", unchanged, "path-only", len(accepted),
          "same-reads (pending audit)", len(same), "released-helper", 1,
          "failed", len(failures), "absent", absent, "no verdict", quiet)
    if failures:
        raise ValueError("unapproved frozen differences: " + ", ".join(failures))
    source = gate_source(gate)
    if reads is None:
        print("WOULD GENERATE", GATE, LEDGER, "after a clean baseline read audit")
        return []
    # Append the table; leave all previous entries and digests byte-for-byte.
    ledger_text = index_text(LEDGER)
    ending = "\r\n" if "\r\n" in ledger_text else "\n"
    end = ledger_text.rfind("}")
    prefix = ledger_text[:end].rstrip()
    result = prefix
    for key in ("path_only", "same_reads", "standards_paths"):
        table = json.dumps(ledger[key], indent=2, ensure_ascii=False).replace("\n", ending + "  ")
        result += "," + ending + '  "' + key + '": ' + table
    result += ending + ledger_text[end:]
    assert json.loads(result) == ledger
    print("GENERATE", GATE, LEDGER)
    return [(root / GATE, source.encode("utf-8")), (root / LEDGER, result.encode("utf-8"))]


def proof(root, compat, baseline, dry_run=False):
    listing = json.loads((root / LEDGER).read_bytes())
    baseline = git(root, "rev-parse", baseline + "^{commit}").decode().strip()
    if (listing["path_only"]["baseline"], listing["path_only"]["compat"]) != (baseline, compat):
        raise ValueError("proof arguments differ from the recorded move")
    locations, problems, recovered = gate_inputs(root, listing)
    old = blobs(root, baseline, list(locations))
    counts = Counter()
    for path, destination in locations.items():
        target = root / destination
        now = target.read_bytes() if target.is_file() else None
        if path in listing["no_verdict"]:
            counts["no verdict"] += 1
        elif old[path] is None and now is None:
            counts["absent"] += 1
        elif path in recovered:
            kind = "same-reads" if path in listing.get("same_reads", {}).get("entries", {}) else "released-helper" if path == RELEASED_GATE else "path-only"
            counts[kind] += 1
        elif now is not None and old[path] is not None and normalize(now) == normalize(old[path]):
            counts["unchanged"] += 1
        else:
            counts["fail"] += 1
            print("NEEDS THE MAINTAINER", path, "non-path difference")
    for problem in problems:
        print("FAIL", problem)
    if not any("standards" in problem.lower() for problem in problems):
        print("Standards path-only:", sum((root / path).is_file() for path in STANDARDS))
    counts.setdefault("fail", 0)
    print("Frozen:", len(locations), dict(counts), "path judge problems", len(problems))
    counts["fail"] += len(problems)
    return counts


def move_plan(root, compat):
    files = names(root)
    if git(root, "diff", "--name-only", "-z") or git(root, "diff", "--cached", "--name-only", "-z"):
        raise SystemExit("start the move from a clean tracked checkout")
    if any((root / "src" / tree).exists() for tree in TREES) or (root / RECORDS).exists():
        raise SystemExit("destination exists; start from an unmoved checkout")
    if any(not (root / tree).is_dir() for tree in TREES):
        raise SystemExit("source tree missing")
    records = [name for name in files if new_path(name, compat).startswith(RECORDS + "/")]
    if not records or COMPAT not in files:
        raise SystemExit("expected Rust records or compatibility baseline missing")
    untracked = git(root, "ls-files", "--others", "--directory", "--no-empty-directory", "-z", "--", *TREES)
    if untracked:
        raise SystemExit("move roots contain untracked files (including build output): " + repr(os.fsdecode(untracked).split("\0")[:8]))
    location_map(files, compat)
    moves = [(record, new_path(record, compat)) for record in records]
    for tree in TREES:
        if tree == "advanced" and compat == "keep":
            if [p for p in files if p.startswith("advanced/compat/")] != [COMPAT]:
                raise SystemExit("the retained compatibility directory contains more than its published file")
            children = sorted({p.split("/")[1] for p in files if p.startswith("advanced/") and p != COMPAT})
            moves.extend(("advanced/" + child, "src/advanced/" + child) for child in children)
        else:
            moves.append((tree, new_path(tree, compat)))
    return files, moves


def move(root, compat, dry_run):
    files, moves = move_plan(root, compat)
    if dry_run:
        for source, target in location_map(files, compat).items():
            print("MOVE FILE", source, "->", target)
    for source, target in moves:
        print("MOVE", source, "->", target)
        if not dry_run:
            (root / target).parent.mkdir(parents=True, exist_ok=True)
            git(root, "mv", source, target)
    if compat == "keep":
        print("KEEP", COMPAT, "(sole tracked copy)")


def check_command(command, cwd, env):
    # A CREATE_NO_WINDOW child can lose inherited output on Windows when the
    # caller redirects this tool's output. Collect its diagnostics explicitly.
    result = subprocess.run(command, cwd=cwd, env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if result.stdout:
        print(result.stdout, end="", flush=True)
    result.check_returncode()


def format_workspaces(root, *, check=False):
    env = rust_environment()
    for workspace in (root / "src" / "rust", root / "src" / "advanced" / "rust"):
        print("FORMAT CHECK" if check else "FORMAT", workspace.relative_to(root).as_posix(), flush=True)
        metadata = subprocess.run(["cargo", "metadata", "--no-deps", "--locked", "--offline", "--format-version", "1"],
                                  cwd=workspace, env=env, check=True, stdout=subprocess.PIPE, creationflags=NO_WINDOW)
        manifest = json.loads(metadata.stdout)
        members = set(manifest["workspace_members"])
        packages = sorted(package["name"] for package in manifest["packages"] if package["id"] in members)
        if not packages or len(packages) != len(members):
            raise ValueError(f"incomplete formatting workspace: {workspace.relative_to(root)}")
        # Workspace-wide cargo fmt passes every target's absolute path in one
        # command. Long Windows checkouts can exceed CreateProcess's limit.
        for package in packages:
            options = ["--check"] if check else []
            check_command(["cargo", "fmt", "--package", package, *options], workspace, env)


def rewrite_plan(root, compat, baseline, reads, original_files, indexed, *, moved):
    inventory = path_inventory(original_files)
    counts = Counter()
    changes = []
    for original in original_files:
        if original in SELF or original in (COMPAT, GATE):
            continue
        name = new_path(original, compat)
        path = root / name
        data = indexed[name]
        if data is None:
            raise SystemExit("tracked file missing from index: " + name)
        if b"\0" in data:
            continue
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            continue
        result = rewrite_text(text, original, compat, inventory)
        if result != text:
            # Git stores LF. Read only actual rewrite candidates from disk so
            # checkout-specific CRLF (and mixed endings) survive unchanged.
            working = (path if moved else root / original).read_bytes()
            if working != data:
                text = working.decode("utf-8")
                result = rewrite_text(text, original, compat, inventory)
            counts[original.split("/")[0]] += 1
            print("REWRITE", name)
            changes.append((path, result.encode("utf-8")))
    changes.extend(generate_gate(root, baseline, compat, inventory, indexed, changes, reads))
    print("Rewrites:", dict(sorted(counts.items())), "total", sum(counts.values()))
    # Translation review hashes cover prose too. Surface the exact command
    # after the bilingual path patch is reviewed, without blessing stale prose.
    mapping = json.loads(indexed["scripts/ko_branch.json"])
    changed_paths = {path.relative_to(root).as_posix() for path, _ in changes}
    reviewed = sorted(english for english in mapping["documents"].values() if english in changed_paths)
    if reviewed:
        print("REVIEW TRANSLATIONS: python scripts/ko_sync.py --reviewed " + " ".join(reviewed))
    return changes, reviewed


def apply_rewrite(root, changes):
    for path, data in changes:
        path.write_bytes(data)
    format_workspaces(root)


def verify_moved_index(root, baseline, compat):
    expected, staged = {}, {}
    for record in git(root, "ls-tree", "-r", "-z", baseline).decode("utf-8").split("\0"):
        if record:
            meta, path = record.split("\t", 1)
            mode, kind, oid = meta.split()
            if kind != "blob":
                raise ValueError("unsupported tracked object in the move: " + path)
            target = new_path(path, compat)
            if target in expected:
                raise ValueError("ambiguous source path mapping: " + target)
            expected[target] = (mode, oid)
    for record in git(root, "ls-files", "--stage", "-z").decode("utf-8").split("\0"):
        if record:
            meta, path = record.split("\t", 1)
            mode, oid, stage = meta.split()
            if stage != "0":
                raise ValueError("unmerged index entry: " + path)
            staged[path] = (mode, oid)
    changed = sorted(path for path in expected.keys() | staged.keys() if expected.get(path) != staged.get(path))
    if changed:
        raise ValueError("the index differs from the pure renames of the baseline: " + ", ".join(changed[:10]))


def rewrite(root, compat, dry_run, baseline, reads):
    files = names(root)
    if any(not (root / "src" / tree).is_dir() for tree in TREES):
        raise SystemExit("run the move step first")
    legacy = root / COMPAT
    canonical = root / "src" / COMPAT
    if (legacy.is_file(), canonical.is_file()) != (compat == "keep", compat == "move"):
        raise SystemExit("compatibility choice does not match the recorded move")
    if git(root, "diff", "--name-only", "-z"):
        raise SystemExit("tracked working files differ from the index; start the rewrite from the recorded moves")
    baseline = git(root, "rev-parse", baseline + "^{commit}").decode().strip()
    original_files = names(root, baseline)
    verify_moved_index(root, baseline, compat)
    changes, _ = rewrite_plan(root, compat, baseline, reads, original_files, blobs(root, "", files), moved=True)
    if dry_run:
        print("FORMAT (dry run): cargo fmt in src/rust and src/advanced/rust")
    else:
        apply_rewrite(root, changes)


def local_env(home):
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="1")
    for name in ("HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "CODEX_HOME", "CODEX_AUTO_RESUME_HOME", "TMP", "TEMP"):
        env[name] = str(home)
    for name in ("CODEX_AR_CORE", "CODEX_AR_EDITION", "CI"):
        env.pop(name, None)
    return env


def rust_environment(env=None):
    # The test home is intentionally empty. Rustup and Cargo still need the
    # already-installed toolchain and offline crate cache in the caller's home.
    result = dict(os.environ if env is None else env, CARGO_NET_OFFLINE="true",
                  CARGO_BUILD_JOBS="1", RUSTUP_AUTO_INSTALL="0")
    for name, folder in (("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")):
        result[name] = os.environ.get(name) or str(Path.home() / folder)
    return result


def payload_lists(root, stage):
    """Stage all archive paths using the builders and offline binary stand-ins."""
    from unittest.mock import patch

    tools = root / ("scripts/build" if (root / "scripts/build/make_release.py").is_file() else "build")
    sys.path[:0] = [str(tools), str(root / "tests")]
    import make_release
    import rust_release
    from test_rust_release import stand_ins

    result = {}
    version = rust_release.version()
    runtime = make_release.runtime_keep()
    if (runtime["python"], runtime["sha256"]) != (make_release.PYTHON_VERSION, make_release.PYTHON_SHA256):
        raise ValueError("Python runtime file list does not match the release builder's pin")
    for edition in ("standard", "advanced"):
        binaries = stage / ("binaries-" + edition)
        given = stand_ins(binaries, edition)
        python = stage / ("python-" + edition)
        make_release.collect_app(python)
        if edition == "advanced":
            make_release.collect_advanced(python)
        (python / "payload/runtime").mkdir(parents=True)
        for name in runtime["files"]:
            (python / "payload/runtime" / name).touch()
        gui = binaries / "advanced" if edition == "advanced" else binaries
        gui.mkdir(exist_ok=True)
        shutil.copyfile(given["window"], gui / make_release.GUI_EXE)
        shutil.copyfile(given["launcher"], given["legacy"] / make_release.MCP_EXE)
        with patch.multiple(make_release, BUILT=binaries, RUST_BUILT=given["legacy"],
                            check_built_for_this_tree=lambda *_: None):
            make_release.collect_gui(python, edition)
        make_release.collect_launchers(python)
        make_release.declare_mcp_server(python, edition)
        rust = rust_release.stage_edition(stage / ("rust-" + edition), edition, version, **given)
        for archive in (python, rust):
            result[archive.name] = sorted(file.relative_to(archive).as_posix()
                                          for file in archive.rglob("*") if file.is_file())
    return result


def collect_payload_lists(root, home, env):
    with tempfile.TemporaryDirectory(prefix="payload-", dir=home) as stage:
        result = subprocess.run([sys.executable, str(Path(__file__).resolve()), "--checkout", str(root),
                                 "--payload-stage", stage], cwd=root, env=env, check=True,
                                stdout=subprocess.PIPE, encoding="utf-8", creationflags=NO_WINDOW)
        return json.loads(result.stdout)


def migrate(root, compat, dry_run):
    files, _ = move_plan(root, compat)
    baseline = git(root, "rev-parse", "HEAD").decode().strip()
    indexed = {new_path(path, compat): data for path, data in blobs(root, baseline, files).items()}
    if dry_run:
        move(root, compat, True)
        rewrite_plan(root, compat, baseline, None, files, indexed, moved=False)
        print("DRY RUN: no read audit, payload staging, formatter, build or test was run")
        return

    entries = measure_reads(root, compat, False)
    if any("error" in entry for entry in entries.values()):
        raise SystemExit("pre-move read audit failed")
    reads = {"baseline": baseline, "entries": entries}
    changes, reviewed = rewrite_plan(root, compat, baseline, reads, files, indexed, moved=False)
    del indexed
    cache = root / "build/cache"
    with tempfile.TemporaryDirectory(prefix="source-move-", dir=cache) as home:
        home = Path(home)
        env = local_env(home)
        tool_tests = Path(__file__).resolve().with_name("test_move_sources.py")
        check_command([sys.executable, str(tool_tests), "-f"], root, env)
        before = collect_payload_lists(root, home, env)
        if git(root, "rev-parse", "HEAD").decode().strip() != baseline:
            raise ValueError("HEAD changed during the migration preflight")
        move(root, compat, False)
        verify_moved_index(root, baseline, compat)
        apply_rewrite(root, changes)
        if reviewed:
            check_command([sys.executable, "scripts/ko_sync.py", "--reviewed", *reviewed], root, env)
        after = collect_payload_lists(root, home, env)
        for name in sorted(set(before) | set(after)):
            if before.get(name) != after.get(name):
                old, new = set(before.get(name, [])), set(after.get(name, []))
                raise ValueError(f"{name} payload differs: removed={sorted(old - new)}, added={sorted(new - old)}")
        print("PAYLOAD LISTS MATCH", {name: len(paths) for name, paths in before.items()}, flush=True)
        if proof(root, compat, baseline)["fail"]:
            raise SystemExit("frozen proof failed")
        build_env = rust_environment(env)
        for workspace in (root / "src/rust", root / "src/advanced/rust"):
            subprocess.run(["cargo", "metadata", "--locked", "--offline", "--format-version", "1"], cwd=workspace,
                           env=build_env, check=True, stdout=subprocess.DEVNULL, creationflags=NO_WINDOW)
            print("METADATA", workspace.relative_to(root).as_posix(), flush=True)
            check_command(["cargo", "check", "--locked", "--offline", "--workspace", "-j", "1"], workspace, build_env)
        env.update(PYTHONPATH=os.pathsep.join(("src", "tests", "scripts")), CODEX_AR_TREE="dev")
        check_command([sys.executable, "-m", "unittest", "-f", *STRUCTURE], root, env)
    print("VERIFIED: renames are staged; the rewrite is unstaged")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--compat", choices=("keep", "move"))
    parser.add_argument("--step", choices=("move", "rewrite", "proof", "measure", "migrate",
                                          "build-move", "build-rewrite", "build-migrate", "build-check"))
    parser.add_argument("--read-evidence", type=Path, help="baseline read-audit JSON (measure writes it, rewrite reads it)")
    parser.add_argument("--audit-case", choices=READ_CASES, help=argparse.SUPPRESS)
    parser.add_argument("--payload-stage", type=Path, help=argparse.SUPPRESS)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--baseline", help="pre-move revision for rewrite and frozen proof")
    parser.add_argument("--unmoved", type=Path, help="unmoved checkout for the build layout read proof")
    args = parser.parse_args()
    root = args.checkout.resolve()
    if Path(os.fsdecode(git(root, "rev-parse", "--show-toplevel").strip())).resolve() != root:
        parser.error("checkout must be the repository root")
    if args.audit_case:
        audit_case(root, args.audit_case)
        return 0
    if args.payload_stage:
        print(json.dumps(payload_lists(root, args.payload_stage)))
        return 0
    if args.step and args.step.startswith("build-"):
        from build_layout import run

        if args.compat == "move":
            parser.error("the build-layout step keeps the published advanced compatibility file")
        if args.step in ("build-rewrite", "build-check") and not args.baseline:
            parser.error(f"{args.step} requires --baseline from build-move")
        if args.step in ("build-migrate", "build-check") and not args.dry_run and not args.unmoved:
            parser.error(f"{args.step} requires --unmoved for the read proof")
        return run(root, args.step, args.dry_run, args.baseline, args.unmoved)
    if not args.step or not args.compat:
        parser.error("--step and --compat are required")
    if args.step == "migrate":
        migrate(root, args.compat, args.dry_run)
        return 0
    if args.step == "measure":
        if not args.read_evidence or (root / "src/advanced").exists():
            parser.error("measure requires the pre-move checkout and --read-evidence")
        if git(root, "diff", "--name-only", "-z") or git(root, "diff", "--cached", "--name-only", "-z"):
            parser.error("measure requires a clean tracked pre-move checkout")
        baseline = git(root, "rev-parse", "HEAD").decode().strip()
        entries = measure_reads(root, args.compat, False)
        if any("error" in entry for entry in entries.values()):
            raise SystemExit("pre-move read audit failed; no evidence was written")
        args.read_evidence.write_text(json.dumps({"baseline": baseline, "entries": entries}, indent=2), encoding="utf-8")
        return 0
    if args.step == "move":
        move(root, args.compat, args.dry_run)
    elif args.step == "rewrite":
        if not args.baseline or not args.read_evidence:
            parser.error("rewrite requires --baseline and --read-evidence from measure")
        rewrite(root, args.compat, args.dry_run, args.baseline, json.loads(args.read_evidence.read_bytes()))
    else:
        if not args.baseline:
            parser.error("proof requires --baseline (the pre-move revision)")
        counts = proof(root, args.compat, args.baseline, args.dry_run)
        return int(bool(counts["fail"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
