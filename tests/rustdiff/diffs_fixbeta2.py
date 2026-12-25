"""The split reader, fleet journal and installation decisions on the beta.2 review cases."""
from pathlib import Path
import sqlite3
import tempfile
import unittest

from rustdiff import advcodex, advtime, codexdiff, diffs_bridge_acting as bridge, intended
from rustdiff.diffs_cli import CliBase
from rustdiff.codexbattery import op
from rustdiff.codexdiff import A, B, C, CodexBase


def in_order(home):
    home.sim.add_thread(A)
    home.split_file(A, B, stamp=1)
    current = home.split_file(A, C, stamp=2)
    home.state("UPDATE threads SET rollout_path=? WHERE id=?", str(current), A)
    for part in (A, B, C):
        home.turn(part, part, ordinal=5)


class AdvancedSplitDiff(advcodex.AdvCodexDiff):
    def test_in_order(self):
        root = self.fresh("ordered") / "codex-home"
        in_order(codexdiff.Home(root))
        latest, count = self.same("ordered split", [
            ["rd.turns.latest", str(root), A],
            ["rd.turns.between", str(root), A, 5, (2 << 40) + 5],
        ])
        self.assertEqual(latest["ok"][0], C)
        self.assertEqual(latest["ok"][5], (2 << 40) + 5)
        self.assertEqual(count["ok"], 1)


class SplitDiff(CodexBase):
    def test_in_order(self):
        home = self.home("ordered")
        in_order(home)
        cases = [{"home": str(home.root), "ops": [op("latest", A), op("later_turns", A, 5, codexdiff.D)]}]
        expected, actual = self.reference_answers(cases), self.rust_answers(cases)
        self.assertEqual(expected, actual)
        latest, later = actual[0]["results"]
        self.assertEqual(latest["ordinal"], (2 << 40) + 5)
        self.assertEqual([(row["turn_id"], row["ordinal"]) for row in later],
                         [(B, (1 << 40) + 5), (C, (2 << 40) + 5)])

    def test_returning_predecessor(self):
        home = self.home("predecessor")
        home.sim.add_thread(A)
        home.split_file(A, B, stamp=1)
        current = home.split_file(A, C, stamp=2)
        home.state("UPDATE threads SET rollout_path=? WHERE id=?", str(current), A)
        for part in (B, C):
            home.turn(part, part, ordinal=5)
        cases = [{"home": str(home.root), "ops": [op("chains.extend", A, [C]), op("turn_chain", A),
                                                   op("progress", A, (1 << 40) + 5)]}]
        before, after = self.reference_answers(cases)[0], self.rust_answers(cases)[0]
        self.assertEqual(before["results"][0], after["results"][0])
        intended.held(self, "predecessor and progress", before["results"][1:], after["results"][1:])


class FleetDiff(unittest.TestCase):
    def test_retry_refused_journal_line(self):
        # Create the schema with the reference. Refuse one transaction on the
        # first take-up only. The next tick is well before a new pass is due.
        now = advtime.NOW
        with tempfile.TemporaryDirectory(prefix="car-fleet-retry-") as folder:
            root = Path(folder)
            home = root / "home"
            home.mkdir()
            base = {"op": "fl", "capability": "fleet_view", "now": now}
            setup = [["set_wording", ["fleet_view", "fleet_alias", "PC-1"], {"generation": 0, "actor": "dashboard"}]]
            advtime.run_reference([dict(base, home=str(home), setup=setup, steps=[])], root)
            name = "config/advanced/advanced.sqlite"
            database = home / name
            shared = root / "shared"
            shared.mkdir()
            # A name already in use and one unreadable peer yield two journal lines.
            for name_at_share in ("PC-1.json", "other.json"):
                (shared / name_at_share).write_text("{}", encoding="ascii")
            for code in ("refused", "ignored"):
                with self.subTest(code=code):
                    db = sqlite3.connect(database)
                    try:
                        db.executescript(f"""DROP TRIGGER IF EXISTS refuse;
                            CREATE TRIGGER refuse BEFORE INSERT ON journal
                            WHEN NEW.code = 'fleet.{code}' AND NEW.capability = 'fleet_view' AND NEW.at = {now}
                            BEGIN SELECT RAISE(ABORT, 'write refused'); END;""")
                    finally:
                        db.close()
                    files = {name: {"hex": database.read_bytes().hex()}}
                    case = dict(base, files=files, setup=[["set_wording", ["fleet_view", "fleet_folder", str(shared)],
                                                          {"generation": 1, "actor": "dashboard"}]],
                                status={"format": "codex-auto-resume/status/1", "written_at": "now", "version": "0.6.26",
                                        "watcher": "running", "recovery": "on", "engine": "verified", "pending": 0,
                                        "states": {}, "next_check_at": None, "usage": None},
                                steps=[["tick"], ["run"], ["tick"], ["clock", now + 1], ["tick"], ["tick"]])
                    def outcome(answer):
                        return answer["dump"]["sampler"]

                    result = advtime.Scene(self, "retry " + code).run([case], outcome=outcome)
                    self.assertEqual([row[1] for row in result[0]["dump"]["sampler"]],
                                     [] if code == "refused" else ["refused"])


class ClaimDiff(CliBase):
    def test_uninstaller_belongs_to_the_person(self):
        def own_script(workspace):
            script = workspace / "home/uninstall/install.ps1"
            script.parent.mkdir(parents=True)
            script.write_bytes(b"# somebody's own script")
        self.run_cli(["claim-home"], kind="fresh", tune=own_script, meant="personal uninstaller")


class NativePathDiff(bridge.ActingBase):
    compare_bundle_logs = bridge.DiagnosticsDiff.compare_bundle_logs

    def test_native_path_with_spaces(self):
        logged = bridge.log_file(r"read \Device\HarddiskVolume1\My Folder\my file: not found. Try again.")
        self.run_both("acts", requests=lambda ws: [bridge.request("diagnostics", {"path": str(ws / "out/bundle.json")})],
                      tune=logged, label="native path",
                      compare_logs=self.compare_bundle_logs)
