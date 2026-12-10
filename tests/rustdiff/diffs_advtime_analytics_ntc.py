"""Seat nt-c (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.6 "UA", DECISIONS.md "The seven narrowed capabilities" Q-A and Q-B):
usage_analytics' pass where the world keeps local evidence, the beta's Rust beside the v0.6.26 tag's own code.

The reference narrows on a FAIL of MTOK made on any Codex (no rollout read) and keeps no evidence. The beta's Rust,
given the product's local evidence (advtime's `proof`: the Codex in force and MTOK's table over the case home's own
localproof.json), narrows only on a FAIL made on the Codex in force, and keeps what each pass's check came to under
`usage_analytics.per_day` for that engine. Every case is judged through `intended.held`: EQUAL where both sides answer
and leave the same, INTENDED where an entry of intended.json names the case and both sides still answer what it says.
Without `proof` the Rust code is v0.6.26's (diffs_advtime_analytics' 250 walks, all EQUAL).

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k analytics_ntc -k Intended
"""
from __future__ import annotations

import json
from pathlib import Path
import shutil
import tempfile
import unittest

from rustdiff import advtime, intended

CAPABILITY = "usage_analytics"
NOW = advtime.NOW
ENGINE = "codex-cli 0.171.0"
OTHER = "codex-cli 0.167.0-alpha.3.2"
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"
SECOND = "0a1b2c3d-0001-7000-8000-000000000002"
KINDS = ("input_tokens", "cached_input_tokens", "output_tokens", "reasoning_output_tokens")
PROOF_FILE = "config/advanced/localproof.json"


def rollout(thread: str, totals: list, keyed: bool = True, ended: bool = False) -> bytes:
    """A rollout of `thread` with one token count per running total (`total_tokens` among its keys where `keyed`), and
    where `ended` its turn's task_complete after them (seat ntc: an idle conversation)."""
    lines = [json.dumps({"timestamp": "2026-11-20T00:00:00Z", "type": "session_meta",
                         "payload": {"id": thread, "cwd": "C:\\Work\\Example"}})]
    for index, total in enumerate(totals):
        usage = {kind: total for kind in KINDS}
        if keyed:
            usage["total_tokens"] = total * 4
        lines.append(json.dumps({"timestamp": "2026-11-20T0%d:00:00Z" % (index + 1), "type": "event_msg",
                                 "payload": {"type": "token_count", "info": {"total_token_usage": usage}}}))
    if ended:
        lines.append(json.dumps({"timestamp": "2026-11-20T09:00:00Z", "type": "event_msg",
                                 "payload": {"type": "task_complete", "last_agent_message": None}}))
    return ("\n".join(lines) + "\n").encode("utf-8")


def files(*rollouts, age: int = 10) -> dict:
    """The case home's rollouts, newest first by the times given, the newest last written `age` seconds before NOW."""
    found = {}
    for index, (thread, data) in enumerate(rollouts):
        name = "codex/sessions/2026/11/2%d/rollout-2026-11-2%dT00-00-00-%s.jsonl" % (index, index, thread[-4:])
        found[name] = {"hex": data.hex(), "mtime_ns": int((NOW - age - index) * 10 ** 9)}
    return found


def case(name, proof, steps, verdicts=None, clock=None, rollouts=(), age: int = 10, used=None) -> dict:
    made = {"op": "ua", "capability": CAPABILITY, "now": NOW, "homes": ["codex"], "steps": steps,
            "files": files(*rollouts, age=age), "clock": clock or [0.0], "keys": {}, "on": True, "bind": True,
            "left": [PROOF_FILE], "name": name}
    if proof is not None:
        made["proof"] = proof
    if verdicts is not None:
        made["verdicts"] = verdicts
    if used is not None:
        # Seat ntc: Codex's own threads.tokens_used of each conversation, as the Rust side's source answers it (the tag's
        # code never asks).
        made["used"] = used
    return made


PASS = [["tick"], ["run"]]
AGAIN = [["clock", NOW + 601], ["tick"], ["run"]]


def corpus() -> list:
    clean = (THREAD, rollout(THREAD, [10, 25, 40]))
    unkeyed = (THREAD, rollout(THREAD, [10, 25], keyed=False))
    down = (SECOND, rollout(SECOND, [40, 30]))
    unkeyed_second = (SECOND, rollout(SECOND, [5, 9], keyed=False))
    # Seat ntc (beta.6): an idle conversation's last total (total_tokens = 4 x the last running total) against its
    # tokens_used. A file a pass reads to its end, whose turn ended there and that was last written over a minute ago.
    idle = (THREAD, rollout(THREAD, [10, 25, 40], ended=True))
    idle_second = (SECOND, rollout(SECOND, [5, 9], ended=True))
    unmeasured = {"engine": ENGINE, "measured": {}}
    return [
        # Q-B: MTOK failed on another Codex. v0.6.26 reads no rollout; the beta reads them and keeps a clean check.
        case("fail_on_another_codex_reads_the_rollouts", {"engine": ENGINE, "measured": {"mtok": ["fail", OTHER]}},
             PASS, verdicts={"mtok": "fail"}, rollouts=[clean]),
        # A FAIL made on the Codex in force: the narrower route on both sides, nothing kept (EQUAL).
        case("fail_here_reads_nothing", {"engine": ENGINE, "measured": {"mtok": ["fail", ENGINE]}},
             PASS, verdicts={"mtok": "fail"}, rollouts=[clean]),
        # A FAIL that names no Codex in force (the engine cannot be told): narrow, nothing kept (EQUAL).
        case("fail_with_no_engine_reads_nothing", {"engine": None, "measured": {"mtok": ["fail", OTHER]}},
             PASS, verdicts={"mtok": "fail"}, rollouts=[clean]),
        # A PASS on the Codex in force: v0.6.26's pass, the file never written (EQUAL).
        case("pass_here_keeps_nothing", {"engine": ENGINE, "measured": {"mtok": ["pass", ENGINE]}},
             PASS, verdicts={"mtok": "pass"}, rollouts=[clean]),
        # Unmeasured: both read the same; the beta keeps the clean check (the file only).
        case("unmeasured_clean_pass_is_kept", {"engine": ENGINE, "measured": {}}, PASS, rollouts=[clean]),
        # Unmeasured: a count lacking total_tokens, then totals going down a pass later: UNKNOWN, then CONTRADICTED.
        case("two_failed_passes_in_a_row", {"engine": ENGINE, "measured": {}}, PASS + AGAIN,
             clock=[0.0, 0.0, 5.0, 10.0], rollouts=[unkeyed, down]),
        # A pass that read no new count keeps nothing: the second pass finds every file unchanged.
        case("an_unchanged_pass_keeps_nothing_more", {"engine": ENGINE, "measured": {}}, PASS + AGAIN,
             rollouts=[clean]),
        # Turned off: nothing read, nothing kept (EQUAL).
        case("off_keeps_nothing", {"engine": ENGINE, "measured": {"mtok": ["fail", OTHER]}},
             [["on", False]] + PASS, verdicts={"mtok": "fail"}, rollouts=[clean]),
        # Two files, one clean: verified.
        case("one_clean_file_is_enough", {"engine": ENGINE, "measured": {}}, PASS,
             rollouts=[clean, unkeyed_second]),
        # Seat ntc: an idle conversation whose tokens_used is its last total holds up (VERIFIED).
        case("an_idle_conversation_matching_tokens_used_holds_up", unmeasured, PASS, rollouts=[idle], age=120,
             used={THREAD: 160}),
        # ... and one whose tokens_used differs does not: two such passes in a row, UNKNOWN then CONTRADICTED.
        case("tokens_used_differing_twice_in_a_row", unmeasured, PASS + AGAIN, clock=[0.0, 0.0, 5.0, 10.0],
             rollouts=[idle, idle_second], age=120, used={THREAD: 161, SECOND: 35}),
        # A conversation whose turn has not ended is not compared (its tokens_used may lag): VERIFIED.
        case("a_running_conversation_is_not_compared", unmeasured, PASS, rollouts=[clean], age=120,
             used={THREAD: 1}),
        # Nor one last written less than a minute ago: VERIFIED.
        case("a_conversation_just_ended_is_not_compared", unmeasured, PASS, rollouts=[idle], age=10,
             used={THREAD: 1}),
        # Where MTOK failed here no rollout is read and nothing compared (EQUAL).
        case("fail_here_compares_nothing", {"engine": ENGINE, "measured": {"mtok": ["fail", ENGINE]}}, PASS,
             verdicts={"mtok": "fail"}, rollouts=[idle], age=120, used={THREAD: 1}),
    ]


def scrubbed(dump: dict) -> dict:
    """A home's rows with each token_files key (the digest of the rollout's resolved path, a scratch folder of its own on
    every run) said as `<file key>`: every other column is compared as it stands."""
    if dump.get("token_files"):
        dump = dict(dump, token_files=[["<file key>"] + row[1:] for row in dump["token_files"]])
    return dump


WHY = {
    "fail_on_another_codex_reads_the_rollouts": "NTC-ua-fail-elsewhere-reads",
    "unmeasured_clean_pass_is_kept": "NTC-ua-check-kept",
    "two_failed_passes_in_a_row": "NTC-ua-check-kept",
    "an_unchanged_pass_keeps_nothing_more": "NTC-ua-check-kept",
    "one_clean_file_is_enough": "NTC-ua-check-kept",
    "an_idle_conversation_matching_tokens_used_holds_up": "NTC6-ua-tokens-used",
    "tokens_used_differing_twice_in_a_row": "NTC6-ua-tokens-used",
    "a_running_conversation_is_not_compared": "NTC6-ua-tokens-used",
    "a_conversation_just_ended_is_not_compared": "NTC6-ua-tokens-used",
}


class AnalyticsLocalDiff(unittest.TestCase):
    """usage_analytics with the product's local evidence, against the tag's."""

    COLLECT: list | None = None

    def test_the_pass(self):
        cases = corpus()
        root = Path(tempfile.mkdtemp(prefix="advtime-ntc-"))
        self.addCleanup(shutil.rmtree, root, True)
        for index, made in enumerate(cases):
            made["home"] = str(root / ("case%02d" % index))
        sides = []
        for runner in (advtime.run_reference, advtime.run_rust):
            for made in cases:
                advtime.seed(Path(made["home"]), made.get("files"))
            answered = runner(cases, root)
            sides.append([{"result": result, "dump": scrubbed(advtime.dump(Path(made["home"]))),
                           "left": advtime.left(Path(made["home"]), made["left"])}
                          for made, result in zip(cases, answered)])
        self.assertEqual(len(sides[0]), len(sides[1]))
        rust_read = 0
        for made, want, got in zip(cases, *sides):
            name = made["name"]
            if made["name"] == "fail_on_another_codex_reads_the_rollouts":
                rust_read = len(got["dump"].get("token_days", ()))
            if AnalyticsLocalDiff.COLLECT is not None:
                if json.dumps(want, sort_keys=True) != json.dumps(got, sort_keys=True):
                    AnalyticsLocalDiff.COLLECT.append((name, want, got))
                continue
            intended.held(self, name, want, got)
        if AnalyticsLocalDiff.COLLECT is None:
            self.assertGreater(rust_read, 0, "the beta read the rollouts where MTOK failed on another Codex")


if __name__ == "__main__":
    unittest.main()
