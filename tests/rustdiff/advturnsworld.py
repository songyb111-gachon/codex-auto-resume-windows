"""The fakes of the `advturns` traces (seat S7.2e1), the reference's half: `REFERENCE_WORLD` is put before
`advturns.REFERENCE` and defines `World` - how each capability of the scenario is made (the tag's own class, with the
scenario's fakes where the class takes them) and the steps that move a fake. `examples/advturns/world.rs` is the Rust
half, the same rules. Every fake notes each call it is asked in `asked`, in order, as `[fake, call, ...]`.

The seams (`scenario["seams"]`): `turns` {thread: turn | null | "raise"} and `codes` {"thread turn": code | "raise"}
(a turn: turn_id, status, errored, completed_at, final_agent, ordinal, kinds [[kind, count], ...]); `session`
{"open": "raise", "enter": "raise", "answers": {method: [answer | "raise", ...]}}; `unheld`: true | false | "raise".
The steps: ["live", shown | null], ["told", key, capability, end, model_restored], ["stop_request", key],
["retry_settings"], ["flag", "empty_refused", bool], ["seam", name, value] (a seam replaced from here on),
["override", key, capability, kind] (an override as a claim writes it), ["keep", thread, count] and ["kept_used", thread] (keep_going's rows, as the Dashboard and a SENT write them),
["send", record, thread, prompt, client_id] and ["pools", record] (the channel P5 names, sent through once, or asked
whether it pools), ["resume", record, thread, still_unloaded] (the route P16 names, resumed once; still_unloaded
true | false | "raise" | null). A session answer "timeout" raises protocol_timeout, "refused" SessionRefused, "no"
Codex's own refusal of that method (RefusedByCodex). A goal is a status or {goal_id, status}; for goal_continuation a list of
them is read one after another (the last again).
The admission capabilities' (S7.2e1b): ["rule", tag, from, to, category] (a person's rule), ["admit", key,
capability, answer, rule_id] (an admission row as the runtime writes one).
codex_chat's (S7.2e1b): ["chat_add", thread, words, record_id] writes a message as the Dashboard does.
prompt_queue's (S7.2e1b): `running` {thread: bool | null} (a latest turn in progress; absent: false);
["prompt_add", thread, words, trigger, {at, every, occurrences, until, depends, while_running}] writes one as the
Dashboard does.
steer_send's seam (S7.2e1b): `steer` {write: word | "raise", status/started/holders/held: {thread: ...}};
["steer_add", thread, words, client_id] asks for one as the Dashboard does.
open_to_send's PC (S7.2e1b): `pc` {idle: seconds | null, handler: bool, running: bool | null, link: bool | "raise",
holds: {thread: bool | null}}; core's records the view hands `records_in` are `scenario["core_records"]`.
Seat GF4's (#70's Goal try, beta only): `try` {engine: word | null, held: {thread: bool | null} | bool, auto: {m2b: word}}
switches the Rust side's try on (the reference has no seam for it and ignores it): M2b becomes the route's word over
`measured` (+ the automatic check's `auto`), `held` is the app's hold, `engine` the Codex in force (default the view's
"0.155.0"). Steps: ["tries"] (goaltries.json as the home holds it, null where there is none), ["tries_plant", "text" |
"dir", text] (a file or a folder put where it goes, on both sides). A step may be moved by ["seam", "try", {...}].
Seat nt-a's (keep_going's and subagent_parent's narrowed routes, beta.2 only): `local` {engine: word | null, table: false}
switches the Rust side's narrowing on for those two (the reference ignores it): the measured table is `measured`, `engine`
the Codex in force (default "0.155.0"), `table` false a table that cannot be read. Steps: ["localproof"] (localproof.json
as the home holds it, null where there is none), ["localproof_plant", "text" | "dir", text] (on both sides).
The continuation family's looks (S7.2e1b): `recent` [thread, ...] | "raise"; `between` {thread: n | "raise"}; `plans`
{thread: [status, ...] | null | "raise"}; `goals` {thread: status | null | "raise"}; `own` {thread: bool | "raise"}
(core's reader takes it for a conversation it recovers; default true); `children` {parent: [{thread_id, turn_id, status,
category}, ...] | "raise"}. The view's `thread_enabled` is `scenario["enabled"]` {thread: bool | "raise"}, default true.
"""
from __future__ import annotations

# A path where no codex.exe is, for every run of the traces (reference and Rust).
NO_CODEX = r"C:\nonexistent-codex-auto-resume-trace\codex.exe"

REFERENCE_WORLD = r'''
import importlib
import os
import sys
import types

# No real Codex in a trace (the main session's rule of 2026-11-27): the engine's path points nowhere, and core's
# discovery - inuse.backend, processes_named, resource_users, process_identity - refuses, wherever it was bound.
os.environ["CODEX_AUTO_RESUME_CODEX_EXE"] = r"C:\nonexistent-codex-auto-resume-trace\codex.exe"


def _refuse(*arguments, **keywords):
    raise RuntimeError("refused: no real Codex in a trace")


def refuse_discovery():
    import codex_auto_resume.win.inventory as inventory
    import codex_auto_resume.win.kernel as kernel
    import codex_auto_resume_advanced.codex.inuse as inuse_module
    originals = {inventory.resource_users, kernel.process_identity, kernel.processes_named, inuse_module.backend}
    try:
        import codex_auto_resume.windows  # noqa: F401 - a re-export, swept below
    except Exception:
        pass
    for module in list(sys.modules.values()):
        for name in ("resource_users", "process_identity", "processes_named", "backend"):
            try:
                if getattr(module, name, None) in originals:
                    setattr(module, name, _refuse)
            except Exception:
                continue


refuse_discovery()

from codex_auto_resume_advanced.codex.turns import TurnsUnavailable


class FakeSession:
    def __init__(self, world):
        self.world = world

    def __enter__(self):
        self.world.note("session", "enter")
        if self.world.seams.get("session", {}).get("enter") == "raise":
            raise RuntimeError("raised")
        return self

    def __exit__(self, *exc):
        self.world.note("session", "exit")
        return False

    def call(self, method, params=None):
        self.world.note("session", method, params)
        answers = self.world.seams.get("session", {}).get("answers", {}).get(method, [None])
        index = self.world.calls.get(method, 0)
        self.world.calls[method] = index + 1
        answer = answers[min(index, len(answers) - 1)]
        if answer == "raise":
            raise RuntimeError("raised")
        if answer == "timeout":
            raise RuntimeError("protocol_timeout")
        if answer == "no":
            from codex_auto_resume_advanced.codex.protocol import _refused_by_codex
            raise _refused_by_codex(method, -32600)
        if answer == "refused":
            from codex_auto_resume_advanced.codex.protocol import SessionRefused
            raise SessionRefused("refused")
        return answer


class FakeFollower:
    def __init__(self, world):
        self.world, self.shown, self.ends = world, None, []

    def live(self):
        return None if self.shown is None else dict(self.shown)

    def stop(self, key=None, reason=None):
        self.world.note("follower", "stop", key, str(reason))
        return self.shown is not None and (key is None or self.shown["key"] == key)

    def drain(self, capability):
        taken = [end for end in self.ends if end["capability"] == capability]
        self.ends = [end for end in self.ends if end["capability"] != capability]
        return taken


class FakeTurns:
    def __init__(self, world):
        self.world = world

    def latest(self, thread_id):
        self.world.note("turns", "latest", thread_id)
        found = self.world.seams.get("turns", {}).get(thread_id) if isinstance(thread_id, str) else None
        if found == "raise":
            raise TurnsUnavailable("raised")
        if found is None:
            return None
        return types.SimpleNamespace(turn_id=found["turn_id"], status=found["status"],
                                     errored=found.get("errored", False), completed_at=found.get("completed_at"),
                                     final_agent=found.get("final_agent", False), ordinal=found["ordinal"],
                                     kinds=dict(found.get("kinds", [])), started_at=None)

    def turn_code(self, thread_id, turn_id):
        self.world.note("turns", "turn_code", thread_id, turn_id)
        found = self.world.seams.get("codes", {}).get("%s %s" % (thread_id, turn_id))
        if found == "raise":
            raise TurnsUnavailable("raised")
        return found

    def recent(self, since):
        self.world.note("turns", "recent", since)
        found = self.world.seams.get("recent", [])
        if found == "raise":
            raise TurnsUnavailable("raised")
        return list(found)

    def between(self, thread_id, after, before):
        self.world.note("turns", "between", thread_id, after, before)
        found = self.world.seams.get("between", {}).get(thread_id, 0)
        if found == "raise":
            raise TurnsUnavailable("raised")
        return found

    def plan_statuses(self, thread_id):
        self.world.note("turns", "plan_statuses", thread_id)
        found = self.world.seams.get("plans", {}).get(thread_id)
        if found == "raise":
            raise TurnsUnavailable("raised")
        return None if found is None else list(found)


class FakeGoals:
    def __init__(self, world):
        self.world = world

    def read(self, thread_id):
        self.world.note("goals", "read", thread_id)
        found = self.world.seams.get("goals", {}).get(thread_id)
        if isinstance(found, list):
            index = self.world.calls.get("goals " + thread_id, 0)
            self.world.calls["goals " + thread_id] = index + 1
            found = found[min(index, len(found) - 1)] if found else None
        if found == "raise":
            raise RuntimeError("raised")
        if isinstance(found, dict):
            return types.SimpleNamespace(status=found.get("status"), goal_id=found.get("goal_id"), updated_at_ms=0)
        return None if found is None else types.SimpleNamespace(status=found, goal_id="g", updated_at_ms=0)


class FakeSource:
    def __init__(self, world):
        self.world, self.widened = world, frozenset()

    def latest(self, thread_id):
        self.world.note("source", "latest", thread_id, sorted(str(word) for word in self.widened))
        found = self.world.seams.get("own", {}).get(thread_id, True)
        if found == "raise":
            raise RuntimeError("raised")
        return {"thread_id": thread_id} if found else None


class FakeLineage:
    def __init__(self, world):
        self.world = world

    def children(self, parent):
        self.world.note("lineage", "children", parent)
        found = self.world.seams.get("children", {}).get(parent, [])
        if found == "raise":
            raise RuntimeError("raised")
        return [types.SimpleNamespace(thread_id=child.get("thread_id"), turn_id=child.get("turn_id"),
                                      status=child.get("status"), category=child.get("category"))
                for child in found]


class World:
    """The scenario's fakes, by capability."""

    MODULES = {
        "silent_continuation": "silent", "every_conversation": "everyconversation", "parallel_dispatch": "parallel",
        "other_sessions": "sessions", "once_more_when_unsure": "oncemore", "headless_run": "headless",
        "compact_continue": "compact", "model_fallback": "fallback", "codex_retry_settings": "retries",
        "empty_response": "emptyreply", "keep_going": "keepgoing", "subagent_parent": "subagent",
        "marker_free_continuation": "markerfree", "goal_continuation": "goal", "queue_for_open": "foropen",
        "open_to_send": "opentarget", "steer_send": "steer", "prompt_queue": "promptqueue",
        "codex_chat": "chat", "structured_rules": "admitted", "unknown_failure_budget": "admitted",
        "codex_gave_up": "admitted", "sign_in_retry": "admitted",
    }
    LOOKING = {"empty_response": "EmptyResponse", "keep_going": "KeepGoing", "subagent_parent": "SubagentParent"}

    def __init__(self, seams, asked, clock):
        self.seams, self.asked, self.clock = seams, asked, clock
        refuse_discovery()
        self.calls = {}
        self.follower = FakeFollower(self)
        self.turns = FakeTurns(self)
        from codex_auto_resume import l10n
        l10n.set_preference("en")

    def note(self, *entry):
        self.asked.append(list(entry))

    def open(self, capability):
        self.note("session", "open", capability)
        if self.seams.get("session", {}).get("open") == "raise":
            raise RuntimeError("raised")
        return FakeSession(self)

    def app(self):
        self.note("app", "running")
        return False

    def unheld(self, thread_id):
        self.note("unheld", thread_id)
        found = self.seams.get("unheld", True)
        if found == "raise":
            raise RuntimeError("raised")
        return found

    def noted(self, cls):
        world = self

        class Noted(cls):
            __slots__ = ()

            def unloaded(self, record):
                found = super().unloaded(record)
                if hasattr(found, "mode") and hasattr(found, "seconds"):
                    world.note("route", found.capability, found.key, float(found.seconds), found.mode)
                return found
        return Noted

    def maker(self, capability):
        def make(paths):
            module = importlib.import_module("codex_auto_resume_advanced.engine." + self.MODULES[capability])
            run = dict(session=self.open, follower=self.follower, app_running=self.app)
            if capability == "headless_run":
                return self.noted(module.HeadlessRunCode)(paths, **run)
            if capability == "compact_continue":
                return self.noted(module.CompactContinue)(paths, turns=self.turns, **run)
            if capability == "model_fallback":
                return self.noted(module.ModelFallback)(paths, turns=self.turns, unheld_now=self.unheld, **run)
            if capability == "codex_retry_settings":
                return module.RetrySettings(paths, session=lambda: self.open(capability), clock=lambda: self.clock[0])
            if capability == "goal_continuation":
                module.Goals = lambda home: FakeGoals(self)
                return module.GoalContinuation(paths, session=lambda: self.open(capability), home="fake-codex-home",
                                               view=lambda: globals()["view"], measured=lambda: globals()["measured"],
                                               clock=lambda: self.clock[0])
            if self.MODULES[capability] == "admitted":
                return getattr(module, "make_" + capability)(paths)
            if capability == "codex_chat":
                return module.CodexChat(paths, session=lambda: self.open(capability))
            if capability == "prompt_queue":
                world = self

                def running(paths, thread):
                    world.note("turns", "running", thread)
                    found = world.seams.get("running", {}).get(thread, False)
                    return found if isinstance(found, bool) else None
                module.turn_in_progress = running
                return module.PromptQueue(paths, session=lambda: self.open(capability))
            if capability == "steer_send":
                world = self

                def seam(name, thread):
                    return (world.seams.get("steer", {}).get(name) or {}).get(thread)

                def write(thread, words, message=None, gate=None):
                    world.note("steer", "write", thread, words, message)
                    found = world.seams.get("steer", {}).get("write")
                    if found == "raise":
                        raise RuntimeError("raised")
                    return found if isinstance(found, str) else "steered"

                def status(home, thread):
                    world.note("steer", "status", thread)
                    found = seam("status", thread)
                    return found if isinstance(found, str) else None

                def started(home, thread):
                    world.note("steer", "started", thread)
                    return seam("started", thread)

                def holders(home, thread):
                    world.note("steer", "holders", thread)
                    found = seam("holders", thread)
                    return found if type(found) is int else None

                def held(paths, thread):
                    world.note("steer", "held", thread)
                    return seam("held", thread) is True
                module.latest_started = started
                return module.SteerSend(paths, steer=write, status=status, count_holders=holders, app_holds=held,
                                        home="fake-codex-home")
            if capability == "open_to_send":
                world = self

                def pc(name):
                    return world.seams.get("pc", {}).get(name)

                def idle():
                    world.note("pc", "idle")
                    return pc("idle")

                def handler():
                    world.note("pc", "handler")
                    return pc("handler") is True

                def running():
                    world.note("pc", "running")
                    found = pc("running")
                    return found if isinstance(found, bool) else None

                def link(thread):
                    world.note("pc", "link", thread)
                    if pc("link") == "raise":
                        raise RuntimeError("raised")
                    return pc("link") is True

                def holds(paths, thread):
                    world.note("pc", "holds", thread)
                    found = (pc("holds") or {}).get(thread)
                    return found if isinstance(found, bool) else None
                module.idle_seconds, module.handler_registered, module.app_running = idle, handler, running
                module.open_link, module.app_holds = link, holds
                return module.OpenTarget(paths)
            if capability == "queue_for_open":
                module.Goals = lambda home: FakeGoals(self)
                return module.QueueForOpen(paths, home="fake-codex-home")
            if capability == "marker_free_continuation":
                return module.MarkerFreeContinuation(paths, session=lambda: self.open(capability))
            if capability in self.LOOKING:
                import codex_auto_resume.codex as core_codex
                module.Turns = lambda home: self.turns
                for name, fake in (("Goals", FakeGoals), ("Lineage", FakeLineage)):
                    if hasattr(module, name):
                        setattr(module, name, lambda home, fake=fake: fake(self))
                core_codex.LocalSource = lambda home: FakeSource(self)
                return getattr(module, self.LOOKING[capability])(paths, home="fake-codex-home")
            return module.make(paths)
        return make

    def step(self, op, args, runtime):
        from codex_auto_resume_advanced.codex import headless
        from codex_auto_resume_advanced.vocabulary import RunEnd
        if op == "seam":
            self.seams[args[0]] = args[1]
            return None
        if op == "flag":
            if args[0] == "empty_refused":
                headless.EMPTY_REFUSED = bool(args[1])
            return None
        if op == "live":
            self.follower.shown = args[0]
            return None
        if op == "told":
            self.follower.ends.append({"key": args[0], "capability": args[1], "end": RunEnd(args[2]),
                                       "model_restored": args[3]})
            return None
        if op == "resume":
            from codex_auto_resume.domain.plug import Point
            route = runtime.ask(Point.UNLOADED, args[0])
            if not hasattr(route, "resume"):
                return said(route)
            still = args[2]

            def look():
                if still == "raise":
                    raise RuntimeError("raised")
                return still
            return norm(route.resume(args[1], still_unloaded=None if still is None else look))
        if op in ("send", "pools"):
            from codex_auto_resume.domain.plug import BACKEND, Point
            channel = runtime.ask(Point.SENDER, args[0], BACKEND)
            if not hasattr(channel, "send"):
                return said(channel)
            if op == "pools":
                return channel.pools()
            return norm(channel.send(args[1], args[2], client_id=args[3]))
        if op == "override":
            return runtime.state.add_override(args[0], args[1], args[2])
        if op == "rule":
            return list(runtime.state.add_rule(args[0], args[1], args[2], args[3],
                                               generation=runtime.state.meta()["generation"], actor="dashboard"))
        if op == "admit":
            return runtime.state.admit(args[0], args[1], args[2], rule_id=args[3])
        if op == "chat_add":
            return runtime.state.add_chat(args[0], args[1], args[2])
        if op == "prompt_add":
            return runtime.state.add_prompt(args[0], args[1], args[2], **(args[3] if len(args) > 3 else {}))
        if op == "steer_add":
            return runtime.state.add_steer(args[0], args[1], args[2])
        if op == "keep":
            return runtime.state.set_keep_going(args[0], args[1])
        if op == "kept_used":
            return runtime.state.keep_going_used(args[0])
        if op == "stop_request":
            return runtime.state.run_stop(args[0])
        if op == "owe":
            return runtime.state.run_owed(args[0], args[1], args[2], args[3], started_at=args[4], ends_by=args[5])
        if op == "retry_settings":
            return [list(pair) for pair in headless.retry_settings(self.clock[0])]
        if op in ("localproof", "localproof_plant"):
            # Seat nt-a: config/advanced/localproof.json as the home holds it - v0.6.26 never writes it, so it is None
            # here unless a step planted it (the same step on the beta's side) - and the step that plants one.
            import json as _json
            from pathlib import Path as _Path
            folder = _Path(globals()["home"]) / "config" / "advanced"
            target = folder / "localproof.json"
            if op == "localproof":
                try:
                    return _json.loads(target.read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    return None
            folder.mkdir(parents=True, exist_ok=True)
            if args[0] == "dir":
                target.mkdir()
            else:
                target.write_bytes(args[1].encode("utf-8"))
            return None
        if op in ("tries", "tries_plant"):
            # Seat GF4 (#70's Goal try): config/advanced/goaltries.json as the home holds it - v0.6.26 never writes it, so
            # it is None here unless a step planted it (the same step on the beta's side) - and the step that plants one.
            import json as _json
            from pathlib import Path as _Path
            folder = _Path(globals()["home"]) / "config" / "advanced"
            target = folder / "goaltries.json"
            if op == "tries":
                try:
                    return _json.loads(target.read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    return None
            folder.mkdir(parents=True, exist_ok=True)
            if args[0] == "dir":
                target.mkdir()
            else:
                target.write_bytes(args[1].encode("utf-8"))
            return None
        raise SystemExit("unknown op %s" % op)
'''
