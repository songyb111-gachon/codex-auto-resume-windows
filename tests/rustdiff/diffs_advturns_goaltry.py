"""Seat GF4 (v0.6.27 beta, #70's Goal try, verify and fall back): goal_continuation's plug answers on a Codex M2b was not
made on, the beta's Rust beside the v0.6.26 tag's own code.

The reference never tries: where M2b has no record for the Codex in force (or a PASS on another Codex) its P5 `sender`
answers DEFER, core sends the ordinary continuation, and there is no P23 (`verify` is not a point it knows) and no
`goaltries.json`. So a scenario here is the same steps on both sides - the reference's answers are v0.6.26's, narrowed
to the ordinary continuation - and the question is which differences the maintainer chose (DECISIONS.md "Goal continuation on
unmeasured engines: try, verify, fall back", "Maintainer picks 2026-11-29": try every time, a 150 s window, no 10-minute hold
after a take-back). Every step, the calls the fakes were asked and the journal of each scenario is judged through
`intended.held`: EQUAL where both sides answer the same, INTENDED where an entry of intended.json names the case and both
sides still answer what it says, DIFFER otherwise. Every other table of advanced.sqlite must be equal.

The beta's side runs with the world's `try` seam (src/advanced/rust/crates/car-adv/examples/advturns/world.rs
`goal_world_in`): M2b as the route's word over the scenario's measurements, the app's hold, the Codex in force and the
tries' own file in the scenario's home - the three seams v0.6.26's world does not have. Without `try` the world is the
plain one, so every other advturns scenario still sees the reference's calls (a mutation of this file's families: the
seam left on in the plain world makes an EQUAL case differ).

What these scenarios reach is the plug; core's half (P23's withdrawal, the settle and the release) is GF1's
`diffs_engine_channel` and car-scheduler's `tests/channel.rs`, and the real watch over the real plug is GF2's
`goaltry_world.rs`. The tests here that need core's own store - the try after a recovery claim has attached advanced.sqlite -
are car-adv's `tests/goaltry_claim.rs`.

    python -X utf8 tests/rustdiff/run.py --build --reference v0.6.26 --reference-python bundled -k goaltry -k Intended
    python -X utf8 tests/rustdiff/rediff_goal.py --reference v0.6.26
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest

from rustdiff import advdiff, advturns, intended
from rustdiff.advturns import KEY, NOW, OTHER_KEY, arm, record, scenario

GOAL = "goal_continuation"
LIMITED, ACTIVE = "usage_limited", "active"
CLIENT = "0a1b2c3d-0002-4000-8000-000000000001"
QUEUED = "0a1b2c3d-0003-4000-8000-000000000001"
ENGINE = "0.155.0"
PLANTED = "goal-planted-4c1d9e"
SOURCE = "Goal continuation on unmeasured engines: try, verify, fall back (maintainer 2026-11-28, issue #70)"
PICKS = "Maintainer picks 2026-11-29 (live acceptance of the alpha; #70 Goal try-verify-fallback)"
NARROWED = "The seven narrowed capabilities (maintainer, 2026-12-02 ~05:00, question tool; plans/v0627-rust/NARROW-TRY-DESIGN.md)"
PREFIX = "0a1b2c3d-0001-7000-8000-0000000000"
SESSION = {"session": {"answers": {"thread/goal/set": [{}], "thread/queue/add": [{"id": QUEUED}]}}}


def thread(number) -> str:
    return "0a1b2c3d-0001-7000-8000-%012d" % number


def usage(number, key=KEY, **more) -> dict:
    return record(key, thread(number), **dict({"category": "usage_limit", "holder": "app_free"}, **more))


def sender(number, key=KEY) -> list:
    return ["ask", "sender", usage(number, key)]


def send(number, key=KEY) -> list:
    return ["send", usage(number, key), thread(number), "Carry on.", CLIENT]


def verify(number, after, key=KEY) -> list:
    """P23 as core asks it: the row and its own clock (`now`)."""
    return ["ask", "verify", usage(number, key, now=NOW + after)]


def moved(number, to, key=KEY, **more) -> list:
    """P14: the row (as the store holds it, `more` its fields) moved to the state `to`."""
    return ["moved", usage(number, key, **more), to]


def released(number, key=KEY) -> list:
    """Core's release of a take-back to waiting: the row as the store holds it, then P14's move out of it."""
    return moved(number, "waiting_poll", key, state="withdrawn_unconfirmed", last_error="channel_not_taken",
                 withdraw_reason="not_delivered_on_open")


def at(seconds) -> list:
    return ["clock", NOW + seconds]


def tried(held=True, **more) -> dict:
    """The world's try seam: the app holds the conversations in `held` (a dict of thread -> bool) or all of them."""
    return dict({"held": held}, **more)


def plain_goal(number) -> dict:
    """The goal of a send that works: usage_limited at the sender step, at the send's own P5, at its look before the set,
    active after the set (the last read repeats)."""
    return {thread(number): [LIMITED, LIMITED, LIMITED, ACTIVE]}


# ------------------------------------------------------------------------------------------------ the scenarios

# Each scenario of a family may differ from the reference only through the entries of intended.json that name its steps;
# WHY says, for the entries a collecting run writes, which maintainer's word each rests on and what a person notices.
WHY: dict[str, tuple[str, str, str]] = {}


def why(name, ident, source, summary) -> None:
    WHY[name] = (ident, source, summary)


def route_corpus() -> list:
    """P5 on every M2b word (GOAL-FALLBACK-DESIGN 2.1) and the conditions of 2.2: a try only where M2b has no PASS on this
    Codex and no FAIL made on it (beta.2, Q-B: a FAIL made elsewhere is tried), the goal reads usage_limited and the app
    holds the conversation."""
    out = [
        # The ordinary continuation on an unmeasured engine is the reference's answer; the beta tries the Goal channel.
        scenario("route_no_verdict", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("route_pass_on_another_codex", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 measured={"m2b": ["pass", "0.154.0"]},
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("route_automatic_check_pass_is_no_pass", [GOAL], [arm(GOAL), sender(41), ["tries"]],
                 seams={"try": tried(auto={"m2b": "pass"}), "goals": plain_goal(41), **SESSION}),
        # The plain world (no `try` seam: what every other advturns scenario runs in) tries nothing, whatever M2b says.
        scenario("route_plain_world_tries_nothing", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 seams={"goals": plain_goal(41), **SESSION}),
        # Where M2b settled the beta's answers are v0.6.26's, call for call (no entry, no file, no extra look).
        # (No sender step: the reference's own channel answers `said` as a route object, the harness's long-standing
        # reading; the send asks P5 itself and every call and row is compared.)
        scenario("route_pass_here_is_the_tags_channel", [GOAL], [arm(GOAL), send(41), ["tries"]],
                 measured={"m2b": ["pass", ENGINE]},
                 seams={"try": tried(), "goals": {thread(41): [LIMITED, LIMITED, ACTIVE]}, **SESSION}),
        scenario("route_fail_here_defers", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 measured={"m2b": ["fail", ENGINE]}, seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # v0.6.27 beta.2 (seat nt-c, Q-B "and M2b"): a FAIL made only on another Codex no longer narrows - tried, where
        # v0.6.26 (and the first beta) answered DEFER.
        scenario("route_fail_on_another_codex_tries", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 measured={"m2b": ["fail", "0.154.0"]}, seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("route_automatic_check_gone_defers", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                 seams={"try": tried(auto={"m2b": "fail"}), "goals": plain_goal(41), **SESSION}),
        # 2.2: the conditions that make the try DEFER, as the reference does.
        scenario("route_the_app_does_not_hold_it", [GOAL],
                 [arm(GOAL), sender(41), sender(42), sender(43), ["tries"]],
                 seams={"try": tried({thread(41): False, thread(42): None}), "goals": plain_goal(41), **SESSION}),
        scenario("route_the_engine_cannot_be_told", [GOAL], [arm(GOAL), sender(41), ["tries"]],
                 seams={"try": tried(engine=None), "goals": plain_goal(41), **SESSION}),
        scenario("route_the_goal_is_not_usage_limited", [GOAL],
                 [arm(GOAL), sender(41), sender(42), sender(43), sender(44), ["tries"]],
                 seams={"try": tried(), "goals": {thread(41): ACTIVE, thread(42): "paused", thread(43): "raise",
                                                  thread(44): "complete"}, **SESSION}),
        # Off, watched, never armed, and an edition without the capability: nothing is tried.
        scenario("route_watched", [GOAL], [arm(GOAL, "shadow"), sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("route_never_armed", [GOAL], [sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("route_no_capability", [], [sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # Every interruption is asked, and tries, again: nothing a try recorded changes the answer (the maintainer's Q1).
        scenario("route_two_interruptions_each_try", [GOAL],
                 [arm(GOAL), sender(41), sender(41, OTHER_KEY), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
    ]
    why("route_no_verdict", "GF4-route-try-on-unmeasured-engine", SOURCE,
        "Where M2b was never made on this Codex and the app holds the conversation, the goal channel is tried (the goal set "
        "active, the continuation queued, an entry kept) where v0.6.26 sends the ordinary continuation.")
    why("route_pass_on_another_codex", "GF4-route-try-on-unmeasured-engine", SOURCE, "")
    why("route_automatic_check_pass_is_no_pass", "GF4-route-try-on-unmeasured-engine", SOURCE, "")
    why("route_watched", "GF4-route-watched-would-try", SOURCE,
        "Watched (not on): where the beta would try, the journal says it would have and the goal is read; nothing is sent "
        "or written. v0.6.26 answers DEFER and journals nothing.")
    why("route_the_goal_is_not_usage_limited", "GF4-route-reads-the-goal-first", SOURCE,
        "On a Codex M2b was not made on, the beta reads the conversation's goal before deciding there is nothing to try; "
        "v0.6.26 does not look (the answer is the same: the ordinary continuation).")
    why("route_two_interruptions_each_try", "GF4-route-try-on-unmeasured-engine", PICKS, "")
    why("route_fail_on_another_codex_tries", "NTC-m2b-fail-elsewhere-tried", NARROWED,
        "Where M2b failed only on another version of Codex and the app holds the conversation, the goal channel is tried "
        "on the version in force (the goal set active, the continuation queued, an entry kept); v0.6.26 and the first "
        "beta sent the ordinary continuation. A FAIL made on the version in force still defers.")
    return out


def lifecycle_corpus() -> list:
    """The life of one try as the plug sees it: P5 names it, the channel sends and writes its entry, P23 (`verify`) asks
    whether to take it back, P14 (`moved`) records what it came to (E1-E8, F1-F13)."""
    out = [
        # F1: taken in time. P23 stays DEFER inside the window; a turn started: WORKED. P3 holds while the entry is SENT,
        # as the reference holds while the goal runs. The next interruption tries again.
        scenario("f1_taken_in_time_worked", [GOAL],
                 [arm(GOAL), sender(41), send(41), ["tries"], at(5), verify(41, 5), at(8),
                  ["seam", "goals", {thread(41): ACTIVE, thread(42): [LIMITED]}],
                  ["ask", "gates", "thread_available", usage(41), {}],
                  moved(41, "turn_started"), ["tries"], sender(42, OTHER_KEY), ["tries"]],
                 seams={"try": tried(), "goals": dict(plain_goal(41), **{thread(42): [LIMITED]}), **SESSION}),
        # F2: never taken. DEFER at 60 s (the old window) and 149.9 s, NOT_CONFIRMED at 150 s; core takes it back and
        # releases it; DID_NOT is recorded; the interruption is not tried again; P3 does not hold it (the maintainer's Q3).
        scenario("f2_never_taken_taken_back_at_150_s", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(60), verify(41, 60), at(149.9), verify(41, 149.9), at(150),
                  verify(41, 150), ["tries"], moved(41, "withdrawn_unconfirmed", withdraw_reason="not_delivered_on_open"),
                  released(41), ["tries"], sender(41),
                  ["seam", "goals", {thread(41): ACTIVE}], ["ask", "gates", "thread_available", usage(41), {}]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # F2c: three interruptions, each not taken: three tries, three take-backs, did_not 3.
        scenario("f2c_not_taken_every_time_is_tried_every_time", [GOAL],
                 [arm(GOAL)]
                 + [step for number in (41, 42, 43)
                    for step in (sender(number, "%064x" % number), send(number, "%064x" % number),
                                 at(160 * (number - 40)), verify(number, 160 * (number - 40), "%064x" % number),
                                 released(number, "%064x" % number))]
                 + [["tries"]],
                 seams={"try": tried(), "goals": {thread(number): plain_goal(number)[thread(number)] for number in (41, 42, 43)},
                        **SESSION}),
        # F3: taken but no turn started: UNKNOWN; core never sends it again.
        scenario("f3_taken_with_no_turn_unknown", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(30), verify(41, 30), moved(41, "submission_unknown"), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # F4: the goal ended while queued: taken back at once, and no count; F4b: ended after the turn started: DID_NOT.
        scenario("f4_goal_ended_while_queued", [GOAL],
                 [arm(GOAL), sender(41), send(41), sender(42, OTHER_KEY), send(42, OTHER_KEY), at(5),
                  verify(41, 5), verify(42, 5, OTHER_KEY), released(41), released(42, OTHER_KEY), ["tries"]],
                 seams={"try": tried(), "goals": {thread(41): [LIMITED, LIMITED, LIMITED, ACTIVE, "complete"],
                                                  thread(42): [LIMITED, LIMITED, LIMITED, ACTIVE, "paused"]},
                        **SESSION}),
        scenario("f4_goal_cleared_decides_nothing", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(5), ["seam", "goals", {thread(41): None}], verify(41, 5),
                  at(150), verify(41, 150), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("f4b_goal_ended_after_the_turn_started", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(5), ["seam", "goals", {thread(41): "paused"}],
                  moved(41, "turn_started"), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # F5: another goal took its place while queued: taken back; neither goal's id reaches the file.
        scenario("f5_goal_replaced_while_queued", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(5),
                  ["seam", "goals", {thread(41): {"goal_id": "goal-other-77", "status": ACTIVE}}], verify(41, 5),
                  released(41), ["tries"]],
                 seams={"try": tried(), "goals": {thread(41): [{"goal_id": PLANTED, "status": LIMITED}] * 3
                                                 + [{"goal_id": PLANTED, "status": ACTIVE}]}, **SESSION}),
        # F6, F7: a delete that fails or cannot be confirmed ends unknown and sends nothing; deleted but it ran anyway is
        # the turn started (WORKED); F11: any other end is VOID, nothing counted.
        scenario("f6_f7_a_take_back_that_cannot_be_confirmed", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(150), verify(41, 150),
                  moved(41, "withdrawn_unconfirmed", withdraw_reason="not_delivered_on_open"),
                  moved(41, "submission_unknown", state="withdrawn_unconfirmed", last_error="queue_cleanup_unconfirmed"),
                  ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("f7c_deleted_but_it_ran_anyway", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(150), verify(41, 150), ["tries"],
                  moved(41, "turn_started", state="withdrawn_unconfirmed", last_error="channel_not_taken"), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("f11_core_reasons_end_the_try_void", [GOAL],
                 [arm(GOAL), sender(41), send(41), sender(42, OTHER_KEY), send(42, OTHER_KEY),
                  moved(41, "cancelled"), moved(42, "superseded", OTHER_KEY), ["tries"]],
                 seams={"try": tried(), "goals": {**plain_goal(41), **plain_goal(42)}, **SESSION}),
        # F9: the Codex in force changed mid-attempt.
        scenario("f9_engine_changed_mid_attempt", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(5), ["seam", "try", tried(engine="0.156.0")], verify(41, 5),
                  released(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # F13: the clock moved back.
        scenario("f13_clock_moved_back", [GOAL],
                 [arm(GOAL), sender(41), send(41), at(-30), verify(41, -30), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        # The channel's own refusals: not_started drops the entry (VOID) and counts nothing.
        scenario("send_refused_by_codex_drops_the_entry", [GOAL],
                 [arm(GOAL), sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41),
                        "session": {"answers": {"thread/goal/set": ["refused"], "thread/queue/add": [{"id": QUEUED}]}}}),
        scenario("send_with_the_goal_changed_under_it_is_unknown", [GOAL],
                 [arm(GOAL), sender(41), send(41), ["tries"], at(5), verify(41, 5)],
                 seams={"try": tried(), "goals": {thread(41): [LIMITED, LIMITED, LIMITED, "paused"]}, **SESSION}),
    ]
    why("f1_taken_in_time_worked", "GF4-f1-taken-in-time", SOURCE,
        "Taken in time: the beta tries the channel, finds it taken (a turn started on the same goal) and counts it worked; "
        "the next interruption tries again. v0.6.26 sends the ordinary continuation.")
    why("f2_never_taken_taken_back_at_150_s", "GF4-f2-never-taken", PICKS,
        "Not taken: the beta takes it back at 150 s, records did_not, sends the ordinary continuation once released and "
        "does not hold it for the goal's runtime. v0.6.26 has no verify and no hold-skip.")
    why("f2c_not_taken_every_time_is_tried_every_time", "GF4-f2c-tried-every-time", PICKS,
        "Three untaken tries in a row: each is tried, taken back and counted (did_not 3); nothing a try recorded stops the "
        "next one (the maintainer's 'try again every time').")
    why("f3_taken_with_no_turn_unknown", "GF4-f3-taken-no-turn", SOURCE,
        "Taken with no turn: counted unknown and never sent again; v0.6.26 has no try.")
    why("f4_goal_ended_while_queued", "GF4-f4-goal-ended-while-queued", SOURCE,
        "The goal ended while the try was queued: taken back at once and counted for nothing.")
    why("f4_goal_cleared_decides_nothing", "GF4-f4-goal-ended-while-queued", SOURCE, "")
    why("f4b_goal_ended_after_the_turn_started", "GF4-f4-goal-ended-while-queued", SOURCE,
        "The goal ended after the turn started: counted did_not.")
    why("f5_goal_replaced_while_queued", "GF4-f5-goal-replaced", SOURCE,
        "Another goal replaced it while queued: taken back; neither id is kept (digests only).")
    why("f6_f7_a_take_back_that_cannot_be_confirmed", "GF4-f6-f7-take-back-unconfirmed", SOURCE,
        "A take-back core could not confirm ends unknown; nothing is sent twice.")
    why("f7c_deleted_but_it_ran_anyway", "GF4-f6-f7-take-back-unconfirmed", SOURCE,
        "Deleted but it ran anyway: counted worked, nothing more is sent.")
    why("f11_core_reasons_end_the_try_void", "GF4-f11-core-reason-void", SOURCE,
        "A cancelled or superseded record ends the try with nothing counted.")
    why("f9_engine_changed_mid_attempt", "GF4-f9-engine-changed", SOURCE,
        "The Codex changed mid-attempt: taken back, counted for neither engine.")
    why("f13_clock_moved_back", "GF4-f13-clock-moved-back", SOURCE,
        "A clock moved back counts as not taken: taken back.")
    why("send_refused_by_codex_drops_the_entry", "GF4-send-not-started", SOURCE,
        "A set Codex refused drops the entry and counts nothing.")
    why("send_with_the_goal_changed_under_it_is_unknown", "GF4-send-not-started", SOURCE,
        "A goal that is not active after the set leaves an unknown send and an entry P23 judges.")
    return out


def file_corpus() -> list:
    """F10: the file the tries are kept in. A file that is there but cannot be read (a folder in its place), is damaged or
    is out of shape is REFUSED (REVIEW-gf GFR-3n, seat GF2): no try is made while it stands and it is never overwritten,
    so P5 answers as v0.6.26 does and the ordinary continuation goes; only P23, which v0.6.26 does not have, differs.
    (Seat beta1: GF4 wrote these before GFR-3n, when such a file was read as empty and replaced.)"""
    why("f10_damaged_file_is_refused_and_kept", "GF4-f10-the-tries-file", SOURCE,
        "A tries file that is there but cannot be read, or is damaged, is refused and kept as it is: no try is made, the "
        "ordinary continuation goes as in v0.6.26; P23 (which v0.6.26 does not have) answers DEFER.")
    return [
        scenario("f10_unwritable_file_is_refused_and_never_sends", [GOAL],
                 [arm(GOAL), ["tries_plant", "dir"], sender(41), send(41), sender(41, OTHER_KEY), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("f10_damaged_file_is_refused_and_kept", [GOAL],
                 [arm(GOAL), ["tries_plant", "text", "{not json"], sender(41), send(41), ["tries"], at(150),
                  verify(41, 150), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
        scenario("f10_file_of_the_wrong_shape_is_refused_and_kept", [GOAL],
                 [arm(GOAL), ["tries_plant", "text", json.dumps({"format": "car-goal-tries/1", "engines": 3,
                                                                  "pending": "x"})],
                  sender(41), send(41), ["tries"]],
                 seams={"try": tried(), "goals": plain_goal(41), **SESSION}),
    ]


def restart_corpus() -> list:
    """F8: a restart (a new process over the same home) between the add and P23, and again after the take-back: the file
    drives P23 and P14, one add and one ordinary send in all. Each item is parts (scenarios run one after another on the
    same two homes)."""
    first = scenario("f8_restart_1", [GOAL], [arm(GOAL), sender(41), send(41), ["tries"]],
                     seams={"try": tried(), "goals": plain_goal(41), **SESSION})
    second = scenario("f8_restart_2", [GOAL], [["states", True], at(150), verify(41, 150), ["tries"]],
                      seams={"try": tried(), "goals": {thread(41): ACTIVE}, **SESSION})
    third = scenario("f8_restart_3", [GOAL], [["states", True], at(300), released(41), ["tries"], sender(41),
                                              ["seam", "goals", {thread(41): ACTIVE}],
                                              ["ask", "gates", "thread_available", usage(41), {}]],
                     seams={"try": tried(), "goals": {thread(41): LIMITED}, **SESSION})
    why("f8_restart_1", "GF4-f8-restart", SOURCE,
        "A restart (a new process over the same home) after the add and again after the take-back loses nothing: the file "
        "drives P23 and P14 and the interruption is not tried twice. v0.6.26 has neither the entry nor P23.")
    return [[first, second, third]]


# ------------------------------------------------------------------------------------------------ judging


def short(value) -> str:
    """One call of a fake or one answer as a short, injective string (the fixtures' thread prefix shortened)."""
    return json.dumps(value, separators=(",", ":"), sort_keys=True, ensure_ascii=False).replace(PREFIX, "T")


def journal_of(dumped: dict) -> list:
    """The journal's rows without their ids: [code, capability, point, answer, reason, seconds after NOW]."""
    rows = dumped.get("journal", [])
    return ["%s %s %s %s %s @%s" % (code, capability, point, answer, reason, round(when - NOW, 1))
            for _, when, capability, code, reason, _, point, answer in rows]


def rest_of(dumped: dict) -> dict:
    return {table: rows for table, rows in dumped.items() if table != "journal"}


class GoalTryCase(advturns.AdvTurnsCase):
    """`judge(scenario)`: both sides, step by step, through `intended.held`."""

    COLLECT: list | None = None

    def judge(self, parts) -> None:
        parts = parts if isinstance(parts, list) else [parts]
        scratch = Path(tempfile.mkdtemp(prefix="advturns-goaltry-"))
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
        if json.dumps(rest_of(want_rows), sort_keys=True) != json.dumps(rest_of(got_rows), sort_keys=True):
            self.fail("%s advanced.sqlite beside the journal: %s" % (
                name, advdiff.first_difference(rest_of(want_rows), rest_of(got_rows))))
        self.planted_nowhere(rust_home)

    def planted_nowhere(self, home: Path) -> None:
        """F15: no goal id, no queue id, no words and no interruption id in the file or the journal."""
        found = (home / "config" / "advanced" / "goaltries.json")
        text = found.read_text(encoding="utf-8") if found.is_file() else ""
        journal = json.dumps(advturns.dump(home).get("journal", []))
        for planted in (PLANTED, "goal-other-77", QUEUED, "Carry on.", KEY, OTHER_KEY, PREFIX):
            self.assertNotIn(planted, text, "goaltries.json holds %r" % planted)
            self.assertNotIn(planted, journal, "the journal holds %r" % planted)

    def verdict(self, case: str, reference, rust) -> None:
        if GoalTryCase.COLLECT is not None:
            if json.dumps(reference, sort_keys=True) != json.dumps(rust, sort_keys=True):
                GoalTryCase.COLLECT.append((self.id(), case, reference, rust))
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


class GoalTryDiff(GoalTryCase, unittest.TestCase):
    """goal_continuation on a Codex M2b was not made on, against the tag's."""

    def test_route(self):
        self.judge_all(route_corpus())

    def test_lifecycle(self):
        self.judge_all(lifecycle_corpus())

    def test_file(self):
        self.judge_all(file_corpus())

    def test_restart(self):
        self.judge_all(restart_corpus())


if __name__ == "__main__":
    unittest.main()
