"""Seat nt-b (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.1, 2.2 and 2.7, DECISIONS.md "The seven narrowed capabilities"):
reset_credit (MR), parallel_dispatch (MQ) and account_switch (MALR) on a Codex their measurement did not pass on, the
beta.2's Rust beside the v0.6.26 tag's own code, every answer through `intended.held`.

The reference keeps no local evidence and narrows wherever the measurement did not pass on the Codex in force: a due
credit rule asks first, P12 answers two at most, the account card hides its button. The beta.2's side runs with the
narrowing a scenario names - the advusage probe's `local` on a `make` op, the advturns world's `local` seam, advserve's
CAR_ADVSERVE_LOCAL_PROOFS - and differs only where the maintainer's answers say (Q-A, Q-B, Q-C, Q-E). Without it every probe
is v0.6.26's world, so every other diff of these families still sees the reference's answers. A PASS on the Codex in
force, a FAIL on it, Ask me first and an engine that cannot be told answer the same on both sides (EQUAL cases).

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k advnarrow_b -k Intended
    python -X utf8 tests/rustdiff/rediff_ntb.py --reference v0.6.26
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from rustdiff import advref, advsurface, advusage, intended
from rustdiff.advturns import KEY, OTHER_KEY, arm, record, scenario
from rustdiff.diffs_advturns_goaltry import GoalTryCase

SOURCE = "The seven narrowed capabilities (maintainer, 2026-12-02 ~05:00, question tool; plans/v0627-rust/NARROW-TRY-DESIGN.md)"
# A collecting run (the seat's, once, to read both answers before writing the entries): every case that differs is
# appended to this file as a JSON line instead of judged. Never set in a judging run.
COLLECT = os.environ.get("CAR_NTB_COLLECT")


def judge(test, case: str, reference, rust) -> None:
    """One case through `intended.held`, or into the collecting run's file."""
    if COLLECT:
        if json.dumps(reference, sort_keys=True) != json.dumps(rust, sort_keys=True):
            with open(COLLECT, "a", encoding="utf-8") as kept:
                kept.write(json.dumps({"test": intended.test_name(test), "case": case, "reference": reference,
                                       "rust": rust}, ensure_ascii=False) + chr(10))
        return
    intended.held(test, case, reference, rust)

# ------------------------------------------------------------------------------------------------ reset_credit (RC)

NOW = int(advusage.CLOCK)
RESET5 = NOW + 3 * 3600
ENGINE = "0.170.0"


def reply(used, reset_at, credits, allowed=False) -> dict:
    limits = {"limitId": "codex", "limitName": "ExampleUser's plan", "planType": "pro",
              "primary": {"usedPercent": used, "windowDurationMins": 300, "resetsAt": reset_at}}
    return {"reply": {"accountId": "acct_ExampleUser_1234", "planType": "pro", "rateLimitsByLimitId": {"codex": limits},
                      "ordinaryUsageAllowed": allowed,
                      "rateLimitResetCredits": {"availableCount": credits, "credits": [
                          {"id": "rc_ExampleUser", "title": "Reset credit", "description": "x",
                           "grantedAt": NOW - 86400, "expiresAt": NOW + 30 * 86400,
                           "resetType": "codexRateLimits", "status": "available"}]}}}


RESET = {"reply": {"outcome": "reset"}}
WORKED = reply(5, RESET5 + 18000, 1, True)
VIEW = {"records": [{"category": "usage_limit", "state": "waiting_reset", "detected_at": NOW - 50}]}


def credit_ops(ordinal, local, verdict=None, ask_first=False, looks=(0,)) -> list:
    made = {"make": "reset_credit", "as": "c"}
    if local is not None:
        made["local"] = local
    ops = [made, {"switches": {"verdict": dict({"mu": "pass"}, **({"mr": verdict} if verdict else {}))}},
           {"method": "add_reset_rule", "args": ["reset_credit", "codex", 300, ordinal], "kwargs": {"ask_first": ask_first}}]
    for at in looks:
        ops += [{"clock": float(NOW + at)}, {"hook": "tick", "code": "c", "args": [None]}, {"run": "c"}, {"log": True},
                {"method": "reset_rules", "kwargs": {"pending": None}}, {"method": "credit_spends"}]
    return ops


def proven(engine=ENGINE) -> dict:
    """A localproof.json where the person's own spend on `engine` was seen to work."""
    return {"format": "car-local-proof/1",
            "records": [{"route": "reset_credit.auto_spend", "engine": engine, "verified": 1, "contradicted": 0,
                         "unknown": 0, "streak": 1, "last": "verified", "last_at": float(NOW - 600)}],
            "pending": []}


def narrowed(engine=ENGINE) -> dict:
    """Seat rcnow: a localproof.json where a spend on `engine` was seen NOT to work (NARROWED: the due rule asks)."""
    return {"format": "car-local-proof/1",
            "records": [{"route": "reset_credit.auto_spend", "engine": engine, "verified": 0, "contradicted": 1,
                         "unknown": 0, "streak": 0, "last": "contradicted", "last_at": float(NOW - 600)}],
            "pending": []}


USE_NOW = [reply(100, RESET5, 2), reply(100, RESET5, 2), RESET, WORKED]
DUE = [reply(50, RESET5, 2), reply(100, RESET5, 2), reply(100, RESET5, 2), RESET, WORKED]
LOOKS = (0, 301, 901)

# (label, ops, the session's replies, the localproof.json planted (None: none), the file Rust leaves (None: none)
CREDIT = [
    # RF1: a person's Use now on an unsettled Codex - the same spend, one reading more, the evidence kept.
    ("use now, unsettled", credit_ops(0, {"engine": ENGINE}), USE_NOW, None,
     {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    # Q-C: after it, a due rule on that Codex spends on its own where the reference asks first.
    ("due rule, proven", credit_ops(1, {"engine": ENGINE}, looks=LOOKS), DUE, proven(),
     {"reset_credit.auto_spend": (2, 0, 0, 2)}),
    # Q-B: a FAIL made on another Codex is unsettled here.
    ("due rule, proven, failed elsewhere",
     credit_ops(1, {"engine": ENGINE, "measured": {"mr": ["fail", "0.160.0"]}}, verdict="fail", looks=LOOKS), DUE,
     proven(), {"reset_credit.auto_spend": (2, 0, 0, 2)}),
    # Seat rcnow (Q-C revised 2026-12-04, "일단 우리 앱이 바로 시도"): nothing recorded on the Codex in force - UNTRIED -
    # the due rule's spend is the try (the reference asks first), verified and kept PROVEN; another engine's evidence
    # leaves this one UNTRIED too.
    ("due rule, not proven", credit_ops(1, {"engine": ENGINE}, looks=LOOKS), DUE, None,
     {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    ("due rule, proven elsewhere", credit_ops(1, {"engine": ENGINE}, looks=LOOKS), DUE, proven("0.169.0"),
     {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    # The try contradicted (two credits gone): spent once, the engine NARROWED.
    ("due rule, untried, contradicted", credit_ops(1, {"engine": ENGINE}, looks=LOOKS),
     DUE[:-1] + [reply(5, RESET5 + 18000, 0, True)], None, {"reset_credit.auto_spend": (0, 1, 0, 0)}),
    # The window lags at the first reading after the try: read once more, then PROVEN. Since 733bba7c5 the second
    # reading is owed to the first check 30 s on (it no longer holds up the engine's check), so the scenario looks once
    # more after its third look (seat gate1fix): that check reads the window moved and keeps the evidence.
    ("due rule, untried, window lags", credit_ops(1, {"engine": ENGINE}, looks=LOOKS + (LOOKS[-1] + 39,)),
     DUE[:-1] + [reply(100, RESET5, 1, True), WORKED], None, {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    # EQUAL: a NARROWED engine asks first; Ask me first on an untried one asks and tries nothing.
    ("due rule, narrowed", credit_ops(1, {"engine": ENGINE}, looks=LOOKS), DUE, narrowed(),
     {"reset_credit.auto_spend": (0, 1, 0, 0)}),
    ("due rule, untried, ask me first", credit_ops(1, {"engine": ENGINE}, ask_first=True, looks=LOOKS), DUE, None,
     None),
    # EQUAL: Ask me first; a FAIL here; a PASS here; no engine.
    ("due rule, ask me first", credit_ops(1, {"engine": ENGINE}, ask_first=True, looks=LOOKS), DUE, proven(),
     {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    ("due rule, failed here",
     credit_ops(1, {"engine": ENGINE, "measured": {"mr": ["fail", ENGINE]}}, verdict="fail", looks=LOOKS), DUE,
     proven(), {"reset_credit.auto_spend": (1, 0, 0, 1)}),
    ("due rule, passed here",
     credit_ops(1, {"engine": ENGINE, "measured": {"mr": ["pass", ENGINE]}}, verdict="pass", looks=LOOKS), DUE,
     None, None),
    ("use now, no engine", credit_ops(0, {"engine": None}), USE_NOW, None, None),
    ("use now, failed here", credit_ops(0, {"engine": ENGINE, "measured": {"mr": ["fail", ENGINE]}}, verdict="fail"),
     USE_NOW, None, None),
]


def records_of(home: Path) -> dict | None:
    found = home / "config" / "advanced" / "localproof.json"
    if not found.is_file():
        return None
    value = json.loads(found.read_text(encoding="utf-8"))
    return {each["route"]: (each["verified"], each["contradicted"], each["unknown"], each["streak"])
            for each in value.get("records", []) if each.get("engine") == ENGINE}


class NarrowCreditDiff(unittest.TestCase):
    """reset_credit's look on both sides, op by op, the advanced state left, and what Rust kept as evidence."""

    @classmethod
    def setUpClass(cls):
        advusage.ensure()
        advref.package(advusage.TAG)
        cls.catalogs = str(advref.locales(advusage.TAG))
        cls.root = Path(tempfile.mkdtemp(prefix="advnarrow-b-"))
        cls.addClassCleanup(shutil.rmtree, cls.root, True)

    def run_side(self, side, home: Path, profile: Path, request_path: Path, ops, replies, planted) -> tuple:
        shutil.rmtree(home, ignore_errors=True)
        home.mkdir(parents=True)
        profile.mkdir(parents=True, exist_ok=True)
        if planted is not None:
            (home / "config" / "advanced").mkdir(parents=True, exist_ok=True)
            (home / "config" / "advanced" / "localproof.json").write_text(json.dumps(planted), encoding="utf-8")
        world = {"view": VIEW, "session": {"replies": replies}}
        request = {"home": str(home), "clock": advusage.CLOCK, "tokens": 0, "catalogs": self.catalogs, "world": world,
                   "ops": ops}
        request_path.write_text(json.dumps(request, ensure_ascii=False), encoding="utf-8")
        if side == "reference":
            done = advref.run(advusage.REFERENCE, str(request_path), profile=profile, tag=advusage.TAG, timeout=1800)
        else:
            done = subprocess.run([str(advusage.binary()), str(request_path)], capture_output=True,
                                  env=advref.environment(profile, advusage.TAG), cwd=str(profile),
                                  creationflags=advusage.NO_WINDOW, timeout=1800)
        answers = [advusage.normal(line) for line in advusage.lines_of(done, side)]
        state = home / "config" / "advanced" / "advanced.sqlite"
        return answers, (advusage.advstore.dump(state) if state.is_file() else None)

    def test_reset_credit(self):
        for label, ops, replies, planted, kept in CREDIT:
            with self.subTest(label):
                folder = self.root / label.replace(",", "").replace(" ", "-")
                home, profile, request = folder / "home", folder / "profile", folder / "request.json"
                want, want_state = self.run_side("reference", home, profile, request, ops, replies, planted)
                got, got_state = self.run_side("rust", home, profile, request, ops, replies, planted)
                self.assertEqual(len(want), len(got), label)
                for index, (one, other) in enumerate(zip(want, got)):
                    judge(self, "%s #%d %s" % (label, index, json.dumps(ops[index], sort_keys=True)[:60]), one, other)
                judge(self, "%s state" % label, want_state, got_state)
                self.assertEqual(records_of(home), kept, "%s: the evidence Rust kept" % label)
                text = (home / "config" / "advanced" / "localproof.json")
                text = text.read_text(encoding="utf-8") if text.is_file() else ""
                for planted_word in ("acct_ExampleUser", "rc_ExampleUser", "00000000-0000-4000-8000"):
                    self.assertNotIn(planted_word, text, "%s: localproof.json holds %r" % (label, planted_word))


# ------------------------------------------------------------------------------------------------ parallel_dispatch (PD)

PARALLEL = "parallel_dispatch"
TWO = ["partition", [record(), record(OTHER_KEY)]]
LOCAL = {"local": {}}


def parallel_corpus() -> list:
    return [
        # Q-E: the Workers choice at once where MQ has no record (the reference: two at most).
        scenario("pd_unsettled_workers_at_once", [PARALLEL],
                 [arm(PARALLEL), TWO, ["choose", PARALLEL, "workers", 4], TWO, ["choose", PARALLEL, "workers", 8],
                  ["partition", [record(), record(OTHER_KEY), record("c" * 64)]], ["choose", PARALLEL, "workers", 2],
                  TWO], seams=LOCAL),
        # Q-B: a FAIL made on another Codex is unsettled; a PASS made on another Codex too.
        scenario("pd_failed_elsewhere", [PARALLEL], [arm(PARALLEL), ["choose", PARALLEL, "workers", 6], TWO],
                 measured={"mq": ["fail", "0.150.0"]}, seams=LOCAL),
        scenario("pd_passed_elsewhere", [PARALLEL], [arm(PARALLEL), ["choose", PARALLEL, "workers", 5], TWO],
                 measured={"mq": ["pass", "0.150.0"]}, seams=LOCAL),
        # EQUAL: a FAIL here, a PASS here, watched only, fewer than two due.
        scenario("pd_failed_here", [PARALLEL], [arm(PARALLEL), ["choose", PARALLEL, "workers", 6], TWO],
                 measured={"mq": ["fail", "0.155.0"]}, seams=LOCAL),
        scenario("pd_passed_here", [PARALLEL], [arm(PARALLEL), ["choose", PARALLEL, "workers", 6], TWO],
                 measured={"mq": ["pass", "0.155.0"]}, seams=LOCAL),
        scenario("pd_watched_only", [PARALLEL], [arm(PARALLEL, "shadow"), ["choose", PARALLEL, "workers", 6], TWO],
                 seams=LOCAL),
        scenario("pd_one_due", [PARALLEL], [arm(PARALLEL), ["choose", PARALLEL, "workers", 6],
                                            ["partition", [record()]]], seams=LOCAL),
    ]


class NarrowParallelDiff(GoalTryCase, unittest.TestCase):
    """parallel_dispatch's P12 on a Codex MQ did not pass on, against the tag's."""

    def verdict(self, case: str, reference, rust) -> None:
        judge(self, case, reference, rust)

    def test_parallel(self):
        self.judge_all(parallel_corpus())


# ------------------------------------------------------------------------------------------------ account_switch (AS)

PRELUDE_RUST = advsurface.PRELUDE_RUST.replace(
    'spec = importlib.util', 'os.environ["CAR_ADVSERVE_LOCAL_PROOFS"] = sys.argv[3]\nspec = importlib.util', 1)
HEAD = advsurface.SCRIPT[:advsurface.SCRIPT.index("# ---------------------------------------------------------------- 1.")]

ACCOUNT = r'''
from codex_auto_resume_advanced.vocabulary import Measurement, Verdict

OLDER = "0.150.0"
ACCOUNTS = (SHIPPED["account_switch"],)


def account_view(engine):
    found = {"found": True, "version": engine} if engine else {"found": False}
    return {"status": "ok", "engine": found,
            "capabilities": {each.compat: {"state": "COMPATIBLE", "reason": "local_checks_passed"}
                             for each in ACCOUNTS if each.compat}}


def account_runtime(home, engine, table):
    paths = config.Paths(home)
    paths.ensure()
    return Runtime(paths, registry=Registry(ACCOUNTS), clock=lambda: NOW, policy=lambda: policy.NONE,
                   view=lambda: account_view(engine), measured=lambda: dict(table), catalogs=statement.CATALOGS)


def arm_at(label, runtime, engine):
    definition = runtime.registry.get("account_switch")
    found = runtime.arming.arm("account_switch", state="armed", revision=definition.revision,
                               generation=runtime.state.meta()["generation"], acknowledged_version=engine,
                               warnings=list(runtime.arming.warnings(definition)), also=[], actor="dashboard")
    say(label, found.get("done"))
    runtime.states(fresh=True)


SCENARIOS = (
    ("unsettled", ENGINE, {}),
    ("failed-elsewhere", ENGINE, {Measurement.MALR: (Verdict.FAIL, OLDER)}),
    ("passed-elsewhere", ENGINE, {Measurement.MALR: (Verdict.PASS, OLDER)}),
    ("failed-here", ENGINE, {Measurement.MALR: (Verdict.FAIL, ENGINE)}),
    ("passed-here", ENGINE, {Measurement.MALR: (Verdict.PASS, ENGINE)}),
    ("no-engine", None, {}),
)
for name, engine, table in SCENARIOS:
    runtime = account_runtime(profile / ("as-" + name), engine, table)
    bridge("AS.%s.off" % name, runtime, "advanced-account", {})
    arm_at("AS.%s.arm" % name, runtime, engine)
    bridge("AS.%s.card" % name, runtime, "advanced-account", {})
    if name not in ("passed-here",):
        bridge("AS.%s.switch" % name, runtime, "advanced-account-switch", {})
    bridge("AS.%s.restart" % name, runtime, "advanced-account-restart", {"now": True})
print("END done", flush=True)
'''


def account_lines(rust: bool) -> tuple:
    arguments = (str(advsurface.SHIM), str(advsurface.advserve()), json.dumps({"format": "car-local-proof/1",
                                                                               "records": [], "pending": []})) \
        if rust else ()
    done = advref.run((PRELUDE_RUST if rust else "") + HEAD + ACCOUNT, *arguments, timeout=900, private_temp=True)
    return (done.stdout.decode("utf-8", "replace").splitlines(), done.stderr.decode("utf-8", "replace")[-4000:],
            done.returncode)


class NarrowAccountDiff(unittest.TestCase):
    """The account card on a Codex MALR did not pass on: the tag's, and car-adv's through the advanced proxy in a world
    that keeps local evidence."""

    def test_account_card(self):
        python, python_error, python_rc = account_lines(False)
        rust, rust_error, rust_rc = account_lines(True)
        self.assertEqual(python_rc, 0, python_error)
        self.assertEqual(rust_rc, 0, rust_error)
        want = [line.partition(" ") for line in python]
        got = [line.partition(" ") for line in rust]
        self.assertEqual([label for label, _, _ in want], [label for label, _, _ in got], "the same lines, in order")
        self.assertEqual(want[-1][0] if want else None, "END", "the scenarios ran to their end")
        for (label, _, reference), (_, _, rust_said) in zip(want, got):
            judge(self, label, reference, rust_said)


if __name__ == "__main__":
    unittest.main()
