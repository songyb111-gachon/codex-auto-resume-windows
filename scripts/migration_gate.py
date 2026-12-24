"""Generate the v0.6.26 gate's relocation support without editing its old judge."""

import ast


def judge_baseline(source, listing, tagged, current, digest):
    """Run the existing gate's pure byte judge before generating any patch."""
    tree = ast.parse(source)
    judge, = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "judge"]
    namespace = {}
    exec(compile(ast.Module(body=[judge], type_ignores=[]), "<tag amendment judge>", "exec"), namespace)
    # The judge uses blob IDs only for equality and None for absence. The
    # normalized byte digests supply both without writing Git objects.
    measured = {path: digest(data) if data is not None else None for path, data in current.items()}
    return namespace["judge"](listing, {path: digest(data) for path, data in tagged.items()}, measured, measured)


PLANTS = '''
    def path_case(self, old, now, *, listed=True, extra_paths=(), amended=False):
        path = "fixture/path.py"
        files = [path, "gui/Window.cs", *extra_paths]
        listing = {"amended": {}, "restored": {}, "dev": {}, "retired": {}, "no_verdict": {}}
        tag = old
        if amended:
            tag = b"the tag's original text\\n"
            listing["amended"][path] = {"sha256": digest(old)}
        listing["path_only"] = {"compat": "keep", "moves": layout_rules(files, "keep"),
                                "files": [path] if listed else []}
        return judge_layout(listing, {path: tag}, {path: old}, {path: now}, files)

    def test_path_only_accepts_tag_and_existing_amendment(self):
        old = b'ROOT / "gui" / "Window.cs"\\nassert count == 1\\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\\nassert count == 1\\n'
        for amended in (False, True):
            self.assertEqual(self.path_case(old, now, amended=amended), ([], {"fixture/path.py": old}))

    def test_path_only_list_is_exact(self):
        old = b'ROOT / "gui" / "Window.cs"\\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\\n'
        self.assertTrue(self.path_case(old, now, listed=False)[0])
        self.assertTrue(self.path_case(old, old)[0])

    def test_path_only_refuses_non_path_edits(self):
        old = b'ROOT / "gui" / "Window.cs"\\nassert count == 1\\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\\nassert count == 1\\n'
        self.assertTrue(self.path_case(old, now + b"x")[0])
        self.assertTrue(self.path_case(old, now.replace(b"== 1", b"== 2"))[0])

    def test_path_only_refuses_installed_and_historical_paths(self):
        for old, now in (
            (b'installed_root / "gui" / "Window.cs"\\n', b'installed_root / "src" / "gui" / "Window.cs"\\n'),
            (b'git show v0.6.26:gui/Window.cs\\n', b'git show v0.6.26:src/gui/Window.cs\\n'),
            (b'"payload/app/gui/Window.cs"\\n', b'"payload/app/src/gui/Window.cs"\\n'),
        ):
            self.assertTrue(self.path_case(old, now)[0])

    def test_path_only_refuses_ambiguous_layout(self):
        old = b'ROOT / "gui" / "Window.cs"\\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\\n'
        self.assertTrue(self.path_case(old, now, extra_paths=("src/gui/Window.cs",))[0])

    def test_same_reads_refuses_missing_or_extra_files(self):
        files = ["gui/Window.cs", "gui/Other.cs"]
        entry = {"files": sorted(files), "sha256": read_digest(files)}
        self.assertTrue(read_set_matches(entry, files))
        self.assertFalse(read_set_matches(entry, files[:1]))
        self.assertFalse(read_set_matches(entry, files + ["gui/Extra.cs"]))

    def test_same_reads_refuses_a_changed_assertion_or_expected_value(self):
        path = "tests/test_release_list_bound.py"
        old = b'files = [*sorted((ROOT / "src").rglob("*.py"))]\\nself.assertEqual(count, 1)\\n'
        inventory = {path, "src", "src/auto_resume.py", "src/codex_auto_resume"}
        moved = rewrite_text(old.decode(), path, "keep", inventory).encode()
        self.assertTrue(same_reads_ast(old, moved, path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"assertEqual", b"assertNotEqual"), path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"count, 1", b"count, 2"), path, "keep", inventory))

    def test_standards_paths_refuse_a_changed_word(self):
        path = "docs/STANDARDS.md"
        old = b'Only gui/Window.cs reads this.\\n'
        moved = b'Only src/gui/Window.cs reads this.\\n'
        inventory = {path, "gui", "gui/Window.cs"}
        self.assertTrue(path_only(old, moved, path, "keep", inventory))
        self.assertFalse(path_only(old, moved.replace(b"Only", b"Also"), path, "keep", inventory))

'''


def gate_source(source):
    ending = "\r\n" if "\r\n" in source else "\n"

    def edit(before, after):
        nonlocal source
        before, after = before.replace("\n", ending), after.replace("\n", ending)
        if source.count(before) != 1:
            raise ValueError(f"tag amendment gate changed: expected one {before!r}")
        source = source.replace(before, after)

    edit('import subprocess', 'import subprocess\nimport sys')
    edit('ROOT = Path(__file__).resolve().parents[1]',
         'ROOT = Path(__file__).resolve().parents[1]\n'
         'sys.path.insert(0, str(ROOT / "scripts"))\n'
         'from move_sources import (gate_inputs, judge_layout, layout_rules, new_path, old_path, revision_path,\n'
         '                          read_digest, read_set_matches, same_reads_ast, path_only, rewrite_text)')
    edit('(ROOT / twin).is_file()', '(ROOT / new_path(twin, self.listing["path_only"]["compat"])).is_file()')
    edit('class BranchTests(unittest.TestCase):', PLANTS + 'class BranchTests(unittest.TestCase):')
    edit('        cls.here = here_blobs(cls.tagged)\n'
         '        cls.digests = {path: here_digest(path) for path in cls.tagged}',
         '        locations, cls.path_problems, recovered = gate_inputs(ROOT, cls.listing)\n'
         '        actual = here_blobs(locations.values())\n'
         '        cls.here = {old: actual[new] for old, new in locations.items()}\n'
         '        cls.digests = {old: here_digest(new) for old, new in locations.items()}\n'
         '        original = tag_blobs(cls.listing["path_only"]["baseline"])\n'
         '        for path, data in recovered.items():\n'
         '            cls.here[path] = original[path]\n'
         '            cls.digests[path] = digest(data)')
    edit('        problems = judge(self.listing, self.tagged, self.here, self.digests)',
         '        problems = self.path_problems + judge(self.listing, self.tagged, self.here, self.digests)')
    # tag_blobs must always use the historical scopes. The history walk also
    # includes the relocated scope, mapping today's names to old ledger keys.
    edit('"--name-only", "--diff-merges=remerge", "%s..HEAD" % self.tag,\n                   "--", *SCOPES)',
         '"--name-only", "--diff-merges=remerge", "%s..HEAD" % self.tag,\n                   "--", *SCOPES, "src/advanced/tests")')
    edit('touched.setdefault(line.strip(), set()).add(commit)', 'touched.setdefault(old_path(line.strip()), set()).add(commit)')
    edit('shown = git("show", "%s:%s" % (entry["commit"], path))',
         'shown = git("show", "%s:%s" % (entry["commit"], revision_path(ROOT, entry["commit"], path)))')
    return source
