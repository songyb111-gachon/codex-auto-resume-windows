"""Prepare the source layout migration in two separately reviewable steps.

Run from a clean release checkout, with an explicit compatibility decision:
  python scripts/move_sources.py --checkout . --compat keep --step move --dry-run
  python scripts/move_sources.py --checkout . --compat keep --step move
  # Record the renames, then review and run --step rewrite.

The rewrite is a candidate patch. Historical references, installed paths and
computed paths need review; --step proof checks the frozen bytes independently.
"""
from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import shutil
import subprocess


TREES = ("advanced", "gui", "rust")
RECORDS = "docs/rust"
COMPAT = "advanced/compat/codex_compat_advanced.json"
TAG = "v0.6.26"
SELF = {"scripts/move_sources.py", "scripts/test_move_sources.py", "MOVE-REPORT.md",
        "tests/tag_amendments.json"}
REVIEW_ONLY = {
    "tests/test_tag_amendments.py": "maintainer must approve the amendment policy and map old tag paths",
    "tests/rustdiff/advledger_s72a.py": "archive and list a supplied historical tag, including prefix lengths",
    "tests/rustdiff/advledger_s72d.py": "read a supplied tag with git show",
    "tests/rustdiff/advledger_s72e1.py": "list a supplied historical tag",
    "tests/rustdiff/advledger_s72e2.py": "list v0.6.26 paths",
    "tests/rustdiff/diffs_stdfix_launcher.py": "compile sources from the old reference tag",
}
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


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


def new_path(name):
    first, _, rest = name.partition("/")
    if first == "rust" and "/" not in rest and rest.endswith(".md"):
        return RECORDS + "/" + rest
    return "src/" + name if first in TREES else name


def old_path(name):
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
QUALIFIED = re.compile(r"(?<![\w./\\-])(?:advanced|gui|rust)(?:/|\\{1,2})(?:[\w.@+*-]+(?:/|\\{1,2})?)*")
ROOT_JOIN = re.compile(r"(?P<base>\b(?:ROOT|REPO|REPOSITORY|root|repo|repository|checkout|tree)\s*/\s*)(?P<q>['\"])(?P<tree>advanced|gui|rust)(?P=q)")
ROOT_PS = re.compile(r"(?i)(Join-Path\s+(?:\$Root|\(Get-Location\)\.Path)\s+)(['\"])(advanced|gui|rust)\2")
ROOT_PARENTS = re.compile(r"(Path\(__file__\)\.resolve\(\)\.parents\[)(\d+)(\])")
BARE_SHELL = re.compile(r"(?P<pre>\bcd\s+|working-directory:\s*|workspace:\s*\[)(?P<tree>rust|advanced|gui)(?=[\s,\];)&]|$)")
BRANCH_LINK = re.compile(r"(https://github\.com/[^/\s]+/codex-auto-resume-windows/(?:blob|tree)/(?:main|dev)/)((?:rust|advanced|gui)/[\w./-]*)")
ROOT_RECORD = re.compile(r"(\b(?:ROOT|REPO|root|repo|tree)\s*/\s*)(['\"])rust\2(\s*/\s*)(['\"])([\w-]+\.md)\4")
ROOT_METHOD = re.compile(r"(\b(?:ROOT|REPO|root|repo|tree)\.(?:joinpath|glob|rglob)\(\s*)(['\"])(advanced|gui|rust)\2")
CARGO_ANCESTOR = re.compile(r'(env!\("CARGO_MANIFEST_DIR"\)\)\s*\.ancestors\(\)\s*\.nth\()(\d+)(\))')


def path_rewrite(text, file, compat, inventory):
    """Rewrite repository paths, retaining original whitespace and line endings."""
    moved_file = new_path(file)
    old_dir = posixpath.dirname(file)
    new_dir = posixpath.dirname(moved_file)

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
                    destination = new_path(base)
                    break
        target = posixpath.normpath(posixpath.join(base, spelling))
        if target not in inventory:
            return token
        result = posixpath.relpath(new_path(target), destination or ".")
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
        return new_path(path).replace("/", separator)

    # Resolve relative references first and don't match their inner components.
    text = QUALIFIED.sub(qualified, text)
    text = BRANCH_LINK.sub(lambda m: m[1] + new_path(m[2]), text)
    # Interpolated repository roots and the explicitly published main URL.
    text = re.sub(r'(\$\{?repo\}?|\$work/(?:with|without|twice)|\$third|\$folder|\}\}|\{0\})/(advanced|rust|gui)(?=/|["\s])',
                  r'\1/src/\2', text)
    # New consumers read the new location in both cases. The keep variant
    # additionally publishes the old file for consumers already released.
    text = text.replace("/main/" + COMPAT, "/main/" + new_path(COMPAT))
    text = ROOT_RECORD.sub(lambda m: m[1] + m[2] + RECORDS + m[2] + m[3] + m[4] + m[5] + m[4]
                           if "rust/" + m[5] in inventory else m[0], text)
    text = ROOT_JOIN.sub(lambda m: m["base"] + m["q"] + "src" + m["q"] + " / " + m["q"] + m["tree"] + m["q"], text)
    text = ROOT_METHOD.sub(lambda m: m[1] + m[2] + "src/" + m[3] + m[2], text)
    text = ROOT_PS.sub(lambda m: m[1] + m[2] + "src/" + m[3] + m[2], text)
    if file.endswith((".sh", ".yml", ".yaml", ".md")):
        text = BARE_SHELL.sub(lambda m: m["pre"] + "src/" + m["tree"], text)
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
    if file.endswith(".rs") and file != moved_file:
        for parent in PurePosixPath(file).parents:
            if str(parent / "Cargo.toml") in inventory:
                depth = len(parent.parts)
                text = CARGO_ANCESTOR.sub(lambda m: m[1] + str(depth + 1) + m[3] if int(m[2]) == depth else m[0], text)
                break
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

    if file == "build/make_release.py":
        replace('APP_TREES = ("src",', 'APP_TREES = ("src/codex_auto_resume",')
        replace('for name in APP_FILES:', 'for name in (*APP_FILES, "src/auto_resume.py"):')
        replace('if not source.is_dir():\n            continue', 'if not source.is_dir():\n            raise SystemExit("missing required application tree: %s" % tree)')
    elif file == "tests/srcscan.py":
        replace('if name))', 'if name and not name.startswith(("src/advanced/", "src/rust/", "src/gui/"))))')
        replace('if "__pycache__" not in path.parts)', 'if "__pycache__" not in path.parts\n                  and path.relative_to(SRC).parts[0] not in ("advanced", "rust", "gui"))')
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
    elif file == "tests/guiscan.py":
        replace('if not HOST_MANIFEST.is_file():\n        return ()',
                'if not HOST_MANIFEST.is_file():\n        raise ScanError("missing host source manifest")')
        replace('"--", "gui"', '"--", "src/gui"')
    elif file == "tests/rustscan.py":
        replace('"standard": "rust"', '"standard": "src/rust"')
        replace('found |= {rel for rel in self.overrides if rel.startswith(folder + "/src/") and rel.endswith(".rs")}\n        return sorted(found)',
                'found |= {rel for rel in self.overrides if rel.startswith(folder + "/src/") and rel.endswith(".rs")}\n        if not found:\n            raise ScanError("no Rust source under %s/src" % folder)\n        return sorted(found)')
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
    return text


def path_inventory(files):
    files = set(files)
    result = set(files)
    for file in files:
        result.update(str(parent) for parent in PurePosixPath(file).parents)
    return result


def path_only(original, moved, file, compat, inventory):
    """Reverse the exact rule-produced edits and compare every byte with the baseline.

    The baseline must itself be authenticated (tag blob or recorded digest).
    Deriving the inverse from it avoids treating an existing src/gui spelling as
    an inserted prefix. Any additional edit, including a comment, fails.
    """
    from difflib import SequenceMatcher

    original = normalize(original)
    moved = normalize(moved)
    expected = path_rewrite(original.decode("utf-8"), file, compat, inventory).encode("utf-8")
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
        if isinstance(entry, dict) and entry.get("sha256") == digest(original):
            return original, section
    return None, "baseline differs from tag and has no matching approved digest"


def proof(root, compat, baseline, dry_run=False):
    inventory = path_inventory(names(root, baseline))
    tagged = [p for p in names(root, TAG) if p.startswith(("tests/", "advanced/tests/")) and not p.startswith("tests/rustdiff/")]
    ledger = json.loads(git(root, "show", baseline + ":tests/tag_amendments.json"))
    tag_data = blobs(root, TAG, tagged)
    baseline_data = blobs(root, baseline, tagged)
    changed = set(git(root, "diff", "--name-only", "-z").decode("utf-8").split("\0"))
    counts = Counter()
    modules = Counter()
    for path in tagged:
        tag_bytes = tag_data[path]
        try:
            source = (baseline_data[path] or tag_bytes).decode("utf-8")
        except UnicodeDecodeError:
            continue
        transformed = path_rewrite(source, path, compat, inventory)
        if (semantic_rewrite(transformed, path) == source
                and new_path(path) not in changed
                and not re.search(r'\b(?:advanced|gui|rust)[/\\]|[\'"](?:advanced|gui|rust)[\'"]', source)):
            continue
        is_module = PurePosixPath(path).name.startswith("test_") and path.endswith(".py")
        counts["path candidates"] += 1
        modules["path candidates"] += int(is_module)
        original, reason = authenticated(path, tag_bytes, ledger, baseline_data[path])
        destination = root / new_path(path)
        if original is not None and (dry_run or destination.is_file()):
            if dry_run:
                data = semantic_rewrite(path_rewrite(original.decode("utf-8"), path, compat, inventory), path).encode("utf-8")
            else:
                data = destination.read_bytes()
            if path_only(original, data, path, compat, inventory):
                counts["pass " + reason] += 1
                modules["pass " + reason] += int(is_module)
                continue
            reason = "additional edits beyond path rules"
        elif original is not None:
            reason = "moved file missing"
        counts["fail"] += 1
        modules["fail"] += int(is_module)
        print("FAIL", path, reason)
    print("Frozen:", len(tagged), dict(counts))
    print("Test modules:", sum(PurePosixPath(p).name.startswith("test_") and p.endswith(".py") for p in tagged), dict(modules))
    return counts


def move(root, compat, dry_run):
    files = names(root)
    if git(root, "diff", "--name-only", "-z") or git(root, "diff", "--cached", "--name-only", "-z"):
        raise SystemExit("start the move from a clean tracked checkout")
    if any((root / "src" / tree).exists() for tree in TREES) or (root / RECORDS).exists():
        raise SystemExit("destination exists; start from an unmoved checkout")
    if any(not (root / tree).is_dir() for tree in TREES):
        raise SystemExit("source tree missing")
    records = [name for name in files if new_path(name).startswith(RECORDS + "/")]
    if not records or COMPAT not in files:
        raise SystemExit("expected Rust records or compatibility baseline missing")
    if dry_run:
        for name in files:
            if new_path(name) != name:
                print("MOVE FILE", name, "->", new_path(name))
    for source, target in [(record, new_path(record)) for record in records] + [(tree, new_path(tree)) for tree in TREES]:
        print("MOVE", source, "->", target)
        if not dry_run:
            (root / target).parent.mkdir(parents=True, exist_ok=True)
            git(root, "mv", source, target)
    if compat == "keep":
        print("COPY", new_path(COMPAT), "->", COMPAT)
        if not dry_run:
            (root / COMPAT).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(root / new_path(COMPAT), root / COMPAT)
            git(root, "add", "--", COMPAT)


def rewrite(root, compat, dry_run):
    files = names(root)
    if any(not (root / "src" / tree).is_dir() for tree in TREES):
        raise SystemExit("run the move step first")
    legacy = root / COMPAT
    canonical = root / new_path(COMPAT)
    if not canonical.is_file() or legacy.is_file() != (compat == "keep"):
        raise SystemExit("compatibility choice does not match the recorded move")
    if compat == "keep" and legacy.read_bytes() != canonical.read_bytes():
        raise SystemExit("the retained compatibility copy differs from its canonical data")
    if git(root, "diff", "--name-only", "-z"):
        raise SystemExit("tracked working files differ from the index; start the rewrite from the recorded moves")
    inventory = path_inventory(old_path(name) for name in files)
    counts = Counter()
    changes = []
    indexed = blobs(root, "", files)
    for name in files:
        original = old_path(name)
        if original in SELF or original == COMPAT:
            continue
        if original in REVIEW_ONLY:
            print("REVIEW", name, "-", REVIEW_ONLY[original])
            continue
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
        result = semantic_rewrite(path_rewrite(text, original, compat, inventory), original)
        if result != text:
            # Git stores LF. Read only actual rewrite candidates from disk so
            # checkout-specific CRLF (and mixed endings) survive unchanged.
            working = path.read_bytes()
            if working != data:
                text = working.decode("utf-8")
                result = semantic_rewrite(path_rewrite(text, original, compat, inventory), original)
            counts[original.split("/")[0]] += 1
            print("REWRITE", name)
            changes.append((path, result.encode("utf-8")))
    if not dry_run:
        for path, data in changes:
            path.write_bytes(data)
    print("Rewrites:", dict(sorted(counts.items())), "total", sum(counts.values()))
    # Translation review hashes cover prose too. Surface the exact command
    # after the bilingual path patch is reviewed, without blessing stale prose.
    mapping = json.loads(indexed["scripts/ko_branch.json"])
    changed_paths = {path.relative_to(root).as_posix() for path, _ in changes}
    reviewed = sorted(english for english in mapping["documents"].values() if english in changed_paths)
    if reviewed:
        print("REVIEW TRANSLATIONS: python scripts/ko_sync.py --reviewed " + " ".join(reviewed))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--compat", required=True, choices=("keep", "move"))
    parser.add_argument("--step", required=True, choices=("move", "rewrite", "proof"))
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--baseline", help="pre-move revision for frozen proof")
    args = parser.parse_args()
    root = args.checkout.resolve()
    if Path(os.fsdecode(git(root, "rev-parse", "--show-toplevel").strip())).resolve() != root:
        parser.error("checkout must be the repository root")
    if args.step == "move":
        move(root, args.compat, args.dry_run)
    elif args.step == "rewrite":
        rewrite(root, args.compat, args.dry_run)
    else:
        if not args.baseline:
            parser.error("proof requires --baseline (the pre-move revision)")
        counts = proof(root, args.compat, args.baseline, args.dry_run)
        return int(bool(counts["fail"]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
