"""The per-file table of the advanced proxy (maintainer Q3 (c)): every `src/advanced/tests/test_*.py` of the reference tag, and
whether it runs green on Rust through the proxy - or what it waits for.

    python -X utf8 tests/rustdiff/advproxy/ledger.py [--tag v0.6.26] [--markdown] [--seat S7.2b]
    python -X utf8 tests/rustdiff/advproxy/ledger.py --run test_advanced_x.py ... [--debug]
    python -X utf8 tests/rustdiff/advproxy/ledger.py --pages [--debug]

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
leaves it only with the row of table.py that put it there. `--pages` runs every GREEN file that opens the
Advanced page (`page_file`), which `--run` with no file and CI leave out; nothing else may use the desktop meanwhile.

Both lanes run on the reference's Python (Integration 10): the product's bundled embeddable 3.14.10 by default, as every
diff of tests/rustdiff does (refpython.py; `--reference-python bundled|system|PATH`, or CODEX_AR_REFERENCE_PYTHON). The
embeddable runtime ignores PYTHONPATH, so the lane's folders (this tree, `src`, `src/advanced/src`) reach the worker through
`refpython.script_command`'s boot; PYTHONPATH is still set for an installed interpreter and for what a test starts.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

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
    # proxy4a (completion part 4, the engine families): a code a test makes itself is car-adv's, its Scoped asked back
    # (advserve ops_proxy4a.rs, car-adv state::standin and Binding::scope); the modules' pure rules car-adv's (op)
    "test_advanced_capacity.py": "proxy4a (CapacityRetry(None) car-adv's, its Scoped the test's: ops_proxy4a.rs)",
    "test_advanced_gave_up.py": "proxy4a (CodexGaveUp(None) car-adv's: ops_proxy4a.rs)",
    "test_advanced_sign_in.py": "proxy4a (SignInRetry(None) car-adv's; protocol's method tables data, its rules op)",
    "test_advanced_rules.py": "proxy4a (StructuredRules(None) car-adv's, the test's Scoped asked; admitted.matching op)",
    "test_advanced_early_reset.py": "proxy4a (EarlyReset(None) car-adv's, its probe's fields read back)",
    "test_advanced_anchor_default.py": "proxy4a (engine.anchor's after_reset_on, reset_due: advserve op proxy4a.anchor.*)",
    "test_advanced_window_anchor_config_read.py": "proxy4a (window_anchor's asked world: worlds_proxy4a.rs, the test's Popen)",
    "test_advanced_window_anchor_weekly_looks.py": "proxy4a (window_anchor's asked world: worlds_proxy4a.rs)",
    "test_advanced_rule_copies.py": "proxy4a (no advanced code: NO_CODE)",
    "test_advanced_message_moves.py": "proxy4a (resetmessage.handed car-adv's: op)",
    "test_advanced_usagestop_carry_restart.py": "proxy4a (usage_pause through its world; codex.ipc's words data)",
    "test_advanced_usagestop_carry_unconfirmed.py": "proxy4a (usage_pause through its world; chat.paused_by_stop op)",
    "test_advanced_usagestop_carry.py": "proxy4a (usage_pause and reset_message through their worlds; chat op)",
    "test_advanced_reset_watch.py": "proxy4a (resetwatch's steps car-adv's; a test's Watch car-adv's over its state)",
    "test_advanced_window_anchor_quiet.py": "proxy4a (the asked world; core's errand guard the test's, main.rs `run`)",
    # proxy4a2 (the continuation of proxy4a): three more codes a test makes, codex.turns and codex.lineage over the
    # test's own Codex home, the wrap-up's words, and keep_going's looks asked (advserve ops_proxy4a.rs, worlds.rs)
    "test_advanced_other_sessions.py": "proxy4a2 (OtherSessions(None) car-adv's: its P18 and P16 hooks, ops_proxy4a.rs)",
    "test_advanced_queue_for_open.py": "proxy4a2 (QueueForOpen(None) car-adv's, no goals readable)",
    "test_advanced_pace.py": "proxy4a2 (analytics.pace car-adv's: op proxy4a.analytics.pace)",
    "test_advanced_keep_going.py": "proxy4a2 (keep_going's looks asked of the test, as empty_response's; keepgoing.allowed op)",
    "test_advanced_subagent.py": "proxy4a2 (subagent_parent's children read by car-adv's codex::lineage over the test's home)",
    "test_advanced_package_engine_kept.py": "proxy4a2 (the pipe's own Popen beside a test's patch of it; arming.why an attribute)",
    "test_advanced_codex_reads.py": "proxy4a2 (codex.turns Turns and codex.lineage Lineage car-adv's over the test's home)",
    "test_advanced_split_turns.py": "proxy4a2 (codex.turns Turns car-adv's; keep_going's looks asked)",
    "test_advanced_wordings.py": "proxy4a2 (wrapwords' check_custom and render car-adv's: op proxy4a.wrapwords.*)",
    "test_advanced_unknown.py": "proxy4a2 (inuse.tell reaches car-adv's registry; the failed turn's items of the told home)",
    "test_advanced_running_since_boot.py": "proxy4a2 (Turns.running and booted_of car-adv's; the lane has core's tests folder)",
    "test_advanced_usage.py": "proxy4a2 (the meter's own session and app_running asked, a session's call whole, the "
                              "pause's holds, wrapwords and usage.acting car-adv's; this PC's Codex home refused)",
    "test_advanced_feed.py": "proxy4b4 (courier.feed car-adv's, refresh over the test's opener asked; status_feed's code asked, its start the code's _launch)",
    # seat page: the C# Advanced page through pagecase.py - every reply the window reads made by pagecase.Bridge, whose
    # plug runtime, state, arming and forwarded surfaces are car-adv's (advserve); window modules, run one at a time
    # by `--pages`
    "test_advanced_page_watched.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_chat_light.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_chat_reads.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_editor_opens.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_account.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_analytics.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_anchor.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_anchor_hint.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_arming.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_auto_check.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_chat.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_courier.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_early.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_editor.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_examples.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_steer.py": "page (steer.latest_status as the test patched it, asked while car-adv answers: car-adv asked, page_seams)",
    "test_advanced_page_options.py": "page (sendnow.wake as the test patched it, asked while car-adv answers)",
    "test_advanced_page_resets.py": "page (sendnow.wake as the test patched it, asked while car-adv answers)",
    "test_advanced_page_find.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_fleet.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_follow.py": "page (the reference's follow.view over car-adv's runtime and state)",
    "test_advanced_page_images.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_mirrored.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_no_footer.py": "page (no advanced code: NO_CODE)",
    "test_advanced_page_feed_refresh.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_layout_1.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_2.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_3.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_4.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_layout_5.py": "page (every language at every scaling: the audit data from car-adv through the Bridge)",
    "test_advanced_page_examples_layout.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_failed_measurement.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_remote.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_report.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_requirement_refused.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_runs.py": "page (the Rust page's own sources: NO_CODE)",
    "test_advanced_page_scheduled.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_page_usage.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_window_findings.py": "page (the page's replies from car-adv through the Bridge)",
    "test_advanced_probe_ended.py": "page (no advanced code: NO_CODE)",
    "test_advanced_busy_light.py": "page (no advanced code: NO_CODE)",
    "test_advanced_chat_tab_room.py": "page (no advanced code: NO_CODE)",
    "test_advanced_late_words_locale.py": "page (no advanced code: NO_CODE)",
    "test_advanced_layout_deal.py": "page (no advanced code: NO_CODE)",
    "test_advanced_meter_glide.py": "page (no advanced code: NO_CODE)",
    "test_advanced_page_accounts.py": "page (no advanced code: NO_CODE)",
    # seat proxy5a (completion part 5, the engine families)
    "test_advanced_window_anchor.py": "proxy5a (window_anchor's asked world of proxy4a; the 'ready' file run)",
    "test_advanced_tokens_reader.py": "proxy5a (codex.tokens rollouts/read/unchanged/file_key car-adv's, read's local clock asked, FILE_BYTES as patched)",
    "test_advanced_usage_meter_skips.py": "proxy5a (a test's own UsageMeter car-adv's: its world asked of it, its Scoped's meter handle asked, a patched _read asked)",
    "test_advanced_app_running_answers.py": "proxy5a (UsageMeter._running on the test's object: car-adv's meter made for it; opentarget.app_running is core's pairing)",
    "test_advanced_meter_skip_wait.py": "proxy5a (UsageMeter car-adv's: SKIP_WAIT and the held backend's checks, its tick and errand over the pipe)",
    "test_advanced_meter_engine_elsewhere.py": "proxy5a (UsageMeter car-adv's; inuse.saw/elsewhere through car-adv's registry, which the plug's served_elsewhere hands core)",
    "test_advanced_headless.py": "proxy5a (codex.headless Follower, HeadlessRun, stop_all car-adv's; the test's sessions asked, the follower thread's asks answered at the test's next request)",
    "test_advanced_compact_done.py": "proxy5a (a test's own CompactContinue car-adv's, its world asked: the test's turns reader; its route's mode read back)",
    "test_advanced_compact_continue.py": "proxy5a (compact_continue car-adv's: the runtime's code's world asked - _open, follower, _app, _turns - and a test's own CompactContinue)",
    "test_advanced_off_cleanup.py": "proxy5a (the run kinds' tend car-adv's through their asked world; the Dashboard's Stop reaches car-adv's follower)",
    "test_advanced_silent_rearm.py": "proxy5a (silent_continuation's delivery car-adv's through code_call; EMPTY_REFUSED synced both ways)",
    "test_advanced_model_fallback.py": "proxy5a (ModelFallback car-adv's: its world asked, a follower of the test's own asked by name, the runs handle of the test's Scoped asked)",
    "test_advanced_headless_run.py": "proxy5a (headless_run car-adv's through its asked world; a test's own HeadlessRunCode and its tick; follower._run set through Follower::set_live)",
    "test_advanced_silent_continuation.py": "proxy5a (silent_continuation car-adv's; HeadlessRun's empty-input refusal sets car-adv's EMPTY_REFUSED, synced back)",
    # proxy5a2 (group 3): a test's own GoalContinuation and MarkerFreeContinuation car-adv's, their world asked of them;
    # marker_free's session asked of the test (refused.rs BARE -> ASKED); launch guards handed in (markerfree LaunchGuard)
    "test_advanced_p16_where.py": "proxy5a2 (GoalContinuation(None, home=) car-adv's, its goals read through codex.goals)",
    "test_advanced_channel_consent.py": "proxy5a2 (the set and the add written inside the test's guard: car-adv's opened_in; protocol.submitted car-adv's)",
    "test_advanced_goal.py": "proxy5a2 (the runtime's and a test's own goal code car-adv's; Goals, m2b_passed car-adv's; the code's `_session` the class's)",
    "test_advanced_marker_free.py": "proxy5a2 (marker_free's session asked of the test, the class's `_session`; a test's own channel car-adv's)",
    "test_advanced_overruled.py": "proxy5a2 (marker_free beside queue_for_open / other_sessions: its session asked, core's rule of the split)",
    # proxy5a2 (group 5): a hook a test patched with a function of its own asked of it (hooked.rs), the class's own hook
    # car-adv's code's, asked back as a nested request
    "test_advanced_usagestop_mark_first.py": "proxy5a2 (UsageStop.tick patched with the test's function: asked of it; its `real` car-adv's tick, asked back)",
    # proxy5a3: codex_chat ASKED (its channel's session the code's `channel._open`); chat.Channel and
    # promptqueue.ImageChannel forwarded, the channel a code names at P5 met as that class; usage_pause's `_remember` and
    # `_scoped` car-adv's; a state read replaced on the instance asked of the test; engine.managed synced to car-engine
    "test_advanced_chat_reset.py": "proxy5a3 (the chat channel's session asked: the code's `channel._open`)",
    "test_advanced_chat_paused_queue.py": "proxy5a3 (the chat channel asked; usage_pause's `_remember` and its own Scoped's `continuations.end` car-adv's)",
    "test_advanced_chat_pause.py": "proxy5a3 (the chat channel asked; reset_message's patched class `_session` its world's; `engine.managed` synced to car-engine)",
    "test_advanced_prompt_images_send.py": "proxy5a3 (ImageChannel forwarded: the channel prompt_queue names met as one; `sender`/`delivery` on the code car-adv's)",
    "test_advanced_prompt_mode.py": "proxy5a3 (prompt_queue's `watched_due(view)` on the code car-adv's)",
    "test_advanced_long_lines.py": "proxy5a3 (a patched ImageChannel.send wraps car-adv's picture channel's send)",
    "test_advanced_records_order.py": "proxy5a3 (runtime.state's in-flight reads replaced on the instance: asked of the test, car-adv's Faults::replaced)",
    # proxy5b: the flake traced - a port difference (the timer's shutdown waited for the read in progress), fixed in
    # car-adv's smtp::TcpWire (a deadline the stream keeps); 10 of 10 ledger runs green after
    "test_advanced_courier_mail_tls_time.py": "proxy5b (car-adv's mail over the asked wire, the time in all the stream's own deadline from the call's start)",
    # proxy5b: the asked Secrets backend
    "test_advanced_courier_card.py": "proxy5b (control.courier and courier.keep car-adv's over the asked Secrets backend; start, run and the code asked)",
    "test_advanced_courier_channels.py": "proxy5b (courier.channels lines/send/test/drain/pair, outbox and courier.main car-adv's: the asked Secrets, the asked opener, the smtplib stand-in asked at the session's level - car-adv's smtp::replaced)",
    "test_advanced_courier_process.py": "proxy5b (courier.main and parse car-adv's over an asked World - the mutex, work as the test patched it; launch's spawn, argv and bootstrap are the Python bootstrap's, the reference's by the brief)",
    "test_advanced_courier_start.py": "proxy5b (courier.main --check and parse car-adv's; the real command is the Python bootstrap's, run with -I)",
    # proxy5b2 (bundled 3.14.10; network_off on a run-private copy of it, INSTALLED - proxy5b3)
    "test_advanced_remote_setup_floor.py": "proxy5b2 (engine.remote's rules and a Resident the test made, car-adv's: its scope the test's own object, asked by name; running/launch asked)",
    "test_advanced_two_residents.py": "proxy5b2 (the runtime's local_api and telegram_remote ASKED: code._running/_launch asked, code.tick car-adv's; pair_state car-adv's card)",
    "test_advanced_remote_structure.py": "proxy5b2 (control.remote's pending, metrics, pause, cancel car-adv's over core's layer asked back)",
    "test_advanced_push_events.py": "proxy5b2 (the runtime's push_notices ASKED: code._paused/_launch asked; event_of, picked, bit car-adv's)",
    "test_advanced_keep_on_default.py": "proxy5b2 (the arming through RequireCase, car-adv's; courier.api and courier.telegram read for two constants alone, ROUTES and COMMANDS - data)",
    "test_advanced_network_off.py": "proxy5b2 (the runtime's tick over every shipped definition, car-adv's - push_notices, local_api, telegram_remote asked; both lanes on the bundled runtime's run-private copy whose ._pth names the lane's folders, INSTALLED - proxy5b3: its child finds the edition by PYTHONPATH)",
    # proxy5b3 (bundled 3.14.10)
    "test_advanced_resident.py": "proxy5b3 (courier.resident's serve and Roles car-adv's: the test's server asked, none handed car-adv's own on 127.0.0.1 alone - roles.server an api.Running view; courier.main --serve under the resident's mutex of the test's side, server= and rounds; INSTALLED for its child)",
    # proxy5b4 (bundled 3.14.10)
    "test_advanced_telegram.py": "proxy5b4 (courier.telegram's Poller, parse, readable, updates and run car-adv's: Secrets, opener, layer, clock and stop asked on the test's thread; a test's poller in car-adv's Roles started, stopped and watched on the test's side through the pump; registry.problems the reference's, as proxy2 left it)",
    "test_advanced_local_api.py": "proxy5b4 (courier.api's server car-adv's on 127.0.0.1: every request car-adv's, its Service's layer, Secrets, clock, page and the module's DEADLINE, client_of, host_allowed and hmac.compare_digest asked from car-adv's request threads, answered by the pump; Gate, the pure rules and page.render car-adv's)",
    "test_advanced_local_api_lan.py": "proxy5b4 (a server told it is open to the network, car-adv's on 127.0.0.1; a start for every network binds nothing - the test's Server and Running stand-ins handed car-adv's bind_address)",
    "test_advanced_credentials.py": "proxy5b4 (credentials.Secrets car-adv's over the test's registry and backend by target; WindowsCredentials car-platform's credman rules over the test's advapi32 stand-in - credman::Through, a seam the product never makes)",
    # proxy5c (completion part 5, the accounts and the auto-switch): the saved accounts, the sign-in file and the switch
    # car-adv's through advserve's `p5c` (ops_proxy5c.rs, advproxy/proxy5c_accounts.py), every hand asked of the test
    "test_advanced_autoswitch_profiles.py": "proxy5c (profiles.Profiles over an asked Host; codex.authfile; win.dpapi's stand-in seal keyed by the test's ENTROPY; os.replace's patched raise through authfile::install_replace_fault)",
    "test_advanced_autoswitch_swap.py": "proxy5c (swap.read_profile, switch, recover over an asked World: the test's patched _inventory, _clock, _sleep; its session_for, restart with `between` crossing back, read_real)",
    "test_advanced_autoswitch_unknown_read.py": "proxy5c (swap.switch/recover, account.parse car-adv's)",
    "test_advanced_autoswitch_delete_pending.py": "proxy5c (Profiles.delete_all's put-back through swap.unwind; the test's patched _app_running and _PRIVATE; the card's delete the reference's over the test's own store)",
    "test_advanced_autoswitch_ceiling_unread.py": "proxy5c (engine.autoswitch.AutoSwitch car-adv's: its store, hands and Scoped asked of the test's object)",
    "test_advanced_autoswitch_quiet_wait.py": "proxy5c (AutoSwitch car-adv's, the test's `_restart` and `_read_real` set after it was made, asked at each use; codex.restart forwarded)",
    "test_advanced_autoswitch_verified_later.py": "proxy5c (AutoSwitch car-adv's; control.autoswitch._in_use car-adv's; engine.usage's changed_at over the forwarded Profiles)",
    "test_advanced_page_account_meters.py": "proxy5c (the card's meters words over profiles.Profiles car-adv's)",
    "test_advanced_page_account_switch.py": "proxy5c (no advanced code: NO_CODE - the C# card's source and swap's, the engine's and Refusal's closed words, read as data)",
    "test_advanced_account.py": "proxy5c (account_switch's code asked: the test's code._read, _secrets, _hold, _ours - none of its own refuses; codex.account's pure readings car-adv's)",
    "test_advanced_account_narrowing.py": "proxy5c (control.account car-adv's: the card's offered/view over the test's reader, asked while its call stands)",
    "test_advanced_failed_measurement_words.py": "proxy5c (control.account's view car-adv's, its reader asked)",
    "test_advanced_account_switch.py": "proxy5c (control.account's switch car-adv's: the test's start, run and reader asked; its job crosses back when the test runs it)",
    "test_advanced_autoswitch.py": "proxy5c (AutoSwitch car-adv's; account_switch's code asked - HoldTests' code._ours)",
    # proxy5c2 (finishing proxy5c)
    "test_advanced_usage_switch.py": "proxy5c2 (the port gap: car-adv's usage World `switched` is the product's `_switched_at` over the saved accounts; the pause's `_mark` through code_call)",
    "test_advanced_account_restart.py": "proxy5c2 (MALR's codex_restart(home, read) hand asked through p4b2, its read crossing back as `malr_read`)",
    "test_advanced_account_meters.py": "proxy5c2 (control.autoswitch._READING a view of car-adv's memory; Read usage's read_all asked of the test, car-adv test seam install_read_all)",
    "test_advanced_autoswitch_security.py": "proxy5c2 (AutoSwitch's waiting, _why_not, choose and swap.recover/switch a test replaced, and a stand-in store's intent and attempts, asked by name: car-adv test seam autoswitch::install_replaced; _not_finished, waiting and _why_not forwarded)",
    # proxy5d (completion part 5, the S7.2c files): codex.ipc, compatdata, codex.wmi_escape, codex.sessions, codex.conversation,
    # codex.threads, autocheck and win.stopflag forwarded through advserve's `p5d` (ops_proxy5d.rs, advproxy/proxy5d_*.py)
    "test_advanced_ipc.py": "proxy5d (codex.ipc's Channel, stop/start/steer car-adv's over the test's scratch pipe, its own channel and gate asked, its patched limits)",
    "test_advanced_ipc_server.py": "proxy5d (codex.ipc Channel at SECURITY_IDENTIFICATION and server_trusted car-platform's; a replaced server_trusted asked)",
    "test_advanced_ipc_steer.py": "proxy5d (codex.ipc steer_turn car-adv's over the test's scratch pipe and gate)",
    "test_advanced_start_unconfirmed.py": "proxy5d (codex.ipc start_turn car-adv's over a fake app's pipe; the usage family's world as before)",
    "test_advanced_compat_data.py": "proxy5d (compatdata car-adv's: validate, overlay, in_force over the test's documents and folders)",
    "test_advanced_measure_stage4.py": "proxy5d (codex.sessions Origins car-adv's over the test's home, a replaced _row asked; protocol.methods_for over the test's patched table; measure.run as proxy4b2's)",
    "test_advanced_conversations.py": "proxy5d (the conversations card car-adv's over the test's patched inuse.home, asked; codex.threads Threads forwarded, its statements data)",
    "test_advanced_autocheck_grade.py": "proxy5d (autocheck's grade, settled and record car-adv's over the test's tables and paths; compatdata car-adv's)",
    # proxy5d2 (completion part 5 continued): the bridge's measure/measure-verdict over the runtime's seams (advserve `p5d2`,
    # ops_proxy5d2.rs, advproxy/proxy5d2_*.py)
    "test_advanced_measure.py": "proxy5d2 (the bridge's measure and measure-verdict car-adv's: the surfaces world's measuring over the runtime's given seams, asked; the live backend and session factory a test stood in for built over its stand-ins; proxy5d's wmi_escape and the probes' cli)",
    "test_advanced_measure_mauto.py": "proxy5d2 (autocheck.probe_engine car-adv's on its own scratch home, the engine asked of the test's stand-ins: official_engine, Backend._compatible, subprocess.run - car-adv test seam autocheck::stand_in; nothing started; MAUTO through measure.run as p4b2's)",
    # Integration 15 part 2: the files the branches proved only together
    "test_advanced_chat.py": "Integration 15 part 2 (proxy5a3's asked chat channel + proxy5d's Conversation; codex_chat's sender and delivery on the code; the lanes' Codex home beside the profile)",
    "test_advanced_stage4_routes.py": "Integration 15 part 2 (proxy5d's Origins; proxy5a's Follower with proxy5d2's restore as `_restore`)",
    # proxy5e (completion part 5, S7.3c's files): the report's reader and its file car-adv's (advserve `p5e`,
    # ops_proxy5e.rs; advproxy proxy5e_report.py)
    "test_advanced_report_records.py": "proxy5e (report.records.read car-adv's: the journal's bounds and the view as the test has them, a traced sqlite3.connect shown car-adv's own connections)",
    "test_advanced_report_document.py": "proxy5e (report.document assemble/check/check_login/encode car-adv's; MAX_BYTES as patched; the version and Windows build asked)",
    "test_advanced_own_report.py": "proxy5e (report.records.read car-adv's beside core's own report)",
    "test_advanced_hook_input.py": "proxy5e (hook.handler car-adv's: the document asked key by key, the hands on the call's second pipe so the budget's answer crosses a held hand, the limits as patched; a port difference fixed: every nested object kept to the allowed keys)",
    "test_advanced_hook_decl.py": "proxy5e (control.hookplugin and hook.format car-adv's, the test's WRITER/REMOVER asked; stop_hook_continuation's code asked its Codex home, its tick car-adv's)",
    # proxy5e2: report.flow car-adv's (advserve ops_proxy5e_flow.rs; advproxy proxy5e_flow.py)
    "test_advanced_report.py": "proxy5e2 (report.flow car-adv's: the test's Flow built in advserve, its hands on the flow's second pipe, its job threads' runtime asks queued on the main pipe, the home's kept mutex the test's HOLDER sees; DefinitionTests' registry.problems the reference's, as proxy2 left it for every file)",
    # proxy5f
    "test_advanced_measure_m4b.py": "proxy5f (measure.run car-adv's: M4B's stop_hook hand and hooks/list asked of the test)",
    "test_advanced_measure_v020.py": "proxy5f (measure.run car-adv's; a test's replaced Turns.latest asked: measure Context::latest_of)",
    "test_advanced_watched_setup.py": "proxy5f (reset_message's session the class's as the test replaced it: worlds `open`, proxy5f_codes)",
    "test_advanced_matrix_stop_reset.py": "proxy5f (reset_message's session as the test set it; the slow Rust lane was the catalogs' fresh %TEMP% copies scanned on first open - hard links now: 24 tests, both lanes, 34 min on a loaded PC)",
    "test_advanced_matrix_stop_reset_2.py": "proxy5f, as test_advanced_matrix_stop_reset.py (its share 2 of 4 since seat cifast, CI-SPEED-PLAN #17: the same MatrixCase and cases, swept from that file)",
    "test_advanced_matrix_stop_reset_3.py": "proxy5f, as test_advanced_matrix_stop_reset.py (its share 3 of 4 since seat cifast, CI-SPEED-PLAN #17: the same MatrixCase and cases, swept from that file)",
    "test_advanced_matrix_stop_reset_4.py": "proxy5f, as test_advanced_matrix_stop_reset.py (its share 4 of 4 since seat cifast, CI-SPEED-PLAN #17: the same MatrixCase and cases, swept from that file)",
    "test_advanced_send_now.py": "proxy5f (a test's SendNow car-adv's over its Scoped; code.schedule asked of the runtime's; ResetCredit.schedule replaced with a function asked by car-adv's reset_credit: hooked.rs, world seam p5f_hook)",
    # proxy5f3
    "test_advanced_steer_send.py": "proxy5f3 (steer_send car-adv's, its looks and write asked of the test: ops_proxy5f3.rs, proxy5f3_steer.py; control.steer's patched latest_status asked with the reference's home; a class-replaced claim_steer asked; two bridge requests at once nested on the pipe's floor: proxy5f3_floor.py)",
    # seat proxy5g (completion part 5, the codes withheld before): each one's hands refused first (refused.rs), then
    # asked of the test (ops_proxy5g.rs, proxy5g_worlds.py) - a hand it set none of stays refused
    "test_advanced_wake.py": "proxy5g (wake_for_reset car-adv's: the code's _timer and _start asked, its look through code_call; win.waketimer's WakeTimer car-adv's over the test's kernel32 and powrprof)",
    "test_advanced_window_anchor_wake_times.py": "proxy5g (WakeForReset._anchor_due on the test's object car-adv's, its _scoped standing in; window_anchor's asked world)",
    "test_advanced_window_anchor_weekly_sleep.py": "proxy5g (WakeForReset._anchor_due car-adv's over the test's _scoped; window_anchor's asked world)",
    "test_advanced_idle_update_check.py": "proxy5g (idle_update_check car-adv's: _run, _managed, _start, _installed asked; run_check car-adv's over the test's patched pwsh.executable and Popen; offer, encode, decode car-adv's)",
    "test_advanced_update_check_log.py": "proxy5g (idle_update_check car-adv's, its _log asked; said and run_check's reasons car-adv's; a test's own IdleUpdateCheck with the patched run_check asked)",
    "test_advanced_narrowing_parts.py": "proxy5g (a test's own UsageAnalytics car-adv's, its Scoped's analytics handle asked; usage_analytics' code asked)",
    "test_advanced_chosen_restart.py": "proxy5g (crash_restart car-adv's under the launcher's P13: the code's _stop and _notify asked)",
    "test_advanced_supervise.py": "proxy5g (crash_restart car-adv's: _stop and _notify asked; win.stopflag's StopFlag over the test's kernel, event_name and supervise.view car-adv's; a class-level patch of restart_noted/restarts_since reaches car-adv's state)",
    "test_advanced_analytics.py": "proxy5g (usage_analytics car-adv's: the code's _homes, _source and _local asked, the rollouts read by car-adv's codex::tokens, tokens.PASS_BYTES as patched asked at each pass; the card's patched reads the reference's, s73a)",
    "test_advanced_rows.py": "Integration 15 part 2 (proxy5f3's patched surfaces readers asked; compact_continue ASKED as proxy5a made it, BARE no longer)",
    "test_advanced_reset_message.py": "Integration 15 part 2 (proxy5f2's replaced _record_problem; a function replacing state.record_moved asked where car-adv's runtime writes the move: proxy5f3_state, runtime/moved.rs)",
    # proxy5k: fleet_view on car-adv - its world asked (ops_proxy5k.rs), every file call of engine::fleet the test's own
    # (fleet::with_folder), a pass on the test's thread answered there through the side channel (proxy5k_side.py)
    "test_advanced_fleet.py": "proxy5k (engine.fleet's functions and control.fleet's commands car-adv's, each file call asked of the test's os; fleet_view's code asked: _status, _spawn, the worker, _clock, _guarded; a pass on the test's thread answered there)",
    # seat proxy5h: the files that ran and differed, each traced
    "test_advanced_goal_verified_resets.py": "proxy5h (goal_continuation's P3 `gate` a test calls on the runtime's code: advserve code_call, RustCode SAID)",
    "test_advanced_power_tasks.py": "proxy5h (power_after_tasks ASKED: core's records and the turn history asked of the test, ops_proxy5h.rs power_code)",
    "test_advanced_usagestop.py": "proxy5h (core's errand guard entered through car-harness's store - Observe only and an administrator's disable hold the stop and the start; engineproxy errand_held)",
    "test_advanced_window_anchor_retry.py": "proxy5h (a state method and WindowAnchor's _stamp replaced by the test reach car-adv: test seams state::asked, capabilities::replaced)",
    # seat proxy5h2
    "test_advanced_parallel.py": "proxy5h2 (P12's pooled sends: car-harness's backend hands car-engine a worker send and its engine a store opener, each worker's asks answered on a Python thread of its own - workers.rs, engineworkers.py)",
    "test_advanced_window_anchor_state.py": "proxy5h2 (SaidTests amended by the maintainer 2026-11-30: Rust's own location `anchor.rs:N`; `code._scoped = None` unbinds car-adv's code, and an errand's own class reaches the watcher's log)",
    # seat proxy5i: the retry settings, the continuations' hand-over, open_to_send's asked world, core's errand guard
    "test_advanced_retry_route.py": "proxy5i (engine.retries car-adv's: a test's own RetrySettings, its session and clock asked; the held settings and live_session's config car-adv's)",
    "test_advanced_empty_response.py": "proxy5i (continued.handed car-adv's; empty_response's code car-adv's as before)",
    "test_advanced_limits_v0623.py": "proxy5i (prompts.next_slot car-adv's; state.schema handed)",
    "test_advanced_ceilings_raised.py": "proxy5i (schema.hourly_bound car-adv's over the test's stored statement; engine.steer's constants data)",
    "test_advanced_open_target.py": "proxy5i (open_to_send's world asked: the module's five hands as the test replaced them; core_candidate/own_candidate car-adv's; registry.problems stays the reference's by table.py's row)",
    "test_advanced_paced_expiry.py": "proxy5i (reset_message's patched `_session` the session its world opens)",
    "test_advanced_reset_credit.py": "proxy5i (schedule asked of car-adv's code; EarlyReset's probe set on car-adv's; core's errand guard read through car-harness, so Observe only refuses the write)",
    # proxy5j: car-adv's ledger and state on the test's own connection, asked statement by statement (proxy5j_ledger)
    "test_advanced_subagent_told_at_send.py": "proxy5j (a replaced runtime.ledger.claim asked by car-adv's Runtime::claim: runtime::claim::with_replaced_claim; P11 on core's own connection)",
    "test_advanced_once_more.py": "proxy5j (runtime.ledger car-adv's ClaimLedger on the test's connection: state::sql::run_elsewhere; once_more's schedule asked: proxy5f_codes.HOOKS)",
    "test_advanced_state.py": "proxy5j (attach and claim_record car-adv's on the test's own connection: state::sql::run_elsewhere, sql::autocommit)",
    # proxy5j2: core's engine proxy asks a replaced pre-send look; the Stop hook's shared claim car-adv's
    "test_advanced_ledger.py": "proxy5j2 (proxy5j's P11 on core's own connection; `engine.presend_problem = lambda claim: ...` asked by car-engine in its own look's place: Engine::presend_problem_replaced, engineproxy.py)",
    "test_advanced_hook_claim.py": "proxy5j2 (engine.hookclaims car-adv's: claim, blocked_at, spent_on; managed_policy asked, a replaced quiet_until and held_by_records asked through hookclaims::with_replaced, the latter on the claim's own connection)",
    "test_advanced_remote_reach.py": "Integration 15 part 2 (proxy5b4's remote card, courier api and keep with proxy5k's fleet; folder_problem's shape answered before its guarded homes are read)",
    # seat inthost (2026-12-14): the integrated host's CLI half (LAST-FILES-DESIGN H3b) is the advanced lane's stub
    "test_advanced_keep_on.py": "inthost (ReinstallTests: `cli.main([... 'install', '--edition-from', 'standard'])` with `edition.plug` patched runs the advanced lane's car-core-stub (seat coreharness: car-bin's install with car-adv's plug, `product::plug_in` over the test's --home, CAR_STUB_PLUG advanced) - car-bin decides whether to tell the plug, car-adv's Arming::edition_entered turns the home's rows off, read back through advserve; the rest proxy5f2's)",
    # seat inthost, H3a (the maintainer's answer (a) to LAST-FILES-DESIGN section 4, 2026-12-14): the tags' old methods are
    # the test's subject, run as on the reference lane; every v0.6.26 behaviour car-adv's
    "test_advanced_usagestop_legacy_hold.py": "inthost H3a (v0.6.25's and v0.6.26-beta's UsageStop methods patched onto the forwarded class: the replaced tick asked with core's own view, the old errand run in core's guard; what they read of the code car-adv's - its Scoped's continuations, the base class's _mark/holding/_count - and the hold written by car-adv's state: inthost_legacy.py, advserve hooked.rs `method_call`)",
    "test_advanced_usagestop_doubt_legacy.py": "inthost H3a (v0.6.25's UsageStop over the doubt car-adv wrote: as legacy_hold's row)",
}

# The beta's intended differences a file's tests meet (seat GF4, #70's Goal try; v0.6.27 beta): file -> [(the test, the
# intended-difference entry that holds it, what the beta does there)]. A file's row says them after its own reason, so a
# red or changed line of the file is read as the maintainer's choice (DECISIONS.md "Goal continuation on unmeasured engines")
# and not as a defect. The proxy's own world (advserve) gives goal_continuation no seam for the try - the app's hold,
# the Codex in force, the tries' file: `held`/`engine` None, `tries` None - so through it every line below still stays
# v0.6.26's and the status above is unchanged; the product's world (product/worlds.rs) has the seams, and
# tests/rustdiff/diffs_advturns_goaltry.py holds each of these differences step by step against the tag.
INTENDED = {
    "test_advanced_goal.py": [
        ("LoadedTests.test_without_m2b_the_standard_queue_route_stands_and_the_goal_is_left_alone, line 393: the subTests {} "
         "and PASS on codex-cli 0.1.0", "GF4-route-try-on-unmeasured-engine",
         "where the app holds the conversation the beta TRIES the Goal channel (the goal set active, the continuation "
         "queued, core takes it back at 150 s if Codex has not taken it) instead of one ordinary send with the goal left "
         "alone; the FAIL subTest stays narrowed, as every test that has M2b PASS on this Codex stays the channel of "
         "v0.6.26"),
    ],
    # seat beta1: fixb's F21 (M2b's goal_active_after holds only where the goal's identity is read from Codex's goals
    # database; the test's fake session has none), merged into the first beta with car-v0627-gf2
    "test_advanced_measure.py": [
        ("M2bTests.test_it_sets_the_existing_goal_queues_one_turn_and_records_booleans_only", "F21-m2b-goal-identity",
         "the record's goal_active_after is false where the goal's identity cannot be read from Codex's goals database "
         "(the test's session has no database); v0.6.26 said true from the status alone"),
    ],
}

# What `--run` takes as the beta's intended difference rather than a red test (seat beta1): test id -> the entry of
# tests/rustdiff/intended.json whose diff holds it. Only a test that passes on the reference's lane and fails on the
# proxy's counts as intended; each was checked to fail on that one assertion alone.
RUN_INTENDED = {
    "test_advanced_measure.M2bTests.test_it_sets_the_existing_goal_queues_one_turn_and_records_booleans_only":
        "F21-m2b-goal-identity",
    # Issue #74 (seat acctmask; seat b3fix found it on rust-proxy part 3): the card's candidate is masked among the saved
    # accounts' addresses. two@ and three@example.com read alike under v0.6.26's one-address mask, so Rust shows one more
    # letter of three@ ("th" before the mask) where the test asks account.mask's form; the pick, the candidate's id and
    # its state are the reference's (the tuple's first and third), and the test stops at that comparison.
    "test_advanced_account_meters.CandidateTests.test_the_next_candidate_is_the_one_choose_picks":
        "acctmask-saved-accounts-told-apart",
    # v0.6.28's window_anchor (seat line; found on rust-proxy part 3): a reset whose usage read fails is tried for half an
    # hour from the first look, however old the reset is. The test stamps a reset seen more than five hours ago
    # and looks once with every read failing: v0.6.26 ends it at that look (anchor.skip_unreadable), Rust has written no
    # code yet and holds it for the next look, and the test stops at that comparison. The file's other tests are equal.
    "test_advanced_window_anchor_retry.AFailedReadTests.test_a_reset_seen_long_ago_ends_at_once_with_one_line":
        "anchor-late-look",
    # v0.6.29's account_auto_switch (seat fixadv, ADVE-10; found on rust-proxy part 1): the last ten switch times are kept
    # whatever their age, so a clock that jumps a day ahead for a moment does not forget today's. The ceiling, the switch
    # a day later and every counted word are the reference's; the test stops at its last line, where the file holds the
    # nine older times beside the new one.
    "test_advanced_autoswitch.WhenTests.test_at_most_ten_a_day":
        "ADVE-10-times",
    # v0.6.29 (seat fixadv; rust-proxy part 1): whether the switch is still wanted is read again right before the app is
    # closed, and what cannot be read is no reason to close it. The test hands the look no view at all (None), which core
    # never does: v0.6.26 asks its replaced swap and says engine_alive, Rust asks nothing and closes nothing. The file's
    # other tests, with a view, are equal.
    "test_advanced_autoswitch_security.AStoppedSwitchSaysSo.test_engine_alive_from_a_switch_asks_for_the_notice":
        "ADVE-9",
}

# What a run found that the imports cannot say (`--run`): the seat or the reason a file still waits for, each with
# the tests that hold it. A file leaves this only into GREEN.
RUN_WAITS = {
    # proxy5f: reset_message's session and gate through the proxy (19 of 21 equal)
    # S7.3a's --run (debug advserve, bundled 3.14.10): what still holds each file of the surfaces' row
    # Integration 12's --run (the integrated tree: car-harness and advserve built, bundled 3.14.10): the queue's files
    # and rows now reach advserve and core's engine proxy; what differs is named, not traced yet.
    # Integration 12: S7.3a2 made these two codes; advserve makes them with refusing hands (refused.rs), so a test's own
    # seams for them (a handler read, a PowerShell runner) do not reach car-adv's code - an asked world (worlds.rs) would.
    # S7.3a2's --run (debug advserve, bundled 3.14.10)
    # seat inthost (2026-12-14, the integrated host's run): what holds each is a product seam, which beta.8 may not add
    # (no shipped file); the maintainer's
    "test_advanced_manual_switch.py": ("a product seam (beta.8: the maintainer)",
                                       "12 of 17 equal (release advserve, bundled 3.14.10). test_the_bridge_command "
                                       "patches control.autoswitch._saved with the test's Profiles, which car-adv's "
                                       "`saved(paths)` (control/autoswitch.rs, state::seam::accounts::live_profiles) and "
                                       "commands.rs `switch` never ask ('option_invalid'); "
                                       "SharedPathTests.test_the_look_switches_through_put_in patches AutoSwitch.put_in, "
                                       "which car-adv's look runs as its own - engine/autoswitch.rs's test seam `replaced` "
                                       "answers waiting, why_not, choose and swap.* only; and the two EndToEndTests and "
                                       "test_a_person_s_switch_is_not_counted_toward_the_ceiling call `busy` and `_keep` "
                                       "of the forwarded AutoSwitch (proxy5c_accounts), which has neither - test-side, but "
                                       "the file stays red without the two seams"),
    # proxy2 part 2: the files whose one red test is a send of a plug record (P11 at reserve_record)
    # proxy4b's --run (release advserve, bundled 3.14.10)
    # proxy4a's --run (bundled 3.14.10)
    # proxy5a2's --run (bundled 3.14.10), traced
    # proxy4a2: engine.usage is THROUGH (its constants data); these drive the module's class by name
    # proxy4a2's --run (bundled 3.14.10)
    # seat page's --run: red alike on both lanes, a test of the window's build and not of the proxy
    "test_advanced_page_standard.py": ("S6.2a (D18)", "both tests fail alike on both lanes: the v0.6.26 test reads "
                                       "build/codex-auto-resume-mcp.exe, which make_gui.ps1 no longer builds (S6.2a: "
                                       "car-bin's Rust launcher, D18) - the tree's change, not the proxy's"),
    # proxy5b2's --run (bundled 3.14.10): passes on both lanes with no call to advserve
    "test_advanced_courier_stream_headers.py": ("retired", "tests courier.http.stream, whose only caller is "
                                                "courier.pythonorg (D8: retired with the Python picker): car-adv has "
                                                "no stream, both lanes run the reference's (calls {})"),
    # proxy5e's --run (debug advserve, bundled 3.14.10): both lanes pass all 25, but two JobTests do not reach car-adv
    "test_advanced_shots.py": ("pictures", "proxy5e2: the seed's report (report_replies: written, then checked to the web) is "
                               "car-adv's shipped flow, compat_report ASKED (its hands the reference's defaults asked of "
                               "the test: the pinned clock, the patched find_gh and windows_version); NeedsTests, SeedTests, "
                               "JobTests, ComposeTests and StalenessTests pass on both lanes alike; MadeTests fails on both "
                               "lanes - all 16 pictures' recorded inputs name a file of this tree that moved since they "
                               "were made (the main session's pictures to remake; never here) - and on the Rust lane the "
                               "five Korean ones also read advanced-words/advanced-statement in English: car-adv's surfaces "
                               "resolve the locale 'system' from advserve's own CODEX_AUTO_RESUME_LANG (std::env), never "
                               "the test process's, which read_answers sets - a proxy world to hand (the test's language "
                               "per request), not a port difference"),
    "test_advanced_report_github.py": ("a product seam (beta.8: the maintainer)", "proxy5e: find_gh, environment, blob_sha, inspect, publish and run_process "
                                       "car-adv's (23 of 25 on car-adv's code, the test's FakeGh asked); two JobTests do not "
                                       "reach it - test_one_that_cannot_be_put_in_the_job_is_ended_unrun_and_gh_failed builds "
                                       "the reference's GhSession over its own run_process with the test's subprocess.Popen "
                                       "holding the started process (car-adv's ProcessRunner starts gh through car-platform's "
                                       "starter, which a test's Popen cannot stand in for: a starter seam handing "
                                       "car-platform's job a process the test started is needed), and "
                                       "test_a_process_still_running_when_its_starter_ends_is_ended_with_it runs the module in "
                                       "a python.exe child of its own, where no proxy is (the integrated host: proxy5e2 proved "
                                       "it with the test's exact call on the lane - the test's own interpreter with `-c` and the "
                                       "lane's environment never loads the shim, on the bundled 3.14.10 nor on an installed "
                                       "Python, since only the worker installs it and the child's path holds src and "
                                       "src/advanced/src alone; its run_process is the reference's). The other one waits for the integrated host too "
                                       "(proxy5e2): its processes are started by the test's subprocess.Popen and its job failures "
                                       "are the reference module's _job/_kernel, both in the test process - car-adv starts gh with "
                                       "car-platform's starter as a std::process::Child, which no process the test started can be, "
                                       "and a seam that let the test's Popen start car-adv's gh would leave its pipes, its wait and "
                                       "its time limit in the test process: the reference's own run_process, hollow. "
                                       "Seat inthost (2026-12-14) found the same two: the starter seam is in car-adv's "
                                       "report/github.rs ProcessRunner::run - a shipped file beta.8 may not touch"),
    # seat proxy5h's traces (debug advserve, bundled 3.14.10)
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
    "test_advanced_rule_copies.py": "engine.anchor's two constants against the C# window's copy, read as text",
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
    "test_advanced_page_account_switch.py": "the C# accounts card's source and swap's, the engine's and Refusal's closed words, read as data (proxy5c)",
    # v0.6.30: the C# page left the tree. These hold the Rust page's own sources (car-adv-window), read as text; what the page
    # gets from the bridge is car-adv-window's own Rust tests' and the bridge's own files' in this ledger.
    **dict.fromkeys((
        "test_advanced_chat_light.py",
        "test_advanced_chat_reads.py",
        "test_advanced_editor_opens.py",
        "test_advanced_page_account.py",
        "test_advanced_page_analytics.py",
        "test_advanced_page_anchor.py",
        "test_advanced_page_anchor_hint.py",
        "test_advanced_page_auto_check.py",
        "test_advanced_page_chat.py",
        "test_advanced_page_courier.py",
        "test_advanced_page_early.py",
        "test_advanced_page_editor.py",
        "test_advanced_page_examples.py",
        "test_advanced_page_examples_layout.py",
        "test_advanced_page_failed_measurement.py",
        "test_advanced_page_feed_refresh.py",
        "test_advanced_page_find.py",
        "test_advanced_page_images.py",
        "test_advanced_page_mirrored.py",
        "test_advanced_page_remote.py",
        "test_advanced_page_runs.py",
        "test_advanced_page_watched.py",
    ), "the Rust page's sources, read as text"),
}


def page_file(name: str) -> bool:
    """Whether `name` drives the C# Advanced page (it reads pagecase.py, seat page): a window module, run ONE AT A TIME
    by `--pages` (or by its name); `run` leaves it out otherwise."""
    path = ROOT / "src" / "advanced" / "tests" / name
    return path.is_file() and "pagecase" in path.read_text(encoding="utf-8", errors="replace")


# Files whose test starts a child `sys.executable -c ...` that finds the edition by PYTHONPATH (seat proxy5b2): the
# embeddable runtime ignores PYTHONPATH (its ._pth), so on it the child fails on both lanes - the runtime, not the
# product (the product's children carry their import roots as arguments, launch.BOOTSTRAP). Seat proxy5b3: both lanes
# of these run on a run-private copy of the reference's own runtime (`_pth_runtime`, made in the run's scratch folder),
# whose ._pth names the lane's folders as well - the bundled 3.14.10 still, what every other GREEN file runs on, where
# proxy5b2 took an installed twin of the same minor version (`py -3.14`, 3.14.7 here). An installed reference
# (`--reference-python system` or a path) honours PYTHONPATH and runs these as it is.
INSTALLED = {
    "test_advanced_network_off.py": "its first test's child imports the edition through PYTHONPATH",
    "test_advanced_resident.py": "NothingWhileOffTests' second test's child imports the edition through PYTHONPATH",
}


def _pth_runtime(scratch: Path, folders) -> str | None:
    """None when the reference's runtime honours PYTHONPATH; else the python.exe of a copy of its folder in `scratch`
    whose python3XX._pth adds `folders` (absolute) after its own lines: what PYTHONPATH gives an installed interpreter.
    The copy goes with the run's scratch folder; the runtime's own folder is not touched."""
    exe = refpython.interpreter()
    if not refpython.ignores_environment(exe):
        return None
    import shutil
    copy = Path(scratch) / "runtime-pth"
    shutil.copytree(exe.parent, copy)
    for pth in copy.glob("python*._pth"):
        lines = pth.read_text(encoding="utf-8").splitlines()
        lines += [str(Path(each).resolve()) for each in folders]
        pth.write_text("".join(each + "\n" for each in lines), encoding="utf-8")
    return str(copy / "python.exe")


# The names a HANDED or THROUGH module hands car-adv as data (a test may build them): any other function of the module
# imported by name is its own rule, not yet forwarded. ALL-CAPS names are constants and always data.
HANDED_NAMES = {
    # proxy5f3: `problems` stays the reference's (table.py's registry note: it judges definitions car-adv's closed types
    # cannot hold)
    "registry": {"CapabilityDef", "Ceilings", "Option", "Registry", "RegistryError", "problems"},
    "arming": set(),
    "policy": {"Policy"},
    "statement": {"Catalogs"},
    "state": {"StateError", "StaleGeneration", "Refused", "Scoped"},
    "state.session": {"StateError"},
    "ledger": {"ClaimLedger"},
    "courier.address": {"AddressRefused"},
    "courier.http": {"Failed"},
    # proxy4a2: the reference's exception and record types the forwarders raise and build
    "codex.turns": {"TurnsUnavailable", "Turn"},
    "codex.lineage": {"Child"},
    # proxy5a: the reference's record types the tokens forwarder builds
    "codex.tokens": {"Rollout", "Read"},
    # proxy5a2: the reference's goal record and its raise; markerfree's factory of the forwarded class
    "codex.goals": {"Goal", "GoalsUnavailable"},
    "engine.markerfree": {"make"},
    # proxy5b: the class a test's Secrets raises, which car-adv's asked backend says back
    "credentials": {"SecretError"},
    "courier.keep": {"NotSaved"},
    # proxy5c2: the saved accounts' exceptions the forwarded Profiles raises are the reference's own classes
    "profiles": {"Locked", "ProfileError"},
    # proxy5e: core's classes the report re-exports, raised by the forwarders with car-adv's code
    "report.records": {"ReadRefusal", "ReadRefused", "HistoryRead", "EngineSource"},
    "report.document": {"DocumentError", "DocumentRefusal", "DocumentRefused"},
    "report.github": {"Ready", "Sent", "Web", "ReportRefused", "GhTimeout", "GhSession"},
    "hook.handler": {"Hands"},
    "hook.format": {"HookFormat"},
    # proxy5f: the class a test patches a hook of (car-adv's reset_credit asks the patch: hooked.rs)
    "engine.credits": {"ResetCredit"},
    # proxy5f3: the class car-adv's steer refusal is raised as (runtime.py)
    "state.steers": {"SteerRefused"},
    # proxy5g: the reference's ctypes structures the WakeTimer forwarder makes its calls with (and a test builds)
    "win.waketimer": {"GUID", "SYSTEM_POWER_STATUS"},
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


# The tag's files this tree retired with the Python version card (D8, the maintainer's Q1 (a); S7.3d2 deleted them from
# src/advanced/tests): they test what the Rust edition does not have, so they have no row (Integration 14).
# tests/test_rustdiff_advproxy_retired.py holds the list to the files the tree no longer has.
RETIRED_D8 = ("test_advanced_python_card_reads.py", "test_advanced_python_choice.py", "test_advanced_python_deadlines.py",
              "test_advanced_python_retire.py", "test_advanced_python_sweep_later.py", "test_advanced_python_trickle.py")


def rows(tag: str) -> list:
    ledger = {row["file"]: row for row in advledger.ledger(tag) if row["file"] not in RETIRED_D8}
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
        for test, entry, what in INTENDED.get(name, ()):
            why += "; beta, intended (%s): %s - %s" % (entry, test, what)
        out.append({"file": name, "status": status, "why": why, "advancedcase": base["advancedcase"]})
    return out


# ------------------------------------------------------------------ --run

# The lane guard (seat proxy4a2, both lanes): every variable a home or an installation root is read from (refguard's
# HOMES - the reference reads USERPROFILE, HOME and Path.home(), CODEX_HOME, LOCALAPPDATA, APPDATA; the program-files
# roots are where an engine is looked for) points inside the run's own temp tree, so no default the reference or car-adv
# falls back to resolves to this PC's Codex home, its installation (%USERPROFILE%\.codex-auto-resume), a CODEX_HOME of
# the user's environment or a real engine. A test's own explicit values (a home it hands, `mock.patch`) are untouched:
# this is the process's starting environment only. tests/test_rustdiff_advproxy_lane.py holds it.
LANE_HOMES = ("USERPROFILE", "HOME", "CODEX_HOME", "LOCALAPPDATA", "APPDATA", "ProgramW6432", "ProgramFiles",
              "ProgramFiles(x86)", "ProgramData", "CommonProgramFiles", "CommonProgramW6432", "CommonProgramFiles(x86)")


def _scratch_codex_home(base: dict) -> Path | None:
    """`base`'s CODEX_HOME where its caller made it a scratch one - a folder that is not there, inside the run's temp
    tree and outside `base`'s own `.codex` and `.codex-auto-resume` - else None. A caller gives the lanes such a home to stand
    for a machine with no Codex home; a CODEX_HOME inside the lane's profile
    (`<profile>\\.codex`) is `%USERPROFILE%\\.codex` to car-adv's guards, which refuse it as this PC's own."""
    import tempfile
    given = base.get("CODEX_HOME")
    if not given:
        return None
    try:
        home = Path(given).resolve()
        temp = Path(tempfile.gettempdir()).resolve()
        if home.exists() or not home.is_relative_to(temp):
            return None
        for name in ("USERPROFILE", "HOME"):
            for real in ((".codex", ".codex-auto-resume") if base.get(name) else ()):
                if home.is_relative_to((Path(base[name]) / real).resolve()):
                    return None
    except (OSError, ValueError):
        return None
    return home


def lane_environment(base: dict, profile: Path) -> dict:
    """`base` with every LANE_HOMES variable inside `profile` (made here), HOMEDRIVE/HOMEPATH dropped (Path.home()
    reads USERPROFILE first, and nothing else then)."""
    profile = Path(profile).resolve()
    out = dict(base)
    kept = _scratch_codex_home(base)
    for name in LANE_HOMES:
        # the Codex home (Integration 15 part 2): a scratch folder beside the profile, not `<profile>\.codex` - that
        # one is `%USERPROFILE%\.codex` to car-adv's guards (ops_proxy4b2 `real_homes`), which refuse it as this PC's
        # own, so a test that names no home of its own (test_advanced_chat's bridge send) met ConfigError on Rust alone
        where = {"USERPROFILE": profile, "HOME": profile,
                 "CODEX_HOME": kept or profile.parent / (profile.name + "-codex-home"),
                 "LOCALAPPDATA": profile / "AppData" / "Local", "APPDATA": profile / "AppData" / "Roaming"}.get(
            name, profile / "_roots" / name.replace("(", "").replace(")", ""))
        if name != "CODEX_HOME":            # the Codex home is not made: a default one is a folder that is not there
            where.mkdir(parents=True, exist_ok=True)
        out[name] = str(where)
    out.pop("HOMEDRIVE", None)
    out.pop("HOMEPATH", None)
    return out


def _lane(files, proxied: bool, scratch: Path, debug: bool):
    report = scratch / ("rust.json" if proxied else "python.json")
    counts = scratch / "counts.txt"
    environment = lane_environment(dict(os.environ, CODEX_AR_EDITION="advanced",
                                        PYTHONPATH=os.pathsep.join(("src", os.path.join("src", "advanced", "src")))),
                                   scratch / ("profile-rust" if proxied else "profile-python"))
    environment.pop("CODEX_AR_CORE", None)
    if proxied:
        environment.update(CODEX_AR_CORE="rust", CODEX_AR_ADVPROXY_COUNT=str(counts))
        if debug:
            environment["CODEX_AR_ADVSERVE_EXE"] = str(ROOT / "src" / "advanced" / "rust" / "target" / "debug" / "examples"
                                                       / "advserve.exe")
    # core's tests folder last (seat proxy4a2): the advanced suite runs in one process on CI, where an earlier file's
    # advancedcase has put it on the path by the time a file that imports core's test modules without it loads
    # (test_advanced_running_since_boot); one file alone needs it too. Both lanes get the same path.
    folders = [ROOT, ROOT / "src", ROOT / "src" / "advanced" / "src", ROOT / "tests"]
    # a test lane, not a reference: src/advanced/tests bring tests/no_real_codex.py (test_parts' worker installs it) and their
    # own stand-ins, so refguard's program does not run here (guard=False; test_rustdiff_refguard names this one file)
    # PYTHONPATH's folders, absolute, in a run-private runtime's ._pth (seat proxy5b3, INSTALLED)
    which = _pth_runtime(scratch / ("pth-rust" if proxied else "pth-python"),
                         [ROOT / "src", ROOT / "src" / "advanced" / "src"]) if any(each in INSTALLED for each in files) else None
    done = subprocess.run(refpython.script_command(ROOT / "scripts" / "test_parts.py", "--worker", "src/advanced/tests",
                                                   "--report", str(report), *files, paths=folders, guard=False,
                                                   which=which),
                          cwd=str(ROOT), env=environment, creationflags=NO_WINDOW, capture_output=True)
    SAID["rust" if proxied else "reference"] = (done.stdout + done.stderr).decode("utf-8", "replace")
    outcomes = json.loads(report.read_text(encoding="utf-8")) if report.is_file() else {}
    calls = {}
    if proxied and counts.is_file():
        for line in counts.read_text(encoding="utf-8").splitlines():
            for call, number in json.loads(line)["counts"].items():
                calls[call] = calls.get(call, 0) + number
    return outcomes, calls


# What the last file's lanes printed, by lane: a file that is not GREEN says why its tests failed (`failures`).
SAID = {}


def failures(said: str, most: int = 60) -> list:
    """unittest's own blocks of the tests that failed (`FAIL:` or `ERROR:` and what follows, up to the summary), at most
    `most` lines; where there is none, the last lines printed. A red part names its reason in the run's own log."""
    lines = said.replace("\r\n", "\n").split("\n")
    first = next((at for at, line in enumerate(lines) if line.startswith(("FAIL: ", "ERROR: "))), None)
    if first is None:
        return [line for line in lines if line.strip()][-12:]
    last = next((at for at, line in enumerate(lines) if at > first and re.match(r"Ran \d+ tests? in ", line)), len(lines))
    found = [line for line in lines[first:last] if line.strip()]
    return found if len(found) <= most else found[:most] + ["(%d more lines)" % (len(found) - most)]


def _outcomes(report) -> dict:
    """scripts/test_parts.py's report: {"outcomes": {test id: "pass" | "fail" | "error" | "skip" | ...}}."""
    outcomes = report.get("outcomes") if isinstance(report, dict) else None
    return dict(outcomes) if isinstance(outcomes, dict) else {}


def run(files, debug: bool, pages: bool = False, seconds: dict | None = None) -> int:
    """Each file on both lanes. A page file (page_file: a window module) runs only where `pages` says so - the files a
    person names on the command line, or all of them with `--pages` - and is left out otherwise.
    `seconds`, a dict, is filled with what each file took on both lanes together, keyed src/advanced/tests/<file> (seat ciopt:
    what rust.yml deals its proxy parts by, tests/rustdiff/rust_deal.py); every line is flushed as it is printed, so a
    run's log carries each file's time."""
    worst, green = 0, 0
    print("both lanes on %s" % refpython.describe(), flush=True)
    left = [name for name in files if not pages and page_file(name)]
    if left:
        print("left out, window modules (tests/rustdiff/advproxy/ledger.py --pages runs them): %d" % len(left),
              flush=True)
    files = [name for name in files if name not in left]
    for name in files:
        started = time.perf_counter()
        with tempfile.TemporaryDirectory(prefix="car-advproxy-") as scratch:
            scratch = Path(scratch)
            python, _ = _lane([name], False, scratch, debug)
            rust, calls = _lane([name], True, scratch, debug)
        if seconds is not None:
            seconds["src/advanced/tests/" + name] = round(time.perf_counter() - started, 1)
        want, got = _outcomes(python), _outcomes(rust)
        differ = sorted(key for key in set(want) | set(got) if want.get(key) != got.get(key))
        meant = sorted(key for key in differ if key in RUN_INTENDED and want.get(key) == "pass"
                       and got.get(key) == "fail")
        differ = [key for key in differ if key not in meant]
        bad = sorted(key for key, outcome in got.items() if outcome not in ("pass", "skip", "expected-failure")
                     and key not in meant)
        ok = bool(got) and not differ and not bad and (sum(calls.values()) > 0 or name in NO_CODE)
        worst = worst or (0 if ok else 1)
        green += ok
        print("%-52s %s  tests %d  calls %s%s" % (name, "GREEN" if ok else "NOT GREEN", len(got),
                                                 json.dumps(calls, sort_keys=True),
                                                 "" if not differ else "  differ: " + ", ".join(differ[:6])) +
              ("" if differ or not bad else "  bad: " + ", ".join(bad[:6])) +
              "".join("  intended (%s): %s" % (RUN_INTENDED[key], key) for key in meant), flush=True)
        if not ok:
            for lane, found in (("reference", want), ("rust", got)):
                if lane == "rust" or any(found.get(key) in ("fail", "error") for key in differ):
                    for line in failures(SAID.get(lane, "")):
                        print("    %s | %s" % (lane, line), flush=True)
    print("GREEN %d of %d files run" % (green, len(files)), flush=True)
    return worst


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--tag", default="v0.6.26")
    parser.add_argument("--markdown", action="store_true")
    parser.add_argument("--seat")
    parser.add_argument("--run", nargs="*", help="these files on both lanes; none: every GREEN and ready file")
    parser.add_argument("--pages", action="store_true",
                        help="every GREEN file that opens the Advanced page, on both lanes, one at a time")
    parser.add_argument("--debug", action="store_true", help="the debug build of advserve")
    parser.add_argument("--reference-python", metavar="bundled|system|PATH",
                        help="the Python both lanes run on (refpython.py; default bundled)")
    args = parser.parse_args()
    if args.reference_python:
        refpython.select(args.reference_python)
    if args.pages:
        os.environ["CAR_NO_REAL_ENGINE"] = "1"
        return run(sorted(name for name in GREEN if page_file(name)), args.debug, pages=True)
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
