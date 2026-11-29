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
    # seat page: the C# Advanced page through pagecase.py - every reply the window reads made by pagecase.Bridge, whose
    # plug runtime, state, arming and forwarded surfaces are car-adv's (advserve); window modules, run one at a time
    # under the GUI lock (rediff_page.py)
    "test_advanced_page_watched.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_chat_light.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_chat_reads.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_editor_opens.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_account.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_analytics.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_anchor.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_anchor_hint.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_arming.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_auto_check.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_chat.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_courier.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_early.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_editor.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_examples.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_steer.py": "page (steer.latest_status as the test patched it, asked while car-adv answers: car-adv asked, page_seams)",
    "test_advanced_page_options.py": "page (sendnow.wake as the test patched it, asked while car-adv answers)",
    "test_advanced_page_resets.py": "page (sendnow.wake as the test patched it, asked while car-adv answers)",
    "test_advanced_page_find.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_fleet.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_follow.py": "page (the reference's follow.view over car-adv's runtime and state)",
    "test_advanced_page_images.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_mirrored.py": "page (the layout audit's data from car-adv through the Bridge)",
    "test_advanced_page_no_footer.py": "page (no advanced code: NO_CODE)",
    "test_advanced_page_feed_refresh.py": "page (the listing from car-adv; core's tests folder on the lanes for its guiscan)",
    "test_advanced_page_layout_1.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_2.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_3.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_4.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_5.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_examples_layout.py": "page (the examples' audit data from car-adv through the Bridge)",
    "test_advanced_page_failed_measurement.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_remote.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_report.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_requirement_refused.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_runs.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_scheduled.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_usage.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_python_card_reads.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_window_findings.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_probe_ended.py": "page (no advanced code: NO_CODE)",
    "test_advanced_busy_light.py": "page (no advanced code: NO_CODE)",
    "test_advanced_chat_tab_room.py": "page (no advanced code: NO_CODE)",
    "test_advanced_late_words_locale.py": "page (no advanced code: NO_CODE)",
    "test_advanced_layout_deal.py": "page (no advanced code: NO_CODE)",
    "test_advanced_meter_glide.py": "page (no advanced code: NO_CODE)",
    "test_advanced_page_accounts.py": "page (no advanced code: NO_CODE)",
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
    "test_advanced_surfaces.py": ("S7.3a", "29 of 34 equal; the one-shot bridge's two (core's controlcli stub), "
                                  "test_nothing_the_mcp_surface_reaches_can_arm (a Python patch of Arming.arm car-adv "
                                  "cannot see) and two ResetBridgeTests that patch control.sendnow.wake"),
    "test_advanced_watch_log.py": ("S7.3a", "18 of 20 equal; the two patch runtime.state.journal/arming to raise on the "
                                   "state proxy, which watchlog's own reads in car-adv do not consult (`faults`)"),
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
    # seat page's --run: red alike on both lanes, a test of the window's build and not of the proxy
    "test_advanced_page_standard.py": ("S6.2a (D18)", "both tests fail alike on both lanes: the v0.6.26 test reads "
                                       "build/codex-auto-resume-mcp.exe, which make_gui.ps1 no longer builds (S6.2a: "
                                       "car-bin's Rust launcher, D18) - the tree's change, not the proxy's"),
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
    # seat page: the C# page's files that ask no bridge of this edition (the window's sources, its own probes and stand-ins)
    "test_advanced_busy_light.py": "the window's AdvancedCall against busycase's stand-in core; no reply of this edition",
    "test_advanced_chat_tab_room.py": "the window's sources and core's catalogs, and the window's own tab audit",
    "test_advanced_late_words_locale.py": "the window's own probe of the words it asks; no reply of this edition",
    "test_advanced_layout_deal.py": "pagecase's deal of the layout audits over the modules (arithmetic)",
    "test_advanced_meter_glide.py": "the window's own meter probe and its sources",
    "test_advanced_page_no_footer.py": "the window's sources and its own page switches",
    "test_advanced_probe_ended.py": "pagecase.ended's words over made-up processes",
    "test_advanced_page_standard.py": "the standard window's build and the edition audit's check (d)",
    "test_advanced_page_accounts.py": "the card's source against statement.PAGE_KEYS and surfaces.ARGUMENTS (constants)",
}


def page_file(name: str) -> bool:
    """Whether `name` drives the C# Advanced page (it reads pagecase.py, seat page): a window module, run ONE AT A TIME
    under the GUI lock - tests/rustdiff/rediff_page.py runs them; `run` leaves them out unless named."""
    path = ROOT / "advanced" / "tests" / name
    return path.is_file() and "pagecase" in path.read_text(encoding="utf-8", errors="replace")

# The names a HANDED or THROUGH module hands car-adv as data (a test may build them): any other function of the module
# imported by name is its own rule, not yet forwarded. ALL-CAPS names are constants and always data.
HANDED_NAMES = {
    "registry": {"CapabilityDef", "Ceilings", "Option", "Registry", "RegistryError"},
    "arming": set(),
    "policy": {"Policy"},
    "statement": {"Catalogs"},
    "state": {"StateError", "StaleGeneration", "Refused", "Scoped"},
    "ledger": {"ClaimLedger"},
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
        # seat page: a page file (S6.2a's row) is green or waits by its run, as a proxy file is
        page_run = base["unlock"] == "S6.2a" and (name in GREEN or name in RUN_WAITS)
        if base["reason"] != "proxy" and not page_run:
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
    # core's tests folder too (as seat proxy4a2 has it): a page file imports guiscan before advancedcase puts it there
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


def run(files, debug: bool, pages: bool = False) -> int:
    """Each file on both lanes. A page file (page_file: a window module) runs only where `pages` says so - the files a
    person names on the command line, one at a time under the GUI lock (rediff_page.py) - and is left out otherwise."""
    worst, green = 0, 0
    print("both lanes on %s" % refpython.describe())
    left = [name for name in files if not pages and page_file(name)]
    if left:
        print("left out, window modules (tests/rustdiff/rediff_page.py runs them under the GUI lock): %d" % len(left))
    files = [name for name in files if name not in left]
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
                                                     "" if not differ else "  differ: " + ", ".join(differ[:6])) +
                  ("" if differ or not bad else "  bad: " + ", ".join(bad[:6])))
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
        return run(files, args.debug, pages=bool(args.run))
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
