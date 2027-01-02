"""The standard workspace's own tests run in two parts beside each other, and each target of it in exactly one of them.

tests/rustdiff/cargo_parts.py deals them for rust.yml's jobs `rust` and `rust-tests`. A crate or a target nobody named is in
the first part, and a part that reads other targets than cargo does refuses to run: nothing can fall between the two."""
from __future__ import annotations

from collections import Counter
from pathlib import Path
import re
import sys
import tempfile
import tomllib
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
sys.path.insert(0, str(ROOT / "tests" / "rustdiff"))
import cargo_parts as cargo  # noqa: E402

RUST = ROOT / ".github" / "workflows" / "rust.yml"


def job(name: str) -> str:
    return re.split(r"(?m)^  [a-z]", RUST.read_text(encoding="utf-8").split("\n  %s:\n" % name, 1)[1], maxsplit=1)[0]


def step(block: str, name: str) -> str:
    return re.split(r"(?m)^      - ", block.split("      - name: %s\n" % name, 1)[1], maxsplit=1)[0]


def run_by(found: dict) -> Counter:
    """(crate, target) by how often the runs of both parts name it, read from their command lines."""
    named = Counter()
    for part in (1, 2):
        for command in cargo.commands(part, found):
            if command[:2] != ["cargo", "test"]:
                continue
            words = command[:command.index("--")] if "--" in command else command
            if "-p" in words:
                named.update((words[words.index("-p") + 1], name) for name in found[words[words.index("-p") + 1]])
                continue
            asked = [after for word, after in zip(words, words[1:]) if word == "--test"]
            named.update((crate, name) for crate, own in found.items() if crate not in words[words.index("--exclude") + 1:][:1]
                         for name in own if name in asked)
    return named


class DealTests(unittest.TestCase):
    def test_every_target_of_the_workspace_is_in_exactly_one_part(self):
        found = cargo.targets()
        self.assertGreater(sum(map(len, found.values())), 200)
        self.assertEqual(run_by(found), Counter((crate, name) for crate, own in found.items() for name in own))
        self.assertEqual(sorted(found), sorted(tomllib.loads(path.read_text(encoding="utf-8"))["package"]["name"]
                                               for path in (ROOT / "src/rust/crates").glob("*/Cargo.toml")))

    def test_a_new_crate_and_a_new_target_are_run_without_being_named(self):
        found = cargo.targets()
        new = found | {"car-new": ["first", "waits"], "car-words": found["car-words"] + ["another"],
                       cargo.CRATE: found[cargo.CRATE] + ["later"]}
        self.assertEqual(run_by(new), Counter((crate, name) for crate, own in new.items() for name in own))
        self.assertIn("another", cargo.deal(new)[1])
        self.assertIn("later", cargo.deal(new)[2])

    def test_a_target_that_no_part_names_is_seen(self):
        """What holds the two above: with one name taken out of a part, the count is not the workspace's any more."""
        found = cargo.targets()
        whole = Counter((crate, name) for crate, own in found.items() for name in own)
        for part in (1, 2):
            dealt = cargo.deal(found)
            dealt[part] = dealt[part][1:]
            with self.subTest(part), unittest.mock.patch.object(cargo, "deal", lambda _found, dealt=dealt: dealt):
                self.assertNotEqual(run_by(found), whole)

    def test_a_name_of_two_crates_goes_with_both(self):
        found = {cargo.CRATE: ["shared", "own"], "car-other": ["shared", "alone"], cargo.HOST: ["shared"]}
        self.assertEqual(cargo.deal(found), {1: ["alone"], 2: ["own", "shared"]})
        self.assertEqual(set(run_by(found).values()), {1})

    def test_what_is_named_exists(self):
        found = cargo.targets()
        self.assertEqual(set(cargo.BESIDE) - set(found["car-codex"]), set())
        self.assertTrue(found[cargo.CRATE])
        self.assertIn(cargo.HOST, found)

    def test_the_libraries_programs_examples_and_doc_tests_are_the_first_part_s_once(self):
        first, second = cargo.commands(1, cargo.targets()), cargo.commands(2, cargo.targets())
        words = [word for command in first + second for word in command]
        for once in ("--lib", "--bins", "--examples", "--doc"):
            self.assertEqual(words.count(once), 1, once)
            self.assertNotIn(once, second[0])
        self.assertEqual(first[0][:2] + first[0][-1:], ["cargo", "build", "--examples"], "render_jobs starts a built example")
        self.assertEqual(first[-1][-4:], ["--skip", cargo.HOST_LEAVES[0], "--skip", cargo.HOST_LEAVES[1]])

    def test_both_parts_select_the_whole_workspace(self):
        """Another selection is another set of features, and tests that are not built say nothing."""
        for command in cargo.commands(1, cargo.targets())[:-1] + cargo.commands(2, cargo.targets()):
            self.assertEqual(command[command.index("--locked"):][:4], ["--locked", "--workspace", "--exclude", cargo.HOST])
            self.assertEqual([command.count(word) for word in ("--exclude", "-p", "--package", "--features")], [1, 0, 0, 0])


class ReadingTests(unittest.TestCase):
    def test_the_targets_are_read_as_cargo_finds_them(self):
        with tempfile.TemporaryDirectory(prefix="car-cargo-") as folder:
            root = Path(folder)
            crate = root / "crates" / "one"
            for name in ("tests/plain.rs", "tests/deep/main.rs", "tests/helper/mod.rs", "tests/file.rs", "tests/left.rs"):
                (crate / name).parent.mkdir(parents=True, exist_ok=True)
                (crate / name).write_text("", encoding="utf-8")
            (crate / "Cargo.toml").write_text('[package]\nname = "car-one"\n[[test]]\nname = "called"\npath = "tests/file.rs"\n'
                                              '[[test]]\nname = "left"\ntest = false\n', encoding="utf-8")
            self.assertEqual(cargo.targets(root), {"car-one": ["called", "deep", "plain"]})

    def run_main(self, cargo_says: dict, codes=()) -> tuple:
        ran = []
        codes = iter(codes)

        def run(command, **options):
            ran.append(command)
            self.assertIs(options["stdout"], sys.stdout)
            return unittest.mock.Mock(returncode=next(codes, 0))
        with unittest.mock.patch.object(cargo, "cargo_targets", lambda: cargo_says), unittest.mock.patch("builtins.print"), \
                unittest.mock.patch.object(cargo.subprocess, "run", run):
            return cargo.main(["--part", "1"]), ran

    def test_a_part_that_reads_other_targets_than_cargo_runs_nothing(self):
        found = cargo.targets()
        self.assertEqual(self.run_main(found | {"car-words": found["car-words"] + ["unread"]}), (2, []))
        self.assertEqual(self.run_main({name: own for name, own in found.items() if name != "car-words"}), (2, []))

    def test_every_run_of_a_part_is_made_and_one_failure_is_the_part_s(self):
        found = cargo.targets()
        self.assertEqual(self.run_main(found), (0, cargo.commands(1, found)))
        for place in range(4):
            codes = [0] * place + [101]
            self.assertEqual(self.run_main(found, codes), (101, cargo.commands(1, found)))


class WorkflowTests(unittest.TestCase):
    def test_each_part_is_one_job_s(self):
        text = RUST.read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"cargo_parts\.py --part (\d)", text), ["1", "2"])
        self.assertIn("            exec python ../../tests/rustdiff/cargo_parts.py --part 1\n", step(job("rust"), "cargo test"))
        self.assertIn("        run: python tests/rustdiff/cargo_parts.py --part 2\n", step(job("rust-tests"), "cargo test, the second part"))
        self.assertNotIn("continue-on-error", job("rust-tests"))
        # The advanced workspace's are whole: 24 minutes.
        self.assertIn('cargo test --locked --no-fail-fast --workspace --exclude "$host"', step(job("rust"), "cargo test"))

    def test_what_is_done_once_for_the_workspace_stays_in_the_first_job(self):
        for once in ("cargo fmt", "cargo clippy", "cargo deny --locked check", "cargo vet --locked", "check_groundwork.py"):
            self.assertIn(once, job("rust"))
            self.assertNotIn(once, job("rust-tests"))

    def test_a_check_that_fails_stops_none_of_the_others(self):
        """One unformatted file kept a whole run from saying anything about the advanced workspace's tests."""
        for name, ready, last in (("rust", "flags", "The groundwork holds"), ("package", "archives", "Check the shipped DLLs")):
            made, checks = job(name).split("        id: %s\n" % ready)
            self.assertNotIn("cancelled()", made)
            steps = re.findall(r"(?m)^      - name: (.+)\n((?:        .*\n|\n)*)", checks)
            names = [each for each, _body in steps]
            count = next(i for i, each in enumerate(names) if each.startswith(last)) + 1
            self.assertGreaterEqual(count, 8)
            # The first check of `rust` stands right behind the preparing step and needs no condition.
            for each, body in steps[name == "rust":count]:
                with self.subTest(job=name, step=each):
                    needs = {"Download the published archives once": "pinned",
                             "Check every published archive against scripts/release.json": "published",
                             "Update, repair, go back and update again on scratch homes": "published"}.get(each, ready)
                    self.assertRegex(body, r"(?m)^        if: \$\{\{ (?:.+ && )?!cancelled\(\) && steps\.%s\.outcome == 'success' \}\}$" % needs)
                    self.assertNotIn("continue-on-error", body)
            for needed in ("pinned", "published") if name == "package" else ():
                self.assertEqual(checks.count("        id: %s\n" % needed), 1)
        self.assertIn('cargo fmt --check -p "$(basename "$crate")" || failed=1; done\n          exit "$failed"',
                      step(job("rust"), "cargo fmt --check"))

    def test_the_second_job_reads_the_first_one_s_cache(self):
        rust = step(job("rust"), "Restore the registry, the target folder and cargo-deny")
        other = step(job("rust-tests"), "Restore the registry and the target folder")
        self.assertEqual(other[other.index("          path: |"):].strip(),
                         rust[rust.index("          path: |"):].replace("${{ matrix.workspace }}", "src/rust").strip())
        self.assertIn('echo "RUSTFLAGS=$RUSTFLAGS" >> "$GITHUB_ENV"', job("rust-tests"))

    def test_a_release_waits_for_both(self):
        gate = job("release-gate")
        self.assertRegex(gate, r"(?m)^    needs: \[rust, rust-tests, ")
        self.assertIn("needs.rust.result == 'success' && needs.rust-tests.result == (inputs.reuse && 'skipped' || 'success') && ", gate)


if __name__ == "__main__":
    unittest.main()
