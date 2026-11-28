"""The per-file table of the advanced proxy (owner Q3 (c)): every `advanced/tests/test_*.py` of the reference tag, and
whether it runs green on Rust through the proxy - or what it waits for.

    python -X utf8 tests/rustdiff/advproxy/ledger.py [--tag v0.6.26] [--markdown] [--seat S7.2b]
    python -X utf8 tests/rustdiff/advproxy/ledger.py --run test_advanced_x.py ... [--debug]

A file is

* **green on Rust** - in GREEN below: it passed on the proxy lane (CODEX_AR_CORE=rust, the advanced lane's path) as on
  the reference lane, test by test, and reached car-adv (its calls to advserve counted), and every name it imports is
  forwarded, handed or data (table.py);
* **ready** - nothing it imports waits, but no run has put it in GREEN yet (`--run` it);
* **waits for <seat>** - it imports a module (or a name of a module) table.py has not forwarded: the latest of their
  seats in the waves (P7-DESIGN 2.3) is the one that unlocks it; the C# page (`pagecase.py`) is S6.2a's window and
  runs on the reference only, as do the files retired by D8.

`--run` runs each file named, one process at a time, on both lanes through scripts/test_parts.py's worker, compares
the outcomes test by test and prints the counts of calls it made to advserve - what a seat pastes into GREEN. `--run`
with no file runs every GREEN file and every "ready" one and ends with the count of GREEN. GREEN only grows; a file
leaves it only with the row of table.py that put it there.

Both lanes run on the reference's Python (Integration 10): the product's bundled embeddable 3.14.10 by default, as every
diff of tests/rustdiff does (refpython.py; `--reference-python bundled|system|PATH`, or CODEX_AR_REFERENCE_PYTHON). The
embeddable runtime ignores PYTHONPATH, so the lane's folders (this tree, `src`, `advanced/src`) reach the worker through
`refpython.script_command`'s boot; PYTHONPATH is still set for an installed interpreter and for what a test starts.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
if str(ROOT / "tests") not in sys.path:
    sys.path.insert(0, str(ROOT / "tests"))
from rustdiff import refpython  # noqa: E402 - the reference's Python, which both lanes run on


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


table = _load("rustdiff_advproxy_table", HERE / "table.py")
advledger = _load("rustdiff_advledger_s72a", HERE.parent / "advledger_s72a.py")

# Proved green on Rust (`--run`: both lanes pass test by test, calls to advserve made), with the seat whose rows did it.
GREEN = {
    "test_advanced_keep_on_every.py": "S7.2a3 (runtime, state, arming)",
    "test_advanced_arming.py": "S7.2a3 (runtime, state, arming; patched state methods through `faults`)",
    "test_advanced_autocheck.py": "S7.2a3 (runtime)",
    "test_advanced_state_v4.py": "S7.2a3 (state)",
    "test_advanced_window_switches.py": "S7.2a3 (state)",
    "test_advanced_requires.py": "S7.2a3 (runtime, arming)",
    "test_advanced_registry.py": "S7.2a3 (runtime; the registry's own rules wait for their forwarder)",
    # Integration 10's bare --run on the bundled 3.14.10: two of the "ready" files, green through S7.2a3's rows
    "test_advanced_agent_thread_trigger.py": "Integration 10 (runtime, state, arming)",
    "test_advanced_package.py": "Integration 10 (runtime, state, arming)",
    "test_advanced_words_v019.py": "S7.3a (surfaces: advanced-words, the statement)",
    "test_advanced_account_card_findings.py": "S7.3a2 (surfaces: the account cards; `control` is data)",
    "test_advanced_autoswitch_control.py": "S7.3a2 (the saved accounts' commands through surfaces.bridge)",
    # proxy2 (completion part 1): "a build of version N" - the patched SCHEMA_VERSION, TABLES and the opening's
    # statements reach car-adv's `state::builds` for the call they are patched in (test-only, empty in the product)
    "test_advanced_state_v5.py": "proxy2 (state; state::builds for the patched SCHEMA_VERSION; NaN across the pipe)",
    "test_advanced_state_v6.py": "proxy2 (state; state::builds)",
    "test_advanced_state_v7.py": "proxy2 (state; state::builds)",
    "test_advanced_schema_v8.py": "proxy2 (state; state::builds: SCHEMA_VERSION, TABLES, UPGRADE_TO_V019, FREE_WORDINGS, "
                                  "MARKED)",
    "test_advanced_state_options.py": "proxy2 (state; state::builds; a get-only registry handed what it answers)",
    "test_advanced_every_conversation.py": "proxy2 (runtime through core's engine proxy with the test's plug, proxyplug.rs)",
    "test_advanced_usage_refusal.py": "proxy2 (arming.standing, arming.warnings_for: advserve op)",
    "test_advanced_hidden.py": "proxy2 (registry.offered: advserve op)",
    # proxy2 part 2: the forced stop on car-adv (usage_pause's world asked of the test, its answers JSON; the stop's
    # `notices` and `holding` through advserve `code_call`)
    "test_advanced_stop_held_windows.py": "proxy2 part 2 (UsageStop through its world; RustCode.holding)",
    "test_advanced_usagestop_archive_grace.py": "proxy2 part 2 (UsageStop; RustCode.notices)",
    "test_advanced_usagestop_carry_held.py": "proxy2 part 2 (UsageStop and ResetMessage through their worlds)",
    "test_advanced_usagestop_continue_off.py": "proxy2 part 2 (UsageStop through its world)",
    "test_advanced_usagestop_continue_turned_off.py": "proxy2 part 2 (UsageStop through its world)",
    "test_advanced_usagestop_reset_message.py": "proxy2 part 2 (UsageStop and ResetMessage through their worlds)",
    "test_advanced_reset_message_counting_held.py": "proxy2 part 2 (ResetMessage and UsageStop through their worlds)",
    # no advanced code reached (NO_CODE): both lanes pass test by test
    "test_advanced_korean_words.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    "test_advanced_statement_programs.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    "test_advanced_usage_word_split.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    "test_advanced_words_late.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    "test_advanced_notice_kinds.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    "test_advanced_statement_stopped_route.py": "proxy2 part 2 (no advanced code: NO_CODE)",
    # proxy3: P11 over the proxy - core's claim asks car-adv's ledger on a connection of advserve's own to the claim's
    # file (examples/advserve/claim.rs); and the asked worlds of S7.3a2's two codes (worlds.rs)
    "test_advanced_go_on_series.py": "proxy3 (P11: Runtime.claim on the claim's file, advserve claim.rs)",
    "test_advanced_prompt_command_line.py": "proxy3 (P11 over the claim's file)",
    "test_advanced_self_check_handed.py": "proxy3 (P11 over the claim's file)",
    "test_advanced_empty_response_own.py": "proxy3 (P11 over the claim's file)",
    "test_advanced_usagestop_hold_ends.py": "proxy3 (P11 over the claim's file)",
    "test_advanced_usagestop_carry_other_window.py": "proxy3 (P11 over the claim's file)",
    "test_advanced_prompt_queue.py": "proxy3 (the queue's sends: P11 over the claim's file)",
    "test_advanced_prompt_edit.py": "proxy3 (the queue's sends: P11 over the claim's file)",
    "test_advanced_queue_held.py": "proxy3 (the queue's sends: P11 over the claim's file)",
    "test_advanced_go_on_window.py": "proxy3 (the queue's sends: P11 over the claim's file)",
    "test_advanced_prompt_clear.py": "proxy3 (the queue's sends: P11 over the claim's file)",
    "test_advanced_admission.py": "proxy3 (EngineCase's claim tests: P11 over the claim's file)",
    "test_advanced_start_with_codex.py": "proxy3 (an asked world: the test's pwsh; the route of the reference's class; a patched hook raising, hooked.rs; `_acted`)",
    "test_advanced_credits.py": "proxy3 (codex.credits: parse, details_listed, outcome, full - advserve op credits.*)",
    "test_advanced_examples.py": "proxy3 (statement.Catalogs forwarded: advserve op statement.*)",
    "test_advanced_word_keys.py": "proxy3 (statement.CATALOGS forwarded; images' two constants are data)",
    "test_advanced_goal_set_race.py": "proxy3 (P16: core's still_unloaded look and takes_words cross to car-adv's route)",
    "test_advanced_open_codex_button.py": "proxy3 (an asked world: the test's registry reader and clock, worlds.rs button_world)",
    # proxy4b (completion part 4, the REST): module functions forwarded through advserve's `p4b` (ops_proxy4b.rs,
    # advproxy/proxy4b_cards.py), core's own looks asked back of the test
    "test_advanced_swap_reused_parent.py": "proxy4b (codex.swap.other_engines: car-adv's walk, core's pairing asked)",
    "test_advanced_swap_engine_row.py": "proxy4b (codex.swap.other_engines; tests/ last on the lane's path)",
    "test_advanced_second_round_words.py": "proxy4b (no advanced code: NO_CODE)",
    "test_advanced_prompt_images.py": "proxy4b (images.kind; a test's replaced Arming.measured is the source car-adv asks)",
    "test_advanced_early_check.py": "proxy4b (control.earlycheck view/check on the test's store's folder; the patched sendnow.wake asked)",
    "test_advanced_early_by_click.py": "proxy4b (control.earlycheck; the patched sendnow.wake asked)",
    "test_advanced_early_check_review.py": "proxy4b (control.earlycheck; the patched sendnow.wake asked)",
    "test_advanced_surfaces.py": "proxy4b (the patched sendnow.wake asked; the one-shot bridge's SystemExit(2); mcp's source the reference's)",
    # proxy4b2: measure.run is car-adv's (advserve `p4b2`, ops_proxy4b2.rs), every hand, session, clock and sleep asked
    "test_advanced_measure_mb.py": "proxy4b2 (measure.run: the test's scratch factory and sessions asked)",
    "test_advanced_measure_mal.py": "proxy4b2 (measure.run: MAL over the test's sessions and clock)",
    "test_advanced_measure_mgave.py": "proxy4b2 (measure.run: MGAVE over the test's scratch Codex home)",
    "test_advanced_prompt_images_v022.py": "proxy4b2 (images.kind, car-adv's; the MIMG words are data)",
    "test_advanced_measured.py": "proxy4b2 (arming.warnings_for, car-adv's; evidence THROUGH)",
    "test_advanced_watch_log.py": "proxy4b2 (state methods patched on the class reach car-adv's faults for the request; "
                                  "watchlog's view and export consult them)",
    # proxy4b3: a private helper of measure a test replaced is asked back (measure::World::patched, ops_proxy4b3.rs)
    "test_advanced_measure_m4.py": "proxy4b3 (measure.run: M4 with the test's replaced `_lock_users` asked)",
    "test_advanced_measure_mqo.py": "proxy4b3 (measure.run: MQO, MQP, MQG with the test's replaced `_look`, "
                                    "`_client_recorded`, `_recorded_in`, `_fresh_client_ids`, `_turns_after` asked)",
    "test_advanced_prompt_follow.py": "proxy4b3 (the bridge's follow-through, car-adv's; the test's replaced "
                                      "`follow.read_turns`/`_records` asked, the home only the test's own)",
    "test_advanced_prompt_loose_ends.py": "proxy4b3 (the prompt bridge's place: the test's replaced `images.place` "
                                          "asked, its nested tick car-adv's; a test's session without `submit` called "
                                          "whole, as protocol.submitted calls it)",
    "test_advanced_measure_v019.py": "proxy4b3 (measure.run with the replaced `_lock_users`/`_look` asked; "
                                     "Runtime.run_measurement car-adv's, its given seams and the replaced live_hands "
                                     "and measure.run asked, every other live builder refused)",
    "test_advanced_resident_unreadable.py": "proxy4b3 (courier.resident.Roles car-adv's: the test's servers asked, its "
                                            "patch of runtime.states standing for each follow)",
    "test_advanced_resident_state_busy.py": "proxy4b3 (Roles car-adv's; the busy state through the state's faults, the "
                                            "test's _clock read for each follow)",
    "test_advanced_courier_http.py": "proxy4b4 (courier.address checks and courier.http request/post/get car-adv's, the test's opener asked; urllib's opener and connections the reference's)",
    "test_advanced_courier_mail_time.py": "proxy4b4 (courier.channels.mail car-adv's over an asked wire: the test's patched create_connection, a loopback port alone)",
    "test_advanced_courier_mail_tls_time.py": "proxy4b4 (courier.channels.mail car-adv's over an asked wire; the test's context a stand-in, STARTTLS without TLS)",
}

# What a run found that the imports cannot say (`--run`): the seat or the reason a file still waits for, each with
# the tests that hold it. A file leaves this only into GREEN.
RUN_WAITS = {
    "test_advanced_goal_verified_resets.py": ("S7.2e1", "4 of 5 equal through the proxy (proxy3); UnverifiedTests."
                                              "test_the_goal_answers_a_verified_reset_only_once_the_reset_core_"
                                              "recorded_has_passed differs - trace it against the reference"),
    "test_advanced_hook_claim.py": ('P11 host', "P11 crosses (proxy3): 14 of 20 equal; the six ClaimTests/CoreHoldsTests drive the Stop hook's claim (hook.handler, S7.3c) on core's connection beside the watcher's"),
    "test_advanced_ledger.py": ('P11 host', "P11 crosses (proxy3): 23 of 29 equal; the six (BothTablesTests, GlobalHourTests) arrange records on the test's own connection inside its transaction (`state.claim_record(connection, ...)`, `guard(plug).claim_ledger(connection, ...)`) - car-adv's ledger reads the file from advserve's own connection; not traced"),
    "test_advanced_state.py": ('P11 host', "61 of 63 equal; AttachTests and RecordTests attach the file to the test's own connection (`state.attach(connection)`, `claim_record(connection, ...)`) - a connection advserve cannot hold"),
    "test_advanced_measure_m4b.py": ("S7.4", "reaches no forwarded code: the measurement table's words"),
    # S7.3a's --run (debug advserve, bundled 3.14.10): what still holds each file of the surfaces' row
    "test_advanced_keep_on.py": ('S7.3a', "P11 crosses (proxy3): 25 of 28 equal; the three patch the reference runtime's private `_send_again` or reinstall the edition over core's engine (ReinstallTests, SendAgainSettingTests) - not traced"),
    # Integration 12's --run (the integrated tree: car-harness and advserve built, bundled 3.14.10): the queue's files
    # and rows now reach advserve and core's engine proxy; what differs is named, not traced yet.
    "test_advanced_rows.py": ('S4.2 proxy', "17 of 19 equal; KindTests patches surfaces' private `_listed` and `_source` (car-adv's surfaces do not consult them); CompactingTests.test_once_compacted_and_continued_it_is_not differs - not traced"),
    # Integration 12: S7.3a2 made these two codes; advserve makes them with refusing hands (refused.rs), so a test's own
    # seams for them (a handler read, a PowerShell runner) do not reach car-adv's code - an asked world (worlds.rs) would.
    # S7.3a2's --run (debug advserve, bundled 3.14.10)
    "test_advanced_conversations.py": ("S7.2c", "6 of 12 differ with the card's forwarder off too: they patch "
                                       "codex.inuse.home and read codex.threads, which wait for their rows"),
    "test_advanced_analytics.py": ("S7.2e2", "17 of 23 equal; the six AggregationTests patch the card's _homes, "
                                   "_source and _recent (the reference's card answers them) over engine.analytics and "
                                   "codex.tokens, which wait for their rows"),
    "test_advanced_power_tasks.py": ("S7.2e2", "23 of 24 equal; AnswerTests.test_only_an_armed_capability_is_asked_and_"
                                     "taken drives engine.powertasks' P21 answer, which waits for its row"),
    "test_advanced_manual_switch.py": ("S7.3d", "16 of 17 equal; test_the_bridge_command hands Python stand-ins for the "
                                       "switch the Rust bridge reaches through surfaces::World (the bare world here)"),
    "test_advanced_autoswitch_delete_pending.py": ("S7.2b", "reaches no advserve call: codex.swap and profiles' own "
                                                   "functions wait for their rows"),
    # proxy2 part 2: the files whose one red test is a send of a plug record (P11 at reserve_record)
    "test_advanced_subagent_told_at_send.py": ("P11 host", "P11 crosses now (proxy3); its one test replaces "
                                               "`runtime.ledger.claim` - the reference's ClaimLedger instance - to hold "
                                               "once, which car-adv's Runtime::claim never asks (it asks its own ledger)"),
    "test_advanced_network_off.py": ("S7.3b", "GREEN on --reference-python system (proxy4b4: car-adv's courier starts ask "
                                     "the test's patched launch.start/start_due); on the bundled embeddable runtime the "
                                     "first test's child `sys.executable -c` ignores PYTHONPATH and fails on both lanes"),
    # proxy4b's --run (release advserve, bundled 3.14.10)
    "test_advanced_chat_reset.py": ("S7.2e1", "control.chat.limit_full is forwarded (proxy4b); both tests stop at "
                                    "ChatCase.armed's `code.channel._open` - codex_chat (bare) needs an asked world "
                                    "for its channel, the chat family's (test_advanced_chat)"),
    "test_advanced_paced_expiry.py": ("S7.2d", "2 of 4 equal (state.prompts/state.resets are THROUGH, proxy4b); the "
                                      "two ResetPaceTests run test_advanced_reset_message's case, which waits for the "
                                      "reset family's rows"),
    "test_advanced_shots_render.py": ("S6.2a", "the Advanced page drawn offscreen by the C# window (a GUI set, "
                                      "gui_lock.sh): the window's seat; a proxy seat runs no GUI test"),
}

# Files that reach no advanced code at all - catalogs' files read as data, core's own words - and so prove nothing of
# car-adv: GREEN when both lanes pass test by test, with no call to advserve asked of them.
NO_CODE = {
    "test_advanced_korean_words.py": "the Korean catalog's file, read as data",
    "test_advanced_usage_word_split.py": "every catalog's file, read as data",
    "test_advanced_words_late.py": "the catalogs' files, read as data",
    "test_advanced_statement_programs.py": "statement.DIRECTORY's files, read as data",
    "test_advanced_notice_kinds.py": "core's notice kinds and notifier; the plug is made, no runtime is asked",
    "test_advanced_statement_stopped_route.py": "the catalogs' stopped-route words, read as data",
    "test_advanced_second_round_words.py": "the C# page's source and every catalog's words, read as data (proxy4b)",
}

# The names a HANDED or THROUGH module hands car-adv as data (a test may build them): any other function of the module
# imported by name is its own rule, not yet forwarded. ALL-CAPS names are constants and always data.
HANDED_NAMES = {
    "registry": {"CapabilityDef", "Ceilings", "Option", "Registry", "RegistryError"},
    "arming": set(),
    "policy": {"Policy"},
    "statement": {"Catalogs"},
    "state": {"StateError", "StaleGeneration", "Refused", "Scoped"},
    "state.session": {"StateError"},
    "ledger": {"ClaimLedger"},
    "courier.address": {"AddressRefused"},
    "courier.http": {"Failed"},
}


def blocking(imports: set) -> dict:
    """{module or module.Name: its seat} of every import table.py does not cover."""
    found = {}
    for each in imports:
        module = advledger.real(each, set(table.MODULES))
        row = table.MODULES.get(module)
        if row is None:
            continue
        name = each[len(module) + 1:] if each != module else ""
        if row.status in ("forwarded", "data"):
            if row.status == "forwarded" and name and name not in row.forwards and not name.isupper() \
                    and name not in HANDED_NAMES.get(module, ()):
                found[each] = row.seat
            continue
        if row.status in ("through", "handed"):
            if name and not name.isupper() and name not in HANDED_NAMES.get(module, ()):
                found[each] = row.seat
            continue
        found[each] = row.seat
    return found


def rows(tag: str) -> list:
    ledger = {row["file"]: row for row in advledger.ledger(tag)}
    tests = advledger.files(tag)
    known = set(table.MODULES)
    out = []
    for name in sorted(ledger):
        base = ledger[name]
        imports = {advledger.real(each, known) if advledger.real(each, known) == each else each
                   for each in advledger.imported(tests[name], tests)}
        waits = blocking(imports)
        if base["reason"] != "proxy":
            status, why = "waits for %s" % base["unlock"], base["reason"]
        elif name in GREEN:
            status, why = "green on Rust", GREEN[name]
        elif name in RUN_WAITS:
            status, why = "waits for %s" % RUN_WAITS[name][0], RUN_WAITS[name][1]
        elif not waits:
            status, why = "ready", "nothing it imports waits: --run it"
        else:
            seats = {seat for seat in waits.values()}
            latest = [each for each in advledger.ORDER if each in seats]
            unlock = latest[-1] if latest else sorted(seats)[0]
            status, why = "waits for %s" % unlock, ", ".join(sorted(waits))
        out.append({"file": name, "status": status, "why": why, "advancedcase": base["advancedcase"]})
    return out


# ------------------------------------------------------------------ --run

def _lane(files, proxied: bool, scratch: Path, debug: bool):
    report = scratch / ("rust.json" if proxied else "python.json")
    counts = scratch / "counts.txt"
    environment = dict(os.environ, CODEX_AR_EDITION="advanced",
                       PYTHONPATH=os.pathsep.join(("src", os.path.join("advanced", "src"))))
    environment.pop("CODEX_AR_CORE", None)
    if proxied:
        environment.update(CODEX_AR_CORE="rust", CODEX_AR_ADVPROXY_COUNT=str(counts))
        if debug:
            environment["CODEX_AR_ADVSERVE_EXE"] = str(ROOT / "advanced" / "rust" / "target" / "debug" / "examples"
                                                       / "advserve.exe")
    # tests/ last: where a discover of advanced/tests has it once advancedcase is imported (a file run alone, as here,
    # that imports a module of tests/ without advancedcase - swap_engine_row - finds it as it does there)
    folders = [ROOT, ROOT / "src", ROOT / "advanced" / "src", ROOT / "tests"]
    # a test lane, not a reference: advanced/tests bring tests/no_real_codex.py (test_parts' worker installs it) and their
    # own stand-ins, so refguard's program does not run here (guard=False; test_rustdiff_refguard names this one file)
    subprocess.run(refpython.script_command(ROOT / "scripts" / "test_parts.py", "--worker", "advanced/tests", "--report",
                                            str(report), *files, paths=folders, guard=False),
                   cwd=str(ROOT), env=environment, creationflags=NO_WINDOW, capture_output=True)
    outcomes = json.loads(report.read_text(encoding="utf-8")) if report.is_file() else {}
    calls = {}
    if proxied and counts.is_file():
        for line in counts.read_text(encoding="utf-8").splitlines():
            for call, number in json.loads(line)["counts"].items():
                calls[call] = calls.get(call, 0) + number
    return outcomes, calls


def _outcomes(report) -> dict:
    """scripts/test_parts.py's report: {"outcomes": {test id: "pass" | "fail" | "error" | "skip" | ...}}."""
    outcomes = report.get("outcomes") if isinstance(report, dict) else None
    return dict(outcomes) if isinstance(outcomes, dict) else {}


def run(files, debug: bool) -> int:
    worst, green = 0, 0
    print("both lanes on %s" % refpython.describe())
    for name in files:
        with tempfile.TemporaryDirectory(prefix="car-advproxy-") as scratch:
            scratch = Path(scratch)
            python, _ = _lane([name], False, scratch, debug)
            rust, calls = _lane([name], True, scratch, debug)
            want, got = _outcomes(python), _outcomes(rust)
            differ = sorted(key for key in set(want) | set(got) if want.get(key) != got.get(key))
            bad = sorted(key for key, outcome in got.items() if outcome not in ("pass", "skip", "expected-failure"))
            ok = bool(got) and not differ and not bad and (sum(calls.values()) > 0 or name in NO_CODE)
            worst = worst or (0 if ok else 1)
            green += ok
            print("%-52s %s  tests %d  calls %s%s" % (name, "GREEN" if ok else "NOT GREEN", len(got),
                                                     json.dumps(calls, sort_keys=True),
                                                     "" if not differ else "  differ: " + ", ".join(differ[:6])))
    print("GREEN %d of %d files run" % (green, len(files)))
    return worst


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tag", default="v0.6.26")
    parser.add_argument("--markdown", action="store_true")
    parser.add_argument("--seat")
    parser.add_argument("--run", nargs="*", help="these files on both lanes; none: every GREEN and ready file")
    parser.add_argument("--debug", action="store_true", help="the debug build of advserve")
    parser.add_argument("--reference-python", metavar="bundled|system|PATH",
                        help="the Python both lanes run on (refpython.py; default bundled)")
    args = parser.parse_args()
    if args.reference_python:
        refpython.select(args.reference_python)
    if args.run is not None:
        files = args.run or sorted(set(GREEN) | {row["file"] for row in rows(args.tag) if row["status"] == "ready"})
        return run(files, args.debug)
    found = rows(args.tag)
    if args.markdown:
        counts = {}
        for row in found:
            key = row["status"]
            counts.setdefault(key, [0, 0])
            counts[key][0] += 1
            counts[key][1] += row["advancedcase"]
        print("| status | files | of them advancedcase |")
        print("|---|---:|---:|")
        for key in sorted(counts, key=lambda each: (each != "green on Rust", each != "ready", each)):
            print("| %s | %d | %d |" % (key, counts[key][0], counts[key][1]))
        print("| **all** | %d | %d |" % (len(found), sum(row["advancedcase"] for row in found)))
        return 0
    for row in found:
        if args.seat and args.seat not in row["status"]:
            continue
        print("%-56s %-18s %s" % (row["file"], row["status"], row["why"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
