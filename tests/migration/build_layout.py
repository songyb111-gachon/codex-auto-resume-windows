"""Plan the tracked build-source relocation while keeping build outputs in build/."""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile

import source_layout_move as layout


SETUP = {"setup": "window", "install": "python", "rust_install": "rust"}
SOURCE_ROOT = "scripts/build"
INSTALLERS = ("build/setup/", "build/install/", "build/rust_install/")
TOOLING = "tests/migration/"
EVIDENCE = "build/cache/build-layout-baseline.json"
PATH_SEP = r"[/\\]+"
PATH_TEXT = re.compile(r'''build[/\\]|["']build["']|PYTHONPATH[^\r\n]*build''')


def destination(name):
    if not name.startswith("build/"):
        return name
    head, _, tail = name.removeprefix("build/").partition("/")
    if head in SETUP:
        return "src/setup/" + SETUP[head] + ("/" + tail if tail else "")
    return SOURCE_ROOT + "/" + name.removeprefix("build/")


class Rules:
    def __init__(self, files):
        self.files = set(files)
        self.moves = {name: destination(name) for name in sorted(files) if name.startswith("build/")}
        if not self.moves or not all(any(name.startswith(prefix) for name in self.moves) for prefix in INSTALLERS):
            raise ValueError("expected tracked build tools and all three installer roots")
        outputs = {"cache", "stage", "dist", "advanced"}
        if any(name.split("/")[1] in outputs or name.endswith((".exe", ".stamp", ".VersionInfo.cs"))
               for name in self.moves):
            raise ValueError("tracked build output requires review")
        if self.files.intersection(self.moves.values()):
            raise ValueError("a layout destination already exists in the baseline")
        inventory = layout.path_inventory(self.moves)
        self.roots = {name.split("/")[1] for name in inventory if name.startswith("build/")}
        self.inventory = {name.rstrip("/") for name in inventory if name.startswith("build/")}
        first = "|".join(re.escape(name) for name in sorted(self.roots, key=lambda name: (-len(name), name)))
        self.literal = re.compile(
            rf"(?<![\w/-])(?P<leading>{PATH_SEP}(?=\.\.)|)(?P<relative>(?:\.\.{PATH_SEP})+|\.{PATH_SEP}|)(?P<path>build{PATH_SEP}"
            rf"(?:{first})(?:{PATH_SEP}[\w.-]+)*)(?![\w.-])")
        self.parts = re.compile(
            r'''(?P<q>["'])build(?P=q)(?P<join>\s*(?:/|,)\s*)(?P=q)(?P<head>[\w.-]+)(?P=q)''')
        self.rust_parts = re.compile(r'\.join\("build"\)(?P<space>\s*)\.join\("(?P<head>[\w.-]+)"\)')
        self.escaped_command = re.compile(r'(?P<prefix>\\\./)build/(?P<file>[\w/-]+\\\.[\w-]+)')

    def rewrite(self, name, text):
        if name.startswith((*INSTALLERS, TOOLING, "assets/")) or name in {
                "scripts/move_sources.py", "tests/tag_amendments.json", "MOVE-REPORT.md"}:
            return text
        if name not in self.moves and name != "tests/srcscan.py" and not PATH_TEXT.search(text):
            return text

        def literal(match):
            part = re.sub(PATH_SEP, "/", match["path"])
            if part not in self.inventory:
                return match[0]
            target = destination(part)
            relative = re.sub(PATH_SEP, "/", match["relative"])
            if relative.startswith("../") and name in self.moves:
                parent = posixpath.dirname(name)
                source = posixpath.normpath(posixpath.join(parent, relative + part))
                if source != part:
                    return match[0]
                target = posixpath.relpath(target, posixpath.dirname(self.moves[name]))
            else:
                target = relative + target
            separator = re.search(PATH_SEP, match["path"])[0]
            return match["leading"] + target.replace("/", separator)

        def parts(match):
            part = "build/" + match["head"]
            if part not in self.inventory:
                return match[0]
            return match["join"].join(match["q"] + atom + match["q"] for atom in destination(part).split("/"))

        def rust_parts(match):
            part = "build/" + match["head"]
            if part not in self.inventory:
                return match[0]
            return match["space"].join(f'.join("{atom}")' for atom in destination(part).split("/"))

        def escaped_command(match):
            source = "build/" + match["file"].replace(r"\.", ".")
            if source not in self.inventory:
                return match[0]
            target = destination(source)
            return match["prefix"] + target.replace(".", r"\.")

        import_aliases = {
            match[1] for match in re.finditer(
                r'''(?m)^[ \t]*(\w+)\s*=\s*str\([^\r\n]+? / ["']build["']\)[ \t]*(?:#[^\r\n]*)?\r?$''', text)
            if re.search(rf"sys\.path\.(?:insert|append)\([^\r\n]*\b{match[1]}\s*\)", text)
        }
        import_loops = {
            match[1] for match in re.finditer(
                r'''(?m)^[ \t]*for (\w+) in [^\r\n]*["']build["'][^\r\n]*:\r?$''', text)
            if re.search(rf"sys\.path\.(?:insert|append)\([^\r\n]*\b{match[1]}\s*\)*[ \t]*\)",
                         text[match.end():])
        }
        lines = []
        for line in text.splitlines(keepends=True):
            # Released blob lookups and an archive's internal names use the
            # physical path of that release. Current source paths use the map.
            if not re.search(r'''(?:\bmain|\bv\d[^\s"']*|%s|["']):build[/\\]''', line):
                line = self.escaped_command.sub(escaped_command, line)
                line = self.literal.sub(literal, line)
                line = self.parts.sub(parts, line)
            alias = re.match(r"\s*(\w+)\s*=", line)
            loop = re.match(r"\s*for (\w+) in ", line)
            if ((re.search(r"\bsys\.path\b|\bPYTHONPATH\b", line)
                 or alias and alias[1] in import_aliases or loop and loop[1] in import_loops)
                    and "released.ROOT" not in line):
                line = re.sub(r'''(?<!["']scripts["'])(\s/\s)(["'])build\2''', r'\1\2scripts\2\1\2build\2', line)
                if "PYTHONPATH" in line:
                    line = re.sub(r'(?<=[;:])build(?=[;:\s"\'])', SOURCE_ROOT, line)
            if re.search(r'''(?:/\s*"build"\)\.(?:rglob|glob)\("\*\.p(?:y|s1)"\))''', line):
                line = line.replace('/ "build").', '/ "scripts" / "build").')
            lines.append(line)
        text = "".join(lines)
        if name.endswith(".rs"):
            text = self.rust_parts.sub(rust_parts, text)
        if name in self.moves and name.endswith(".py"):
            text = python_climbs(name, self.moves[name], text)
        if name == "build/make_gui.ps1":
            text = replace_once(text, "{ $Root = Split-Path -Parent $PSScriptRoot }",
                                "{ $Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot) }")
        text = scope_rules(name, text)
        if name in {".gitignore", ".codexignore"}:
            text = output_ignore(text)
        return text


def replace_once(text, before, after):
    if "\r\n" in text:
        before, after = before.replace("\n", "\r\n"), after.replace("\n", "\r\n")
    if text.count(before) != 1:
        raise ValueError(f"expected one build-layout anchor: {before!r}")
    return text.replace(before, after)


def python_climbs(before, after, text):
    """Keep counted climbs anchored to the same source folder after relocation."""
    file = r"Path\(__file__\)(?:\.resolve\(\)|\.absolute\(\))?"
    base = file + (r"|SELF" if re.search(r"(?m)^SELF = " + file, text) else "")
    climb = re.compile(rf"(?P<base>{base})(?:\.parents\[(?P<index>\d+)\]|(?P<chain>(?:\.parent\b){{2,}}))")

    def rewrite(match):
        count = int(match["index"]) + 1 if match["index"] is not None else match["chain"].count(".parent")
        old_parts = before.split("/")
        new_parts = after.split("/")
        if count >= len(old_parts):
            depth = count + len(new_parts) - len(old_parts)
        else:
            parts = old_parts[:-count]
            anchor = SOURCE_ROOT if parts == ["build"] else destination("/".join(parts))
            prefix = anchor.split("/")
            if new_parts[:len(prefix)] != prefix:
                raise ValueError(f"{before}: climbed source folder is no longer an ancestor: {anchor}")
            depth = len(new_parts) - len(prefix)
        return match[0] if count == depth else f'{match["base"]}.parents[{depth - 1}]'

    return climb.sub(rewrite, text)


def scope_rules(name, text):
    if name == "build/make_release.py":
        return replace_once(text, '    if path.as_posix() in NOT_SHIPPED:',
                            '    if path.parts[:2] == ("scripts", "build") or path.as_posix() in NOT_SHIPPED:')
    if name == "build/runtime_keep.py":
        return replace_once(text, 'BUILD = ROOT / "build"', 'BUILD = ROOT / "scripts" / "build"')
    if name == "build/make_screenshots.py":
        return replace_once(text, '{"advanced", "gui", "rust"} if Path(folder)',
                            '{"advanced", "gui", "rust", "setup"} if Path(folder)')
    if name == "tests/rustdiff/reach.py":
        return replace_once(text, '("advanced/", "gui/", "rust/")', '("advanced/", "gui/", "rust/", "setup/")')
    if name == "tests/srcscan.py":
        return replace_once(text, '"src/rust/", "src/gui/"', '"src/rust/", "src/gui/", "src/setup/"')
    if name == "tests/test_privacy_claims.py":
        return replace_once(text, 'for name in listing.split() if (ROOT / name).is_file()]',
                            'for name in listing.split()\n'
                            '            if (pattern not in ("scripts/*", "scripts/*.py") or not name.startswith("scripts/build/"))\n'
                            '            and (ROOT / name).is_file()]')
    if name == "tests/test_surface_properties.py":
        return replace_once(text, 'names.extend(listing.stdout.splitlines())',
                            'names.extend(name for name in listing.stdout.splitlines()\n'
                            '                     if not name.startswith("scripts/build/"))')
    if name == "tests/test_unread_keys_removed.py":
        return replace_once(text, 'and "__pycache__" not in path.parts]',
                            'and "__pycache__" not in path.parts\n'
                            '                      and not path.is_relative_to(ROOT / "scripts" / "build")]')
    if name == "tests/test_edition.py":
        return replace_once(text, 'encoding="utf-8").stdout.splitlines()]',
                            'encoding="utf-8").stdout.splitlines()\n'
                            '                   if not name.startswith("scripts/build/")]')
    if name == "tests/test_no_console_windows.py":
        return replace_once(text, 'if name))\n\n\ndef _advanced_trees',
                            'if name and not name.startswith("scripts/build/")))\n\n\ndef _advanced_trees')
    if name == "tests/test_rust_oldproof.py":
        return replace_once(text, 'V0615: "src/setup/python/install.ps1"',
                            'V0615: "build/install/install.ps1"')
    if name in {"tests/test_gui_window_corner.py", "tests/test_private_release.py", "tests/test_rust_lanes.py"}:
        child = "script" if name == "tests/test_rust_lanes.py" else "name"
        return replace_once(text, f'ROOT / "build" / {child}', f'ROOT / "scripts" / "build" / {child}')
    if name == "tests/test_guiscan.py":
        return replace_once(text, 'for folder in ("tests", "build"):', 'for folder in ("tests", "scripts/build"):')
    if name == "tests/test_release_rust_payload.py":
        return replace_once(text, '            (work / "build" / "advanced").mkdir(parents=True)',
                            '            (work / "build" / "advanced").mkdir(parents=True)\n'
                            '            (work / "scripts" / "build").mkdir(parents=True)')
    if name == "tests/test_edition_build.py":
        return replace_once(
            text, '    skip = shutil.ignore_patterns("__pycache__", "*.pyc")\n    for tree in builder.APP_TREES:',
            '    ignored = shutil.ignore_patterns("__pycache__", "*.pyc")\n\n'
            '    def skip(folder, names):\n'
            '        skipped = ignored(folder, names)\n'
            '        if Path(folder) == ROOT / "scripts":\n'
            '            skipped.add("build")\n'
            '        return skipped\n\n'
            '    for tree in builder.APP_TREES:')
    if name == "tests/test_pinned_stills.py":
        anchor = 'ROOT / "build" / ("%s.py" % module)'
        if text.count(anchor) != 2:
            raise ValueError(f"{name}: expected two computed build-tool reads")
        return text.replace(anchor, 'ROOT / "scripts" / "build" / ("%s.py" % module)')
    if name == "src/advanced/tests/test_advanced_page_standard.py":
        text = replace_once(text, '(bare / "build").mkdir()',
                            '(bare / "scripts" / "build").mkdir(parents=True)')
        return replace_once(text, 'self.root / "build" / name, bare / "build" / name',
                            'self.root / "scripts" / "build" / name, bare / "scripts" / "build" / name')
    if name == "tests/test_tooling_round2.py":
        text = replace_once(text, '"build/" + path.name', '"scripts/build/" + path.name')
        text = replace_once(text, '(ROOT / "build").glob("community_*.py")',
                            '(ROOT / "scripts" / "build").glob("community_*.py")')
        text = replace_once(text, 'for folder in ("build", "scripts")',
                            'for folder in ("scripts/build", "scripts")')
        # The first-stage fixture already uses src/gui on the release tip.
        text = re.sub(r'(?<!src/)gui/([AB]\.cs)\b', r'src/gui/\1', text)
        return replace_once(text, 'self.assertIn("build/*.stamp", (ROOT / ".gitignore").read_text(encoding="utf-8"))',
                            'self.assertIn("/build/", (ROOT / ".gitignore").read_text(encoding="utf-8").splitlines())')
    if name == "tests/test_build_tooling_audit.py":
        return replace_once(text, '"scripts/build/step.py"', '"scripts/example/build/step.py"')
    if name == "tests/test_workflow_privilege.py":
        text = replace_once(
            text, '        self.assertEqual(runs, ["python scripts/build/community_check.py"])',
            '        self.assertEqual(runs, [])\n'
            '        judge = self.source[self.source.index("- name: Judge the report"):]\n'
            '        command = judge.split("run: |", 1)[1].strip().splitlines()\n'
            '        self.assertEqual([line.strip() for line in command], [\n'
            '            \'tool="scripts/build/community_check.py"\',\n'
            '            \'if [ ! -f "$tool" ]; then tool="build/community_check.py"; fi\',\n'
            '            \'python "$tool"\',\n'
            '        ])')
        return replace_once(
            text, '                    self.assertRegex(block, r"run: python build/community_file\\.py (unseen|choose|plan) --queue ")',
            '                    command = block.split("run: |", 1)[1].strip().splitlines()\n'
            '                    self.assertEqual(len(command), 3)\n'
            '                    self.assertEqual(command[0].strip(), \'tool="scripts/build/community_file.py"\')\n'
            '                    self.assertEqual(command[1].strip(),\n'
            '                                     \'if [ ! -f "$tool" ]; then tool="build/community_file.py"; fi\')\n'
            '                    self.assertRegex(command[2].strip(), r\'^python "\\$tool" (unseen|choose|plan) --queue \')')
    if name in {".github/workflows/community-file.yml", ".github/workflows/community-report.yml"}:
        # The job explicitly checks out main, which may still have the older layout.
        def run(match):
            pad, command, args = match.groups()
            eol = "\r\n" if "\r\n" in text else "\n"
            return (pad + "run: |" + eol + pad + f'  tool="scripts/build/{command}"' + eol
                    + pad + f'  if [ ! -f "$tool" ]; then tool="build/{command}"; fi' + eol
                    + pad + '  python "$tool"' + args)

        expected = 3 if name.endswith("community-file.yml") else 1
        replaced, matches = re.subn(r'(?m)^( +)run: python scripts/build/(community_\w+\.py)([^\r\n]*)(?=\r?$)',
                                    run, text)
        if matches != expected:
            raise ValueError(f"{name}: expected {expected} community tool invocations, found {matches}")
        return replaced
    return text


def output_ignore(text):
    patterns = ("build/cache/", "build/stage/", "build/dist/", "build/advanced/", "build/*.exe",
                "build/*.VersionInfo.cs", "build/*.stamp")
    if not all(pattern in text.splitlines() for pattern in patterns[:3]):
        raise ValueError("build ignore rules changed before relocation")
    output = []
    for line in text.splitlines(keepends=True):
        plain = line.rstrip("\r\n")
        if plain == patterns[0]:
            output.append("/build/" + line[len(plain):])
        elif plain not in patterns and not plain.startswith(("# Both small executables", "# binary is not source",
                                                             "# Their version resources", "# The stamp make_gui",
                                                             "# The advanced edition's settings window")):
            output.append(line)
    return "".join(output)


@dataclass(frozen=True)
class Edit:
    original: str
    target: str
    data: bytes


def plan(root, rules, *, moved):
    listed = subprocess.run(["git", "-C", str(root), "grep", "-I", "-l", "-z", "-F", "build", "--"],
                            capture_output=True, creationflags=layout.NO_WINDOW)
    if listed.returncode not in (0, 1):
        raise ValueError("cannot find build references: " + listed.stderr.decode("utf-8", "replace"))
    hits = set(listed.stdout.decode("utf-8").split("\0"))
    changes = []
    for name in sorted(rules.files):
        new = rules.moves.get(name, name)
        location = new if moved else name
        if location not in hits and name not in rules.moves and name != "tests/srcscan.py":
            continue
        data = (root / location).read_bytes()
        if b"\0" in data:
            continue
        try:
            source = data.decode("utf-8")
        except UnicodeDecodeError:
            continue
        changed = rules.rewrite(name, source).encode("utf-8")
        if changed != data:
            changes.append(Edit(name, new, changed))
    srcscan = next((edit for edit in changes if edit.original == "tests/srcscan.py"), None)
    if srcscan is not None:
        helper = "tests/test_released_calls.py"
        data = (root / helper).read_bytes()
        old_digest = layout.digest((root / srcscan.original).read_bytes())
        if data.count(old_digest.encode()) != 1 or any(edit.original == helper for edit in changes):
            raise ValueError("the v0.6.10 srcscan digest anchor changed")
        changed = data.replace(old_digest.encode(), layout.digest(srcscan.data).encode())
        changes.append(Edit(helper, helper, changed))
    return changes


def renames(root, rules, dry_run):
    for name, target in rules.moves.items():
        if not (root / name).is_file() or (root / target).exists():
            raise ValueError(f"cannot relocate {name} to {target}")
    for name, target in rules.moves.items():
        print("MOVE", name, "->", target)
        if not dry_run:
            (root / target).parent.mkdir(parents=True, exist_ok=True)
            layout.git(root, "mv", "--", name, target)


def verify_index(root, revision, rules):
    expected = {}
    for line in layout.git(root, "ls-tree", "-rz", revision).decode("utf-8").split("\0"):
        if line:
            info, path = line.split("\t", 1)
            mode, kind, oid = info.split()
            if kind != "blob":
                raise ValueError("unsupported non-file in baseline: " + path)
            expected[rules.moves.get(path, path)] = (mode, oid, "0")
    actual = {}
    for line in layout.git(root, "ls-files", "--stage", "-z").decode("utf-8").split("\0"):
        if line:
            info, path = line.split("\t", 1)
            actual[path] = tuple(info.split())
    if actual != expected:
        different = sorted(name for name in actual.keys() | expected.keys() if expected.get(name) != actual.get(name))
        raise ValueError("the index differs from the pure build renames: " + ", ".join(different[:15]))


def build_stage_files(root, stage):
    """Collect the archive list and the exact source-backed installer entries."""
    tracked = set(layout.names(root))
    reads = set()

    def read(event, args):
        if event != "open" or not isinstance(args[0], (str, bytes)) or args[2] & (os.O_WRONLY | os.O_RDWR):
            return
        caller = sys._getframe(1).f_globals.get("__name__", "")
        if caller.startswith(("_frozen_importlib", "importlib.")):
            return
        try:
            name = Path(os.fsdecode(args[0])).absolute().relative_to(root).as_posix()
        except ValueError:
            return
        if name in tracked:
            reads.add(name)

    sys.addaudithook(read)
    listing = layout.payload_lists(root, stage)
    sources = ("Install.cmd", "Uninstall.cmd", "README.txt", "install/install.ps1", "payload/app/.mcp.json")
    shipped = {}
    for shape, names in listing.items():
        shipped[shape] = {name: hashlib.sha256((stage / shape / name).read_bytes()).hexdigest()
                          for name in sources if name in names}
        for name in sources:
            if name != "README.txt" and name not in shipped[shape]:
                raise ValueError(f"{shape} does not stage {name}")
    return {"paths": listing, "build_bytes": shipped, "reads": sorted(reads)}


def collect(root):
    cache = root / "build/cache"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="archive-layout-", dir=cache) as folder:
        command = [sys.executable, str(Path(__file__).resolve()), "--collect", str(root), folder]
        result = subprocess.run(command, cwd=root, env=layout.local_env(Path(folder)), check=True,
                                stdout=subprocess.PIPE, encoding="utf-8", creationflags=layout.NO_WINDOW)
        return json.loads(result.stdout)


def report_changes(changes):
    for edit in changes:
        print("REWRITE", edit.target)
    print("Rewrite files", len(changes))


def installer_digests(root, names, moves=None):
    return {name: hashlib.sha256((root / (moves or {}).get(name, name)).read_bytes()).hexdigest()
            for name in names if name.startswith(INSTALLERS)}


def verify_archives(root, rules, before):
    if installer_digests(root, rules.moves, rules.moves) != before["installer_bytes"]:
        raise ValueError("installer source bytes changed during relocation")
    current = collect(root)
    original = before["archives"]
    inverse = {new: old for old, new in rules.moves.items()}
    current["reads"] = sorted(inverse.get(name, name) for name in current["reads"])
    for key in ("paths", "build_bytes", "reads"):
        if current[key] != original[key]:
            if key == "reads":
                missing = sorted(set(original[key]) - set(current[key]))
                extra = sorted(set(current[key]) - set(original[key]))
                raise ValueError(f"archive staging opens changed: removed={missing}, added={extra}")
            differences = sorted(name for name in current[key].keys() | original[key].keys()
                                 if current[key].get(name) != original[key].get(name))
            raise ValueError(f"archive {key} changed for: {', '.join(differences)}")
    print("ARCHIVE FILE LISTS, BUILD-SOURCE BYTES AND OPENED INPUTS MATCH", len(current["reads"]), flush=True)


def configuration(root, inverse=None):
    """Measure source membership without running a branch or workflow."""
    inverse = {} if inverse is None else inverse
    paths = layout.names(root)
    probes = (*paths, "build/cache/layout", "build/dist/layout.zip", "build/stage/payload/file",
              "build/advanced/Layout.exe", "build/Layout.exe", "build/Layout.exe.stamp",
              "build/Layout.VersionInfo.cs")
    listed = "\0".join(paths).encode("utf-8") + b"\0"
    fields = layout.git(root, "check-attr", "--all", "-z", "--stdin", data=listed).decode("utf-8").split("\0")[:-1]
    attributes = sorted((inverse.get(path, path), name, value)
                        for path, name, value in zip(fields[::3], fields[1::3], fields[2::3]))
    output = subprocess.run(["git", "-C", str(root), "check-ignore", "--no-index", "--stdin", "-z"],
                            input="\0".join(probes).encode("utf-8") + b"\0",
                            capture_output=True, creationflags=layout.NO_WINDOW)
    if output.returncode not in (0, 1):
        raise ValueError(output.stderr.decode("utf-8", "replace"))
    ignored = sorted(inverse.get(path, path) for path in output.stdout.decode("utf-8").split("\0") if path)
    documents = sorted(inverse.get(path, path) for path in paths if path.endswith(".md"))
    workflow_filters = []
    for path in paths:
        if path.startswith(".github/workflows/") and path.endswith((".yml", ".yaml")):
            contents = (root / path).read_text(encoding="utf-8")
            if re.search(r"(?m)^\s*paths(?:-ignore)?\s*:", contents):
                workflow_filters.append(path)
    if workflow_filters:
        raise ValueError("workflow path filters require a read-set rule: " + ", ".join(workflow_filters))
    dependabot = (root / ".github/dependabot.yml").read_text(encoding="utf-8")
    if re.findall(r"(?m)^\s*director(?:y|ies)\s*:\s*([^\r\n]+)", dependabot) != ['"/"']:
        raise ValueError("Dependabot directory selectors changed")
    owners = sorted(path for path in paths if path.rsplit("/", 1)[-1] == "CODEOWNERS")
    if owners:
        raise ValueError("CODEOWNERS patterns require a read-set rule: " + ", ".join(owners))
    return {"attributes": layout.read_digest(sorted("\0".join(row) for row in attributes)),
            "ignored": ignored, "markdown": documents,
            "korean": [name for name in documents if name.endswith(".ko.md")]}


def verify_configuration(root, rules, before):
    current = configuration(root, {new: old for old, new in rules.moves.items()})
    if current != before["configuration"]:
        differences = [name for name, value in current.items() if value != before["configuration"][name]]
        raise ValueError("configuration selectors changed: " + ", ".join(differences))
    print("TRACKED ATTRIBUTES, OUTPUT IGNORES AND MARKDOWN SELECTORS MATCH", len(current["markdown"]), flush=True)


def review_translations(root, changes, env):
    mapping = json.loads((root / "scripts/ko_branch.json").read_bytes())["documents"]
    modified = {edit.target for edit in changes}
    reviewed = sorted(name for name in mapping.values() if name in modified)
    if reviewed:
        layout.check_command([sys.executable, "scripts/ko_sync.py", "--reviewed", *reviewed], root, env)


def compile_windows(root, scratch, env):
    powershell = shutil.which("powershell")
    compiler = Path(env.get("WINDIR", r"C:\Windows")) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    if not powershell or not compiler.is_file():
        print("C# compilation unavailable: requires PowerShell and the in-box compiler", flush=True)
        return
    # Match the window-source fixtures. A tree with just the window inputs
    # compiles those inputs and never starts the optional Rust launcher build.
    source = scratch / "window-inputs"
    for directory in ("src/gui", "src/advanced/gui"):
        shutil.copytree(root / directory, source / directory)
    for name in (".codex-plugin/plugin.json", "assets/codex-auto-resume.ico", "scripts/build/make_gui.ps1",
                 "scripts/build/normalize_pe.py", "scripts/build/gui_stamp.py"):
        target = source / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, target)
    for edition in ("standard", "advanced"):
        layout.check_command([powershell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                              "-File", str(source / "scripts/build/make_gui.ps1"), "-Edition", edition,
                              "-Out", str(scratch / edition)], source, env)
    compile_setup = r"""
import sys
from pathlib import Path
from zipfile import ZipFile
sys.path.insert(0, str(Path.cwd() / "scripts/build"))
import make_setup
scratch = Path(sys.argv[1])
fixture = scratch / "compile-fixture.zip"
with ZipFile(fixture, "w") as archive:
    archive.writestr("Install.cmd", "rem compiler fixture\r\n")
for edition in make_setup.EDITIONS:
    exe = make_setup.build(fixture, scratch, edition, "0.0.0")
    if make_setup.carried(exe.read_bytes()) != fixture.read_bytes():
        raise SystemExit("setup does not carry the fixture bytes")
    print("COMPILED SETUP", edition)
"""
    layout.check_command([sys.executable, "-c", compile_setup, str(scratch)], root, env)


def verify(root, rules, before, unmoved):
    verify_archives(root, rules, before)
    verify_configuration(root, rules, before)
    layout.format_workspaces(root, check=True)
    with tempfile.TemporaryDirectory(prefix="build-layout-check-", dir=root / "build/cache") as scratch:
        env = layout.local_env(Path(scratch))
        rust = layout.rust_environment(env)
        for name in ("src/rust", "src/advanced/rust"):
            workspace = root / name
            subprocess.run(["cargo", "metadata", "--locked", "--offline", "--format-version", "1"], cwd=workspace,
                           env=rust, stdout=subprocess.DEVNULL, check=True, creationflags=layout.NO_WINDOW)
            print("METADATA", name, flush=True)
            layout.check_command(["cargo", "check", "--workspace", "--all-targets", "--locked", "--offline", "-j", "1"],
                                 workspace, rust)
        layout.check_command([sys.executable, "src/rust/tools/check_groundwork.py"], root, rust)
        compile_windows(root, Path(scratch), env)
        rust.update(PYTHONPATH=os.pathsep.join(("src", "tests")), CODEX_AR_TREE="dev")
        layout.check_command([sys.executable, "-m", "unittest", "-f", *layout.STRUCTURE,
                              "test_release_rust_payload.GuiExecutablesTests", "test_reproducible.BuildScriptTests",
                              "test_setup_progress_window.HalvesTests", "test_window_core.SourceTests",
                              "test_smoke_archive.ContractTests.test_the_product_never_remaps_the_registry",
                              "test_privacy_claims", "test_privacy_bare_hosts", "test_edition.SpellingTests",
                              "test_no_console_windows.StdlibTests.test_no_shipped_file_imports_a_module_that_starts_programs",
                              "test_tag_amendments.ShapeTests",
                              "test_tag_amendments.BranchTests.test_every_tag_file_is_the_tags_devs_or_on_the_list"], root, rust)
        if unmoved is None:
            raise ValueError("--unmoved must point to the unmoved baseline for the read comparison")
        from scope_audit import compare, coverage

        evidence = compare(unmoved.resolve(), root, Path(scratch), {new: old for old, new in rules.moves.items()}, jobs=1)
        selectors = coverage(unmoved.resolve(), root, evidence)
        report = root / "build/cache/build-layout-read-proof.json"
        report.write_text(json.dumps({"measured": evidence, **selectors}, indent=2) + "\n",
                          encoding="utf-8")
        if any("error" in item or item["added"] or item["removed"] or item["before_cases"] != item["after_cases"]
               or item["before_skips"] != item["after_skips"]
               or set(item["after_failures"]) - set(item["before_failures"]) for item in evidence.values()):
            raise ValueError("source read comparison failed: " + str(report))
        if selectors["unmeasured"] or selectors["removed_unmeasured"]:
            more = len(selectors["unmeasured"])
            removed = len(selectors["removed_unmeasured"])
            raise ValueError(f"enumeration coverage is incomplete in {more} current and {removed} older files: {report}")


def run(root, step, dry_run, baseline, unmoved):
    if not all((root / "src" / name).is_dir() for name in layout.TREES):
        raise ValueError("finish the first source move before relocating the build tools")
    ledger = json.loads((root / layout.LEDGER).read_bytes())
    if "source_scope_followup" not in ledger:
        raise ValueError("record the first-stage source scopes before relocating the build tools")
    if "build_followup" in ledger and step != "build-check":
        raise ValueError("the build-layout amendments are already recorded; use build-check")
    if not dry_run and step in {"build-migrate", "build-check"} and unmoved is None:
        raise ValueError("--unmoved must point to the unmoved baseline for the read comparison")
    if unmoved is not None and (not (unmoved / "rust/Cargo.toml").is_file() or (unmoved / "src/rust").exists()):
        raise ValueError("--unmoved must name a checkout before the first source move")
    reference = layout.git(root, "rev-parse", baseline or "HEAD").decode().strip()
    tracked = layout.names(root, reference)
    if layout.COMPAT not in tracked or ("src/" + layout.COMPAT) in tracked:
        raise ValueError("expected one tracked advanced compatibility file at its published path")
    rules = Rules(tracked)
    marker = root / EVIDENCE
    if step == "build-check":
        if dry_run:
            raise ValueError("build-check has no dry run; use build-migrate --dry-run for the plan")
        before = json.loads(marker.read_bytes())
        if before["baseline"] != reference:
            raise ValueError("packaging baseline is from another checkout")
        verify(root, rules, before, unmoved)
        return 0
    if step == "build-rewrite":
        verify_index(root, reference, rules)
        if layout.git(root, "diff", "--name-only", "-z"):
            raise ValueError("tracked files differ from the recorded build renames")
        changes = plan(root, rules, moved=True)
        report_changes(changes)
        if dry_run:
            return 0
        before = json.loads(marker.read_bytes())
        if before["baseline"] != reference:
            raise ValueError("packaging baseline is from another checkout")
    else:
        if layout.git(root, "diff", "--name-only", "-z") or layout.git(root, "diff", "--cached", "--name-only", "-z", reference):
            raise ValueError("start from the clean build-layout baseline")
        changes = plan(root, rules, moved=False)
        if dry_run:
            configuration(root)
            renames(root, rules, True)
            report_changes(changes)
            return 0
        (root / "build/cache").mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="build-layout-tool-", dir=root / "build/cache") as scratch:
            command = [sys.executable, str(Path(__file__).with_name("test_move_sources.py")), "-f"]
            layout.check_command(command, root, layout.local_env(Path(scratch)))
        before = {"baseline": reference, "configuration": configuration(root), "archives": collect(root),
                  "installer_bytes": installer_digests(root, rules.moves)}
        marker.write_text(json.dumps(before, indent=2) + "\n", encoding="utf-8")
        renames(root, rules, False)
        verify_index(root, reference, rules)
        print("BUILD BASELINE", reference, flush=True)
        if step == "build-move":
            return 0
        report_changes(changes)
    for edit in changes:
        (root / edit.target).write_bytes(edit.data)
    ledger, entries = layout.record_followup(root, "build_followup", reference, {
        edit.original: (edit.data, "Keeps the test cases and their assertions on the same source inputs in the new layout.")
        for edit in changes}, standards={edit.original: layout.digest(edit.data) for edit in changes
                                        if edit.original in layout.STANDARDS})
    (root / layout.LEDGER).write_bytes(ledger)
    print("BUILD AMENDMENTS", len(entries), flush=True)
    layout.format_workspaces(root)
    with tempfile.TemporaryDirectory(prefix="layout-ko-", dir=root / "build/cache") as scratch:
        review_translations(root, changes, layout.local_env(Path(scratch)))
    if step == "build-migrate":
        verify(root, rules, before, unmoved)
    else:
        verify_archives(root, rules, before)
        verify_configuration(root, rules, before)
    return 0


if __name__ == "__main__":
    flag, tree, payload_stage = sys.argv[1:]
    if flag != "--collect":
        raise SystemExit("expected --collect")
    print(json.dumps(build_stage_files(Path(tree), Path(payload_stage))))
