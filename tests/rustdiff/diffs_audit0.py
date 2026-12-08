"""Seat audit0: the maintainer's audit answers of 2026-11-28 (DECISIONS.md "Audit draft answers and the private release run"),
each shown on both sides - the reference's old answer and Rust's new one - as an INTENDED case of intended.json, beside
cases of the same family that stay EQUAL.

* O3Diff - a person's PASS of a blocked M2b record the probe saw fail (queued_turn_taken false, and each other
           prerequisite): v0.6.26 completes it, Rust refuses it and leaves the record as it was; a PASS the probe saw
           through, and a FAIL, stay equal (car-adv evidence.rs `prerequisites`). Seat O3 adds one record per row
           family (FAMILIES: every probe module's rows), contradicted and allowed, and the measurements that are the
           person's alone (`PERSON_ONLY`), whose odd records are taken on both sides.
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


def record(step: str, observed: dict) -> bytes:
    """A blocked record of `step` observing `observed`, as the probe writes it."""
    record = {"format": "codex-auto-resume-measurement/1", "step": step, "verdict": "blocked",
              "recorded_at": "2026-11-27T10:00Z", "product_version": "0.6.26", "codex_version": "0.155.0",
              "windows_build": "10.0.26100", "observed": observed, "note": "watch it"}
    return json.dumps(record, indent=2).encode("utf-8")


def m2b_record(**seen) -> bytes:
    observed = {"goal_found": True, "goal_was_active": False, "goal_set_active": True, "queue_add_accepted": True,
                "queued_turn_taken": True, "goal_active_after": True}
    observed.update(seen)
    return record("m2b", observed)


def completion(step: str, verdict: str, seed: bytes) -> dict:
    note = "as_expected" if verdict == "pass" else "not_as_expected"
    return {"op": "ev_complete", "measurement": step, "verdict": verdict, "note": note, "codex_version": "0.155.0",
            "recorded_at": "2026-12-01T10:00Z", "dir": "$dir", "seed": {"measurement-%s.json" % step: seed.hex()}}


# Seat O3: one blocked record per row family (car-adv evidence.rs `prerequisites`, `PERSON_ONLY`) as its probe's asking
# branch writes it, and the change that contradicts a pass (None: a measurement that is the person's alone - its odd
# record is taken on both sides).
FAMILIES = [
    # measure.rs's own
    ("m3", {"queue_add_accepted": True, "correlatable": True, "thread_given": True}, {"queue_add_accepted": False}),
    ("m6", {"approvals_declined": 0, "turn_ended_by_itself": False, "unsubscribed": False, "thread_given": True}, None),
    # measure_usage.rs
    ("mu", {"windows_read": True, "count_read": True, "details_with_full_read": True, "details_left_out": True,
            "running_windows": 1, "max_drift_seconds": 0, "thread_given": False}, {"running_windows": 0}),
    ("mr", {"may_spend": True, "limit_reached": True, "has_credits": True, "first_outcome": "reset",
            "count_down_by_one": True, "five_hour_changed": False, "weekly_changed": False,
            "ordinary_usage_allowed": False, "second_outcome": "already_redeemed", "count_unchanged_on_retry": True,
            "thread_given": False}, {"second_outcome": "reset"}),
    ("mp2", {"session_opened": False, "thread_given": False}, None),
    # measure_looks.rs
    ("mipc", {"pipe_exists": False, "pipe_opened": False, "frame_read": False, "no_answer": False,
              "thread_given": False}, None),
    # measure_stage4.rs
    ("m6b", {"sandbox": "other", "approval_policy": "other", "reviewer": "other", "permission_profile_set": False,
             "approvals_declined": 0, "turn_ended_by_itself": False, "unsubscribed": False, "app_running_after": False,
             "thread_given": True}, None),
    # measure_held.rs
    ("mqp", {"conversations": 2, "held_before": 0, "accepted": 2, "queued_in_own": 2, "queued_elsewhere": 0, "taken": 2,
             "found_in_own": 2, "found_elsewhere": 1, "thread_given": True}, {"taken": 1}),
    ("mopen", {"holders_read": True, "held_before": False, "codex_running": True, "link_opened": True,
               "loaded_by_app": False, "holders": 1, "loaded_seconds": "s10_to_20", "thread_given": True},
     {"holders": 0}),
    ("msteer2", {"history_read": True, "turn_in_progress": True, "steer_calls": 1, "held_by_app": True, "holders": 1,
                 "steer_accepted": False, "answer_uncertain": True, "pipe_reached": True, "owner_found": True,
                 "app_refused": False, "version_mismatch": False, "thread_given": True}, {"answer_uncertain": False}),
    # measure_history.rs
    ("mo", {"row_read": True, "first_line_read": True, "source": "vscode", "thread_source": "user",
            "history_mode": "paginated", "originator": "ide_originator", "meta_source": "vscode",
            "cli_version_present": True, "holder": "session", "thread_given": True}, {"holder": "none"}),
    ("mtok", {"rollout_read": True, "token_events": 2, "keys_present": True, "totals_monotone": True,
              "tokens_used_column": True, "tokens_used_matches": True, "schema_read": True,
              "thread_token_read_listed": False, "thread_given": True}, {"token_events": 1}),
    # measure_scratch.rs
    ("mimg", {"add_calls": 2, "pictures_sent": 10, "local_image_accepted": False, "local_image_refusal_code": -32600,
              "data_address_accepted": True, "queued_input_items": 11, "queued_keeps_image": True, "queued_images": 9,
              "queued_keeps_all": True, "taken": True, "taken_seconds": "under_10s", "turn_started": True,
              "client_id_on_user_item": True, "thread_given": True}, {"queued_keeps_all": False}),
    ("mf", {"default_found": True, "default_differs": True, "resume_override_session_only": True,
            "restore_read_back": False, "turn_status": "completed", "thread_given": True},
     {"resume_override_session_only": False}),
    # measure_accounts.rs
    ("malr", {"account_read": True, "signed_in_before": True, "plan_before": "plus", "signed_out_seen": True,
              "signed_in_again_seen": True, "plan_after": "plus", "fresh_session_each_read": True, "reads": 15,
              "reads_failed": 0, "busy_turn_running": False, "busy_queued": False, "busy_unknown": False,
              "restart_outcome": "restarted", "codex_ended_by": "closed", "signed_in_after_restart": True,
              "plan_after_restart": "plus", "thread_given": False}, {"restart_outcome": "not_running"}),
    ("mswap", {"profiles_given": True, "app_was_running": True, "swapped": True, "signed_in_as_target": True,
               "swapped_back": True, "signed_in_as_first": True, "first_usage_read": True, "target_usage_read": True,
               "other_engine_alive": False, "other_engine_alive_open": False, "looked": True, "store_word": "usable",
               "thread_given": False}, {"swapped_back": False}),
]


def o3_cases() -> list:
    """audit0's M2b completions first, in their order (the entry's answers name their folders by index), then seat
    O3's: per family the allowed record and the contradicted one, each completed with a pass and with a fail."""
    cases = []
    for seen in ({}, {"queued_turn_taken": False}, {"goal_found": False}, {"goal_set_active": False},
                 {"queue_add_accepted": False}, {"goal_active_after": False}):
        for verdict in ("pass", "fail"):
            cases.append(completion("m2b", verdict, m2b_record(**seen)))
    for step, allowed, against in FAMILIES:
        for verdict in ("pass", "fail"):
            cases.append(completion(step, verdict, record(step, allowed)))
            if against is not None:
                cases.append(completion(step, verdict, record(step, dict(allowed, **against))))
    return cases


class O3Diff(Compare):
    def test_a_pass_against_the_probe(self):
        cases = o3_cases()
        self.held(cases)
        RECORD.append("audit0 + O3: %d completions over %d row families, a contradicted pass refused"
                      % (len(cases), 1 + len(FAMILIES)))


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
