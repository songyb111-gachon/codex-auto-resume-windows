"""Seat nu-b (v0.6.27 beta.2; NO-UPKEEP-PLAN NU7 and NU9; DECISIONS.md "The no-upkeep plan's questions"): the two places
the beta's no-upkeep answers make car-adv differ from the v0.6.26 final, each case through the intended differences'
rails (`intended.held`, every case named), and every neighbouring case held equal.

* `OldDataDiff` (NU7, Q4): the advanced compatibility data's expiry is a label. Homes holding a download, an adopted and
  a bundled document in the orders that matter are run through `cd.table_for` (which adopts), `cd.in_force`, `cd.read` of
  the adopted file, and the files left, by the tag's advanced edition and by car-adv's `advcodex` probe in a world that
  keeps old data as the product does (`"keep_old": true`; the reference ignores the key). Only an expired download with a
  higher sequence, beside no fresh adopted document, differs: Rust adopts it (its FAILs kept for the engine in force, its
  PASSes lapsed), v0.6.26 removed it.
* `ReacknowledgeDiff` (NU9, Q7): `arming.standing` against car-adv's `standing_beta` for the automatic check's four
  words, over capabilities and rows around a Codex update. The reference answers the tag's `standing` for every word;
  only a capability on, not kept on, acknowledged for the old version, with nothing tripping, differs - held
  (`compat_unknown`, nothing written) while the check is to come, on with the `engine_changed` notice once it ran or
  could not tell (seat nufix). Where the new version trips a warning the person confirmed for the OLD one (seat nufix,
  REVIEW-nu NUR-1), it is off as in v0.6.26, with the tripping reason in place of `engine_changed` once the check's word
  is not v0.6.26's own (entry NUR1-confirmed-warning-trips).

Alone: `cd tests && PYTHONPATH="../src;." python -X utf8 -m unittest rustdiff.diffs_nub`. `CAR_NUB_DUMP=<file>` writes
every case's two answers there (to read an entry's values from).
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import tempfile
import time

from rustdiff import advcodex, advdiff, advref, diffs, intended

RECORD: list = []
DUMP: list = []
FORMAT = "codex-auto-resume-compat-advanced/1"
ENGINE = "codex-cli 0.165.0-alpha.9"
NOW = 1_790_000_000.0
DAY = 86_400.0


def dump(family: str, name: str, reference, rust) -> None:
    DUMP.append({"family": family, "case": name, "reference": reference, "rust": rust})
    where = os.environ.get("CAR_NUB_DUMP")
    if where:
        Path(where).write_text(json.dumps(DUMP, ensure_ascii=False, indent=1), encoding="utf-8")


# ------------------------------------------------------------------------------------------------------------- NU7

def iso(seconds) -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(seconds))


def document(sequence, published, expires, verdicts) -> bytes:
    recorded = time.strftime("%Y-%m-%dT%H:%MZ", time.gmtime(published - 7200))
    measurements = {name: {"verdict": verdict, "recorded_at": recorded,
                           "evidence": "docs/evidence/advanced/%s/measurement-%s.json" % (ENGINE.replace(" ", "-"), name)}
                    for name, verdict in verdicts}
    return json.dumps({"format": FORMAT, "sequence": sequence, "published_at": iso(published), "expires_at": iso(expires),
                       "min_product": "0.6.20", "engines": [{"version": ENGINE, "measurements": measurements}]}).encode()


def expired(sequence, verdicts=(("mimg", "fail"), ("mopen", "pass"))) -> bytes:
    return document(sequence, NOW - 100 * DAY, NOW - DAY, verdicts)


def fresh(sequence, verdicts=(("mopen", "pass"),)) -> bytes:
    return document(sequence, NOW - 3600, NOW + 80 * DAY, verdicts)


def future(sequence) -> bytes:
    return document(sequence, NOW + 2 * DAY, NOW + 90 * DAY, (("mimg", "fail"),))


# (name, download, adopted, bundled): the orders around the one difference. Every document that stays beside the download
# holds passes only, so O1 (an expired document's FAILs kept, diffs_audit0's entry) never shows here; the download's FAIL
# is what NU7 keeps.
PASS_ONLY = (("mopen", "pass"),)
HOMES = (
    ("expired newer, nothing adopted", expired(5), None, None),
    ("expired newer over an older expired one", expired(5), expired(4, PASS_ONLY), None),
    ("expired newer beside an older fresh bundled one", expired(5), None, fresh(3)),
    ("expired newer beside a fresh adopted one", expired(5), fresh(4), None),
    ("expired older than the adopted one", expired(5), expired(6, PASS_ONLY), None),
    ("expired older than the bundled one", expired(5), None, expired(6, PASS_ONLY)),
    ("future-dated download", future(7), expired(4, PASS_ONLY), None),
    ("fresh newer download", fresh(8), expired(4, PASS_ONLY), None),
    ("damaged download", b"{", None, None),
    ("nothing downloaded", None, expired(4, PASS_ONLY), None),
)


class OldDataDiff(advcodex.AdvCodexDiff):
    """NU7: what the product adopts and lays over its table, against v0.6.26, home by home."""

    def test_an_expired_newer_download_is_kept_as_old(self):
        world = {"keep_old": True}
        product = [0, 6, 27]
        reached = 0
        for index, (name, download, adopted, bundled) in enumerate(HOMES):
            home = self.root / ("nub-%d" % index)
            state = home / "config"
            bundle = home / "bundled.json"
            cases = [["cd.table_for", str(state), ENGINE, [], NOW],
                     ["cd.in_force", str(state), str(bundle) if bundled is not None else None, NOW, product],
                     ["cd.read", str(state / "compat-advanced.json"), product]]
            answers = []
            for ask in (advcodex.ask_reference, advcodex.ask_rust):
                shutil.rmtree(home, ignore_errors=True)
                state.mkdir(parents=True)
                if download is not None:
                    (state / "compat-advanced.download.json").write_bytes(download)
                if adopted is not None:
                    (state / "compat-advanced.json").write_bytes(adopted)
                if bundled is not None:
                    bundle.write_bytes(bundled)
                got = ask({"world": world, "cases": cases}, self.fresh(name))
                left = {key: value for key, value in advcodex.snapshot([home]).items()}
                answers.append((got, left))
            (want, want_files), (got, got_files) = answers
            self.assertEqual(len(want), len(got), name)
            for case, one, other in zip(cases, want, got):
                label = "%s: %s" % (name, case[0])
                dump("diffs_nub OldDataDiff", label, one, other)
                with self.subTest(case=label):
                    intended.held(self, label, one, other)
                reached += 1
            label = "%s: the files left" % name
            dump("diffs_nub OldDataDiff", label, want_files, got_files)
            with self.subTest(case=label):
                intended.held(self, label, want_files, got_files)
            reached += 1
        RECORD.append("nub old data: %d homes, %d cases through the rails" % (len(HOMES), reached))


# ------------------------------------------------------------------------------------------------------------- NU9

STANDING = r'''
from codex_auto_resume_advanced import arming, registry, policy as policy_module
from codex_auto_resume_advanced.vocabulary import Actor, ArmingState, ArmingWarning, AutoResult, Measurement, OffReason, Verdict

OLD, NEW = "codex-cli 0.170.0", "codex-cli 0.171.0"
IDS = ("goal_continuation", "keep_going", "queue_for_open", "usage_analytics", "reset_credit")
DEFS = [each for each in registry.DEFINITIONS if each.id in IDS]

def table_of(rows):
    return {Measurement(m): (Verdict(v), e) for m, v, e in rows}

def results_of(rows):
    return {Measurement(m): AutoResult(r) for m, r in rows}

def typed_row(row):
    return {"state": ArmingState(row["state"]), "since": row["since"], "actor": Actor(row["actor"]),
            "reason": None if row["reason"] is None else OffReason(row["reason"]),
            "statement_revision": row["statement_revision"], "engine_version": row["engine_version"],
            "warnings": tuple(ArmingWarning(w) for w in row["warnings"]), "keep_on": row["keep_on"],
            "send_again": row["send_again"]}

def pol(shape):
    return policy_module.Policy(forbid=shape["forbid"], force_shadow=shape["force_shadow"], allowed=shape["allowed"])

def view(engine, state, d):
    found = {"found": True, "version": engine} if engine else {"found": False}
    caps = {d.compat: {"state": state, "reason": "local_checks_passed"}} if d.compat else {}
    return {"status": "ok", "engine": found, "capabilities": caps}

CLEAR = {"forbid": False, "force_shadow": False, "allowed": None}
SHADOW = {"forbid": False, "force_shadow": True, "allowed": None}
names, cases = [], []
for d in DEFS:
    dumped = dump_def(d)
    def row(**changes):
        made = {"state": "armed", "since": 1789990000.5, "actor": "dashboard", "statement_revision": d.revision,
                "engine_version": OLD, "warnings": ["unmeasured"], "keep_on": False, "reason": None,
                "send_again": False}
        made.update(changes)
        return made
    gone = [[str(m), "fail"] for m in d.measurements[:1]]
    failed = [[str(m), "fail", NEW] for m in d.measurements[:1]]
    scenarios = (
        ("clean", row(), CLEAR, view(NEW, "COMPATIBLE", d), [], []),
        ("incompatible", row(), CLEAR, view(NEW, "INCOMPATIBLE", d), [], []),
        ("failed here", row(), CLEAR, view(NEW, "FAILED_HERE", d), [], []),
        ("statement changed", row(statement_revision=d.revision + 1), CLEAR, view(NEW, "COMPATIBLE", d), [], []),
        ("a call gone", row(), CLEAR, view(NEW, "COMPATIBLE", d), [], gone),
        ("kept on", row(keep_on=True), CLEAR, view(NEW, "COMPATIBLE", d), [], []),
        ("same version", row(engine_version=NEW), CLEAR, view(NEW, "COMPATIBLE", d), [], []),
        ("watched", row(state="shadow"), CLEAR, view(NEW, "COMPATIBLE", d), [], []),
        ("forced to watch", row(), SHADOW, view(NEW, "COMPATIBLE", d), [], []),
        ("engine unknown", row(), CLEAR, view(None, "COMPATIBLE", d), [], []),
        # Seat nufix (REVIEW-nu NUR-1): the same warning confirmed when it was turned on for the OLD version.
        ("confirmed incompatible", row(warnings=["unmeasured", "incompatible"]), CLEAR,
         view(NEW, "INCOMPATIBLE", d), [], []),
        ("confirmed failed here", row(warnings=["unmeasured", "failed_here"]), CLEAR,
         view(NEW, "FAILED_HERE", d), [], []),
        ("confirmed a call gone", row(warnings=["unmeasured", "auto_check_failed"]), CLEAR,
         view(NEW, "COMPATIBLE", d), [], gone),
        ("confirmed measurement failed", row(warnings=["unmeasured", "measurement_failed"]), CLEAR,
         view(NEW, "COMPATIBLE", d), failed, []),
        ("confirmed, kept on", row(warnings=["unmeasured", "failed_here"], keep_on=True), CLEAR,
         view(NEW, "FAILED_HERE", d), [], []),
    )
    # "could_not_tell" (seat nufix, REVIEW-nu NUR-N3): a record of the new version with no readable word.
    for scenario, made, shape, shown, table, checked in scenarios:
        for reack in ("off", "pending", "checked", "could_not_tell"):
            names.append("%s %s %s" % (d.id, scenario, reack))
            cases.append(["arming.pure.standing_beta", dumped, made, shape, shown, table, checked, reack])

def standing_beta(d, row, shape, shown, table, checked, reack):
    # The reference has no automatic check's word to read: v0.6.26's standing for every one.
    return list(arming.standing(build_def(d), typed_row(row), pol(shape), shown, table_of(table), results_of(checked)))

sys.stdout.write(json.dumps({"names": names, "cases": cases,
                             "results": run(cases, {"arming.pure.standing_beta": standing_beta})},
                            ensure_ascii=False, allow_nan=False))
'''


class ReacknowledgeDiff(advdiff.AdvDiff):
    """NU9: arming's standing around a Codex update, the tag's against car-adv's standing_beta, case by case."""

    def test_a_new_version_checked_clean_keeps_it_on(self):
        profile = Path(tempfile.mkdtemp(prefix="advdiff-nub-", dir=self.reference_scratch))
        made = advref.run(advdiff.PRELUDE + STANDING, profile=profile)
        self.assertEqual(made.returncode, 0, made.stderr[-3000:].decode("utf-8", "replace"))
        done = json.loads(made.stdout.decode("utf-8"))
        names, cases, expected = done["names"], done["cases"], done["results"]
        self.assertGreaterEqual(len(cases), 5 * 15 * 4 - 60, "every capability's scenarios")
        actual = advref.ask({"cases": cases})["results"]
        self.assertEqual(len(actual), len(expected))
        for name, want, got in zip(names, expected, actual):
            dump("diffs_nub ReacknowledgeDiff", name, want, got)
            with self.subTest(case=name):
                intended.held(self, name, want, got)
        RECORD.append("nub reacknowledge: %d standing cases through the rails" % len(cases))
