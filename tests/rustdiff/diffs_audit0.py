"""Seat audit0: the owner's audit answers of 2026-11-28 (DECISIONS.md "Audit draft answers and the private release run"),
each shown on both sides - the reference's old answer and Rust's new one - as an INTENDED case of intended.json, beside
cases of the same family that stay EQUAL.

* O3Diff - a person's PASS of a blocked M2b record the probe saw fail (queued_turn_taken false, and each other
           prerequisite): v0.6.26 completes it, Rust refuses it and leaves the record as it was; a PASS the probe saw
           through, and a FAIL, stay equal (car-adv evidence.rs `prerequisites`).
* O1Diff - an adopted advanced document that has EXPIRED: v0.6.26 ignores it whole (its FAIL lapses), Rust keeps its
           FAIL for the exact engine; a fresh newer document in force supersedes it, and its PASS lapses, on both sides
           (car-adv compatdata.rs `lapsed`, `keep_fails`).
* O4Diff - the bridge's `power-action` with CAR_NO_POWER_ACTION set: v0.6.26 offers what Windows offers, Rust offers no
           action, each with the reason `no_power_action` (car-platform powerdown `available_here`).
* O5Diff - the command line's `logs` into a pipe: v0.6.26's text stream writes the code page (no UTF-8 mode; CP949 on a
           Korean Windows, a UnicodeEncodeError where the page lacks the text), Rust writes UTF-8.

O2 (`watcher-running` 1 where nothing runs) is shown by diffs_cli's SetupDiff, whose cases already ask it.
Run by run.py; never by the lanes' discovery.
"""
from __future__ import annotations

import json
from pathlib import Path
import shutil
import tempfile
import time

from rustdiff import advcodex, core, intended, reference
from rustdiff.advcodex import AdvCodexDiff
from rustdiff.diffs import RECORD, Base
from rustdiff.diffs_advcodex_compatdata import ENGINE, NOW, document, entry, raw
from rustdiff.diffs_advmeasure import Compare

DAY = 86400


def m2b_record(**seen) -> bytes:
    observed = {"goal_found": True, "goal_was_active": False, "goal_set_active": True, "queue_add_accepted": True,
                "queued_turn_taken": True, "goal_active_after": True}
    observed.update(seen)
    record = {"format": "codex-auto-resume-measurement/1", "step": "m2b", "verdict": "blocked",
              "recorded_at": "2026-11-27T10:00Z", "product_version": "0.6.26", "codex_version": "0.155.0",
              "windows_build": "10.0.26100", "observed": observed, "note": "watch it"}
    return json.dumps(record, indent=2).encode("utf-8")


class O3Diff(Compare):
    def test_a_pass_against_the_probe(self):
        cases = []
        for seen in ({}, {"queued_turn_taken": False}, {"goal_found": False}, {"goal_set_active": False},
                     {"queue_add_accepted": False}, {"goal_active_after": False}):
            for verdict, note in (("pass", "as_expected"), ("fail", "not_as_expected")):
                cases.append({"op": "ev_complete", "measurement": "m2b", "verdict": verdict, "note": note,
                              "codex_version": "0.155.0", "recorded_at": "2026-12-01T10:00Z", "dir": "$dir",
                              "seed": {"measurement-m2b.json": m2b_record(**seen).hex()}})
        self.held(cases)
        RECORD.append("audit0 O3: %d completions of an M2b record, a contradicted pass refused" % len(cases))


class O1Diff(AdvCodexDiff):
    def test_an_expired_documents_fails_stand(self):
        fail_and_pass = {ENGINE: {"mimg": entry(ENGINE, "mimg", "fail"), "mopen": entry(ENGINE, "mopen")}}
        # Measured before it was published (a verdict recorded after its document makes the document invalid).
        early = time.strftime("%Y-%m-%dT%H:%MZ", time.gmtime(NOW - 101 * DAY))
        measured_early = {ENGINE: {"mimg": entry(ENGINE, "mimg", "fail", early),
                                   "mopen": entry(ENGINE, "mopen", "pass", early)}}
        expired = raw(document(measured_early, sequence=5, published=NOW - 100 * DAY, expires=NOW - DAY))
        newer = raw(document({ENGINE: {"mimg": entry(ENGINE, "mimg")}}, sequence=6))
        table = [["m2", "pass", ENGINE]]
        scenes = {"expired alone": (expired, None), "expired, a newer one downloaded": (expired, newer),
                  "fresh": (raw(document(fail_and_pass, sequence=5)), None)}
        for name, (adopted, bundled) in scenes.items():
            home = self.root / ("o1-%s" % name.replace(" ", "-").replace(",", ""))
            state = home / "config"
            for engine in (ENGINE, "codex-cli 0.1.0"):
                case = ["cd.table_for", str(state), engine, table, NOW]
                answers = []
                for ask in (advcodex.ask_reference, advcodex.ask_rust):
                    shutil.rmtree(home, ignore_errors=True)
                    state.mkdir(parents=True)
                    (state / "compat-advanced.json").write_bytes(adopted)
                    if bundled is not None:
                        # The download the bootstrap leaves: adopted over the expired one, which it supersedes.
                        (state / "compat-advanced.download.json").write_bytes(bundled)
                    answers.append(ask({"world": {}, "cases": [case]}, self.fresh(name))[0])
                intended.held(self, "%s / %s" % (name, engine), answers[0], answers[1])
        RECORD.append("audit0 O1: %d table_for cases over expired and fresh documents" % (2 * len(scenes)))


class O4Diff(Base):
    def test_no_power_action_while_the_variable_is_set(self):
        mine, theirs = self.profile("rust"), self.profile("reference")
        rust_home, reference_home = mine / "home", theirs / "home"
        expected = reference.bridge("--home", reference_home, "power-action", profile=theirs)
        environment = reference.scratch_environment(mine)
        environment[core.POWER_GUARD] = "1"
        actual = core.stub("bridge", "--home", rust_home, "power-action", environment=environment, cwd=mine)

        def offered(done):
            reply = json.loads(done.stdout.decode("utf-8").splitlines()[0])
            found = reply.get("result") or {}
            return {each["value"]: {"available": each["available"], "turned_off": each["reason"] == "no_power_action"}
                    for each in (found.get("actions") or [])}

        want, got = offered(expected), offered(actual)
        # The reference's answer is this PC's Windows; what the entry holds is whether the variable turned it off.
        intended.held(self, "turned off by CAR_NO_POWER_ACTION",
                      {name: shown["turned_off"] for name, shown in want.items()},
                      {name: shown["turned_off"] for name, shown in got.items()})
        self.assertFalse(any(shown["available"] for shown in got.values()), got)
        RECORD.append("audit0 O4: power-action offers nothing while CAR_NO_POWER_ACTION is set (reference: %s)" % want)


O5_SCRIPT = r'''
import io, locale, sys
# The CLI's text stream where nothing reconfigured it and Python runs without UTF-8 mode (the installed shortcut's
# pythonw/python): the locale's code page, strict, CRLF.
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding=locale.getencoding(), errors="strict")
from codex_auto_resume.cli import main
code = main(sys.argv[1:])
sys.stdout.flush()
sys.exit(code)
'''
WORDS = "한국어 é line"


class O5Diff(Base):
    def test_the_cli_writes_utf8_into_a_pipe(self):
        sides = {}
        for side in ("reference", "rust"):
            profile = self.profile(side)
            home = profile / "home"
            (home / "logs").mkdir(parents=True)
            (home / "logs" / "auto-resume.log").write_text(
                "2026-12-01 10:00:00,000 INFO %s\n" % WORDS, encoding="utf-8")
            if side == "reference":
                done = reference.run(O5_SCRIPT, "--home", str(home), "logs", "-n", "5", profile=profile)
            else:
                done = core.stub("cli", "--home", home, "logs", "-n", "5",
                                 environment=reference.scratch_environment(profile), cwd=profile)
            sides[side] = done
        shown = {side: {"utf8_text": WORDS in done.stdout.decode("utf-8", "replace")} for side, done in sides.items()}
        intended.held(self, "logs -n 5 into a pipe", shown["reference"], shown["rust"])
        self.assertEqual(sides["rust"].returncode, 0, sides["rust"].stderr[-2000:])
        RECORD.append("audit0 O5: the CLI's logs into a pipe - reference exit %d, rust UTF-8"
                      % sides["reference"].returncode)


Path, tempfile  # noqa: B018
