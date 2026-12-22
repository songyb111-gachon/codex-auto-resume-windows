"""Five independent, in-memory deliberate breaks of the fixture validation.

Run from the worktree root: python -X utf8 tests/rustdiff/tick_mutations.py.
Each mutant must make its named test fail, and the restore must pass the test.
No source file changes or other processes are needed.
"""
import inspect
import io
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from rustdiff import bench_reference  # noqa: E402
from test_rust_baseline_tools import TickFixtureGuards  # noqa: E402

MUTATIONS = (
    ("skip final-copy rebase", "test_final_copy_rebases_and_stale_control_preserves_paths",
     'connection.execute("UPDATE threads SET rollout_path=? WHERE id=?", (str(path), thread_id))', "pass"),
    ("accept wrong record count", "test_wrong_requested_count_is_refused",
     'if fixture["records"] != count or len(set(fixture["threads"])) != count:', "if False:"),
    ("accept wrong thread set", "test_wrong_thread_set_is_refused",
     'if len(rows) != count or {row[0] for row in rows} != set(fixture["threads"]):', "if False:"),
    ("allow rollout escape", "test_rollout_escape_is_refused",
     'if not path.is_relative_to(sessions) or not path.is_file():', 'if not path.is_file():'),
    ("accept mismatched session meta", "test_wrong_meta_is_refused",
     'if first.get("type") != "session_meta" or first.get("payload", {}).get("id") != thread_id:', "if False:"),
)


def run_test(name):
    return unittest.TextTestRunner(stream=io.StringIO(), verbosity=0).run(unittest.TestSuite([TickFixtureGuards(name)]))


def main():
    original = bench_reference.rebase_rollouts
    source = inspect.getsource(original)
    for label, test, old, new in MUTATIONS:
        if source.count(old) != 1:
            raise RuntimeError(f"mutant anchor changed: {label}")
        namespace = dict(vars(bench_reference))
        exec(compile(source.replace(old, new), "<T0 mutant>", "exec"), namespace)
        with patch.object(bench_reference, "rebase_rollouts", namespace[original.__name__]):
            result = run_test(test)
        if len(result.failures) != 1 or result.errors:
            raise RuntimeError(f"{label} did not cause the expected assertion failure in {test}")
        if not run_test(test).wasSuccessful():
            raise RuntimeError(f"restored test failed: {test}")
        print(f"caught {label}: {test}; restored OK")


if __name__ == "__main__":
    main()
