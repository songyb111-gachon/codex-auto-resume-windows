"""Seat nt-a (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.4 SP and 2.5 KG): keep_going's and subagent_parent's answers on a Codex
MK or MS has no verdict for, the beta's Rust beside the v0.6.26 tag's own code.

The reference narrows both until the measurement passes on the engine in force: keep_going stops a conversation at three
continuations whatever its plan reads (`engine/keepgoing.py` `allowed`), and subagent_parent's P8 answers DEFER, so 5b
never looks (`engine/subagent.py` `tick`); there is no `localproof.json`. A scenario here is the same steps on both
sides, and the question is which differences the maintainer chose (DECISIONS.md "The seven narrowed capabilities", Q-A: local
evidence may open a wider route, never close one; Q-B: a FAIL made on another Codex no longer narrows where the capability
checks itself at runtime). Every step, the calls the fakes were asked, the journal and every other table of
advanced.sqlite are judged through `intended.held`: EQUAL where both sides answer the same, INTENDED where an entry of
intended.json names the case and both sides still answer what it says, DIFFER otherwise.

The beta's side runs with the world's `local` seam (src/advanced/rust/crates/car-adv/examples/advturns/world.rs
`narrowing_in`): the scenario's measured table, the Codex in force and the evidence in the scenario's home - what the
product's world hands both codes (`product::worlds::narrowing`). Without `local` the world is v0.6.26's plain one, so
every other advturns scenario (`diffs_advturns_cont`'s keep_going and subagent_parent among them) still sees the
reference's calls; here the plain world's and the measured cases are held EQUAL too.

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k narrowtry_a -k Intended
    python -X utf8 tests/rustdiff/rediff_nta.py --reference v0.6.26
    CAR_NTA_COLLECT=<file> ... : write every difference to <file> instead of judging (the entries are made from it)
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest

from rustdiff import advturns, intended
from rustdiff.advturns import NOW, THREAD, arm, scenario

KEEP = "keep_going"
SUBAGENT = "subagent_parent"
ENGINE = "0.155.0"
OLDER = "0.154.0"
PREFIX = "0a1b2c3d-0001-7000-8000-0000000000"
SOURCE = "The seven narrowed capabilities (maintainer, 2026-12-02 ~05:00, question tool; plans/v0627-rust/NARROW-TRY-DESIGN.md)"
DONE = int(NOW) - 100
PROGRESS = (("userMessage", 1), ("agentMessage", 1))


def thread(number) -> str:
    return "0a1b2c3d-0001-7000-8000-%012d" % number


T2 = thread(2)


def turn(turn_id="t1", ordinal=5, status="completed", kinds=PROGRESS, **more) -> dict:
    made = {"turn_id": turn_id, "status": status, "completed_at": DONE, "ordinal": ordinal,
            "kinds": [list(pair) for pair in kinds]}
    made.update(more)
    return made


def looks(times, start=NOW, every=61) -> list:
    steps = []
    for index in range(times):
        steps += [["clock", start + index * every], ["tick"], ["run"]]
    return steps


def child(number, status="failed", category="usage_limit", turn_id="c1", thread_id=None) -> dict:
    return {"thread_id": thread(100 + number) if thread_id is None else thread_id, "turn_id": turn_id,
            "status": status, "category": category}


# The same children diffs_advturns_cont gives 5b: a usage limit, a temporary error, an interruption, an auth error, one
# that completed, one with no turn, one that is no conversation and one written in capitals.
CHILDREN = [child(1), child(2, category="network_transient"), child(3, status="interrupted", category=None),
            child(4, category="terminal_auth"), child(5, status="completed", category=None),
            child(6, turn_id=None), child(7, thread_id="not-a-uuid"), child(8, thread_id=thread(108).upper())]


def proofs(*records) -> str:
    """A localproof.json as the store writes it, holding `records` ((route, engine, verified, streak), ...)."""
    return json.dumps({"format": "car-local-proof/1", "pending": [], "records": [
        {"route": route, "engine": engine, "verified": verified, "contradicted": 0, "unknown": 0, "streak": streak,
         "last": "verified", "last_at": NOW - 100} for route, engine, verified, streak in records]})


def kept(count=5, used=3, plans=None, measured=None, local=True, more=(), threads=(THREAD,), **seams) -> dict:
    """keep_going's scenario: each of `threads` kept with `count`, `used` of it spent, its latest turn made progress;
    one look, the records, the evidence."""
    steps = [arm(KEEP)] + list(more)
    for each in threads:
        steps += [["keep", each, count]] + [["kept_used", each]] * used
    steps += looks(1) + [["records"], ["localproof"]]
    made = {"turns": {each: turn() for each in threads}}
    if plans is not None:
        made["plans"] = plans
    if local is not None:
        made["local"] = {} if local is True else local
    made.update(seams)
    return {"steps": steps, "seams": made, "measured": measured or {}}


def keep_corpus() -> list:
    def made(name, **given):
        found = kept(**given)
        return scenario(name, [KEEP], found["steps"], seams=found["seams"], measured=found["measured"])
    clean = {THREAD: ["completed", "in_progress", "pending"]}
    return [
        # KF1: a plan that reads cleanly - the person's count (the fourth of five goes); the reading kept verified.
        made("kf1_clean_plan_the_persons_count", plans=clean),
        # KF2: a status the reader does not know - three, as v0.6.26; the reading kept contradicted.
        made("kf2_unknown_status_three", plans={THREAD: ["pending", "blocked"]}),
        # KF4: no plan on a fresh engine - three, nothing kept: v0.6.26's answers call for call.
        made("kf4_no_plan_fresh_engine_three"),
        # KF3: no plan where three readings in a row were verified on this engine - the person's count.
        made("kf3_no_plan_after_three_clean_readings",
             more=[["localproof_plant", "text", proofs(("keep_going.full_count", ENGINE, 3, 3))]]),
        # KF3 short: two in a row are not three.
        made("kf3_no_plan_after_two_readings_three",
             more=[["localproof_plant", "text", proofs(("keep_going.full_count", ENGINE, 2, 2))]]),
        # KF5: another engine's record opens nothing.
        made("kf5_another_engines_record_opens_nothing",
             more=[["localproof_plant", "text", proofs(("keep_going.full_count", OLDER, 3, 3))]]),
        # KF6: a damaged file is refused and kept: the clean plan's conversation alone; the no-plan one three.
        made("kf6_damaged_file_per_conversation_check_only", plans=clean, threads=(THREAD, T2),
             more=[["localproof_plant", "text", "{not json"]]),
        # An engine that cannot be told: the plan's own check, nothing kept.
        made("kg_engine_not_told_checks_the_plan_alone", plans=clean, local={"engine": None}),
        # A table that cannot be read widens nothing.
        made("kg_table_unreadable_three", plans=clean, local={"table": False}),
        # MK PASS here, MK FAIL here: v0.6.26's answers, the file never written.
        made("kg_mk_pass_here_is_the_tags", plans=clean, measured={"mk": ["pass", ENGINE]}),
        made("kg_mk_fail_here_is_the_tags", plans=clean, measured={"mk": ["fail", ENGINE]}),
        # Q-B: MK FAIL on another Codex - the plan's own check.
        made("kg_mk_fail_elsewhere_checks_the_plan", plans=clean, measured={"mk": ["fail", OLDER]}),
        # The plain world (no `local`: every world but the product's) is v0.6.26's.
        made("kg_plain_world_is_the_tags", plans=clean, local=None),
    ]


def sub(steps, measured=None, local=True, children=None, **more) -> dict:
    seams = {"recent": [THREAD], "children": {THREAD: CHILDREN if children is None else children},
             "turns": {THREAD: turn()}}
    if local is not None:
        seams["local"] = {} if local is True else local
    seams.update(more)
    return {"steps": [arm(SUBAGENT)] + steps, "seams": seams, "measured": measured or {}}


def subagent_corpus() -> list:
    def made(name, steps, **given):
        found = sub(steps, **given)
        return scenario(name, [SUBAGENT], found["steps"], seams=found["seams"], measured=found["measured"])
    twice = looks(2) + [["records"], ["localproof"]]
    return [
        # SF1: the same stopped children seen on two looks 61 s apart - one follow-up with their lines, kept verified.
        made("sf1_seen_twice_one_follow_up", twice + looks(1, NOW + 122) + [["records"]]),
        # SF2: seen once, then gone - nothing.
        made("sf2_seen_once_then_gone", looks(1) + [["seam", "children", {THREAD: [child(5, "completed", None)]}]]
             + looks(1, NOW + 61) + [["records"], ["localproof"]]),
        # SF4: the lineage reading raises (a missing table) - nothing; kept contradicted.
        made("sf4_lineage_raises_adds_nothing", twice, children="raise"),
        # SF4: a child's status is a word the reader does not know - nothing; kept contradicted.
        made("sf4_unknown_child_status_adds_nothing", twice, children=CHILDREN + [child(9, status="paused")]),
        # MS PASS here: v0.6.26's look (one look is enough, nothing kept); MS FAIL here: no look.
        made("sp_ms_pass_here_is_the_tags", twice, measured={"ms": ["pass", ENGINE]}),
        made("sp_ms_fail_here_is_the_tags", twice, measured={"ms": ["fail", ENGINE]}),
        # Q-B: MS FAIL on another Codex - the self-checked look.
        made("sp_ms_fail_elsewhere_self_checks", twice, measured={"ms": ["fail", OLDER]}),
        # The plain world waits for MS, as v0.6.26.
        made("sp_plain_world_waits_for_ms", twice, local=None),
        # A table that cannot be read: no look.
        made("sp_table_unreadable_no_look", twice, local={"table": False}),
    ]


def restart_corpus() -> list:
    """SF5: a restart (a new process over the same home) between the two looks - the first sighting was memory only."""
    found = sub(looks(1))
    first = scenario("sf5_restart_1", [SUBAGENT], found["steps"], seams=found["seams"])
    second = scenario("sf5_restart_2", [SUBAGENT], [["states", True]] + looks(1, NOW + 61) + [["records"]],
                      seams=found["seams"])
    third = scenario("sf5_restart_3", [SUBAGENT], [["states", True]] + looks(1, NOW + 122) + [["records"], ["localproof"]],
                     seams=found["seams"])
    return [[first, second, third]]


# ------------------------------------------------------------------------------------------------ the entries

# Which entry each scenario's differences rest on (id, the summary a person notices). Scenarios not named here must be
# EQUAL in every case.
WHY: dict[str, tuple[str, str]] = {
    "kf1_clean_plan_the_persons_count": (
        "NTA-kg-clean-plan-full-count",
        "keep_going on a Codex MK was not measured on: a conversation whose plan reads with every step's status understood "
        "is kept going up to the person's count, not three, and the reading is kept in localproof.json; v0.6.26 stops it "
        "at three."),
    "kg_engine_not_told_checks_the_plan_alone": (
        "NTA-kg-clean-plan-full-count", ""),
    "kg_mk_fail_elsewhere_checks_the_plan": (
        "NTA-kg-fail-elsewhere-is-unsettled",
        "Q-B: an MK FAIL made on another Codex no longer keeps keep_going to three on this one; the plan's own reading "
        "decides, as where MK was never measured. v0.6.26 narrows on a FAIL made anywhere."),
    "kf2_unknown_status_three": (
        "NTA-kg-readings-kept",
        "keep_going's plan readings on a Codex MK was not measured on are kept per engine in localproof.json (verified, "
        "contradicted); the conversation's answers are v0.6.26's where the reading does not open the wider route. v0.6.26 "
        "keeps no such file."),
    "kf6_damaged_file_per_conversation_check_only": (
        "NTA-kg-clean-plan-full-count", ""),
    "kf3_no_plan_after_three_clean_readings": (
        "NTA-kg-no-plan-after-k-readings",
        "keep_going on a Codex MK was not measured on: a conversation with no plan is kept going up to the person's count "
        "once three plan readings in a row were verified on that Codex; v0.6.26 stops it at three."),
    "sf1_seen_twice_one_follow_up": (
        "NTA-sp-follow-up-after-two-looks",
        "subagent_parent on a Codex MS was not measured on: 5b looks once a minute, checks its reading of the subagents "
        "and sends the parent one follow-up once the same stopped subagent has been seen on two looks at least 30 s "
        "apart; the outcome is kept in localproof.json. v0.6.26 never looks until MS passed."),
    "sp_ms_fail_elsewhere_self_checks": (
        "NTA-sp-fail-elsewhere-is-unsettled",
        "Q-B: an MS FAIL made on another Codex no longer stops 5b on this one; the self-checked look runs as where MS was "
        "never measured. v0.6.26 narrows on a FAIL made anywhere."),
    "sf2_seen_once_then_gone": (
        "NTA-sp-self-checked-look-sends-nothing",
        "subagent_parent on a Codex MS was not measured on: the self-checked look reads the conversations and their "
        "subagents each minute but sends nothing where a stopped subagent was seen only once, or where the reading fails "
        "its check (kept as contradicted). v0.6.26 does not look at all (P8 answers DEFER)."),
    "sf4_lineage_raises_adds_nothing": ("NTA-sp-self-checked-look-sends-nothing", ""),
    "sf4_unknown_child_status_adds_nothing": ("NTA-sp-self-checked-look-sends-nothing", ""),
    "sf5_restart_1": (
        "NTA-sp-restart-starts-again",
        "subagent_parent on a Codex MS was not measured on: a restart between the two looks forgets the first sighting (it "
        "is memory only), so the follow-up waits for two more looks; v0.6.26 never looks."),
}


# ------------------------------------------------------------------------------------------------ judging


def short(value) -> str:
    return json.dumps(value, separators=(",", ":"), sort_keys=True, ensure_ascii=False).replace(PREFIX, "T")


def journal_of(dumped: dict) -> list:
    rows = dumped.get("journal", [])
    return ["%s %s %s %s %s @%s" % (code, capability, point, answer, reason, round(when - NOW, 1))
            for _, when, capability, code, reason, _, point, answer in rows]


def rest_of(dumped: dict) -> dict:
    return {table: rows for table, rows in dumped.items() if table != "journal"}


COLLECTED: list = []


class NarrowTryCase(advturns.AdvTurnsCase):
    """`judge(scenario)`: both sides, step by step, through `intended.held` (or gathered, under CAR_NTA_COLLECT)."""

    def judge(self, parts) -> None:
        parts = parts if isinstance(parts, list) else [parts]
        scratch = Path(tempfile.mkdtemp(prefix="advturns-narrowtry-a-"))
        self.addCleanup(shutil.rmtree, scratch, True)
        catalogs = scratch / "catalogs"
        reference_home, rust_home = scratch / "reference-home", scratch / "rust-home"
        name = parts[0]["name"]
        steps, reference_all, rust_all, reference_calls, rust_calls = [], [], [], [], []
        for part in parts:
            want = advturns.run_reference(part, reference_home, catalogs, scratch)
            got = advturns.run_rust(part, rust_home, catalogs)
            steps += part["steps"]
            reference_all += want["results"]
            rust_all += got["results"]
            reference_calls += [short(call) for call in want["asked"]]
            rust_calls += [short(call) for call in got["asked"]]
            self.assertEqual(len(want["results"]), len(got["results"]), name)
        for index, (want, got) in enumerate(zip(reference_all, rust_all)):
            self.verdict("%s #%d %s" % (name, index, steps[index][0]), want, got)
        self.verdict("%s calls" % name, reference_calls, rust_calls)
        want_rows, got_rows = advturns.dump(reference_home), advturns.dump(rust_home)
        self.verdict("%s journal" % name, journal_of(want_rows), journal_of(got_rows))
        self.verdict("%s tables" % name, rest_of(want_rows), rest_of(got_rows))
        self.content_free(rust_home)

    def content_free(self, home: Path) -> None:
        """No conversation id, no word of a continuation and no interruption id in the evidence."""
        found = home / "config" / "advanced" / "localproof.json"
        text = found.read_text(encoding="utf-8") if found.is_file() else ""
        for planted in (PREFIX, "Carry on", "Subagent", THREAD):
            self.assertNotIn(planted, text, "localproof.json holds %r" % planted)

    def verdict(self, case: str, reference, rust) -> None:
        if os.environ.get("CAR_NTA_COLLECT"):
            if json.dumps(reference, sort_keys=True) != json.dumps(rust, sort_keys=True):
                COLLECTED.append((intended.test_name(self), case, reference, rust))
            return
        intended.held(self, case, reference, rust)

    def judge_all(self, corpus) -> None:
        only = [each for each in os.environ.get("CODEX_AR_ADVTURNS_ONLY", "").split(",") if each]
        for made in corpus:
            label = made[0]["name"] if isinstance(made, list) else made["name"]
            if only and label not in only:
                continue
            with self.subTest(label):
                self.judge(made)

    @classmethod
    def tearDownClass(cls) -> None:
        target = os.environ.get("CAR_NTA_COLLECT")
        if target:
            Path(target).write_text(json.dumps(COLLECTED, ensure_ascii=False, sort_keys=True), encoding="utf-8")


class NarrowTryDiff(NarrowTryCase, unittest.TestCase):
    """keep_going and subagent_parent on a Codex MK or MS was not measured on, against the tag's."""

    def test_keep_going(self):
        self.judge_all(keep_corpus())

    def test_subagent(self):
        self.judge_all(subagent_corpus())

    def test_restart(self):
        self.judge_all(restart_corpus())


def entries(collected: list) -> list:
    """intended.json's entries for what a collecting run gathered: each scenario's differences under its WHY entry (a
    difference in a scenario WHY does not name is left out, so the judged run fails on it)."""
    made: dict[str, dict] = {}
    for (family, test), case, reference, rust in collected:
        name = case.split(" ")[0]
        base = name.rsplit("_", 1)[0] + "_1" if name.startswith("sf5_restart_") else name
        if base not in WHY:
            continue
        ident, _ = WHY[base]
        summary = next(text for key, (each, text) in WHY.items() if each == ident and text)
        entry = made.setdefault(ident, {"id": ident, "source": {"file": "DECISIONS.md", "text": SOURCE},
                                        "family": family, "test": test, "cases": {}, "summary": summary})
        entry["cases"][case] = {"reference": reference, "rust": rust}
    return list(made.values())


if __name__ == "__main__":
    unittest.main()
