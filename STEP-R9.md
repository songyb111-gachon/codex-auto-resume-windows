# R9 sixth part: control

Base `6af8e349c`, seat R9E. Units 17 to 21 of R9-PLAN 4.3. One target folder, `src/advanced/rust/target`, two offline Cargo jobs, debug examples, the absent Codex executable and every real-world guard set. Comparisons are against v0.6.26 on the bundled 3.14.10. `report::github::tests::what_gh_started_does_not_outlast_its_time_limit` cannot run beside CAR_NO_REAL_NETWORK (the runner refuses first), so it is left to GitHub.

The advanced proxy runs here (`tests/rustdiff/advproxy/ledger.py --run <files>`, one to two minutes a file). The remote cards and the resident's errand that the last part moved are green on both lanes: remote_setup_floor 4, two_residents 2, remote_structure 6, resident 32, telegram 68, local_api 66, local_api_lan 11 and remote_reach 23 tests.

## 17. The borrowed context

`control/context.rs` holds `Context`, what a card is lent of the runtime: state, faults, registry, paths, clock, states and arming. `capabilities/live.rs` implements it on the runtime itself, so a card's `&dyn Context` is the runtime borrowed inside its turn. Nothing is copied. The cards of resets, chat, conversations, earlycheck, follow, keepgoing, prompts, sendnow and steer take it. A caller still passes `&Runtime`.

The three live factories are `capabilities/{codexstart,sendnow,opencodex}`. Control keeps the WMI create (`codexstart::Create`), the send-now request and the button. The F6 construction site is `capabilities/codexstart.rs StartWithCodex::new` and stays the only advanced one beside the measuring hand. The words and limits a card and its engine share are defined beside the card, and the engine names them from there. The value helpers every card uses moved from resets to `control/kit.rs`, which lowers the pin of resets from 857 to 721.

Tests: car-adv's library 166, f6_pins 1, rcnow_credit 14, rcnow_revision 2, narrowtry_credit 17, goaltry_surfaces 14, ntc_surfaces 6, r9_ledger 3, advserve 22. Proxy files send_now 13, chat 12 and keep_going 15 are green on both lanes. diffs_advmake, diffs_advplug and diffs_advsurface ran 8 tests in 318 s, 4 EQUAL, 19 INTENDED (GF3, NTC and goaldiag names only), 0 DIFFER and 0 STALE. Placement 8 with 294 modules, 663 paths and 44 item pairs. The ratchet's rows are unchanged.

## 18. Accounts, analytics, fleet and power tasks

The five cards take `Context`, which now also lends the plug's owner, the fleet's file calls and the capability's own reading of its tasks. The owner is `Weak<dyn Owner>`, taken from the same `runtime.me`. All the weak callback sites stay where they were: account's two counters, the switch's stamp and journal, and the arming's plug (`powertasks::Bound`). A card's job never holds the runtime.

What a card and its engine share moved beside the card: `autoswitch/choice`, `analytics/rules`, `fleet/peers`, `powertasks/list` and the windows in `meter`. The live parts stay in the engine: the fleet's folder calls behind the typed `fleet::Files`, and `PowerAfterTasks` behind `powertasks::Stand`, whose error is the class it raised. Pins of engine/autoswitch, engine/fleet and engine/usage go down to 1001, 1473 and 1786.

tests/r9_control.rs is new. One borrow meets another writer's row and a fault told after it began. A job after the plug let go finds nothing, and the home can be removed.

Tests: library 166, acctmask_card 5, bughunt_adve 20, d15_account 9, d15_request 10, narrowtry_account 7, ntc_surfaces 6, ntr_account 7, r9_control 2, repeat_threads 1, v23w2_account_card 1 and advserve 22. diffs_advtime_analytics (both), diffs_advtime_fleet, diffs_advtime_power and diffs_advaccount_engines ran 14 tests in 1274 s, 661 EQUAL, 97 INTENDED (ADVE-1, ADVE-9, ADVE-10, NTC and NTC6 names), 0 DIFFER and 0 STALE. Proxy files fleet, account_restart, autoswitch_control, analytics and power_tasks are green on both lanes. Placement 8 with 299 modules, 673 paths and 44 item pairs. Ratchet rows unchanged.

## 19. The surfaces, the report and the measurement

`control/context.rs` gains `Live`, what a surface asks beyond a card: the windows read since the account changed, the stop's and the accounts' notices, the button, the update offered, the Agent Host's wait, the report's flow with its runtime, and one measurement run or completed. `capabilities/live.rs` answers each, so every downcast to a capability's own code is there. None is what the reference's surface leaves out.

`surfaces::World::measuring` stays in the world of the cards, because the advanced stub answers it with the bare world's and a test holds that. It hands an opaque `Made`, which only the engine opens. The order is unchanged: no hand is a refusal before anything runs, the hand and the run are inside one `catch_unwind`, and the seams are made afresh for each run. The report releases its slot before the flow is called.

The meter's thresholds are in `control/meter.rs`. The views of the anchor and of a watcher without its supervisor, and the local-proof rows, moved beside the status that shows them. No file of control, surfaces, report or asked names the engine, the runtime, a capability or the product.

Tests: library 166, r9_control 3 (a missing and a panicking measuring hand are the same refusal, made twice for two runs, no capability tripped), acctmask_card 5, anchor_last_status 6, bughunt_adve 20, goaltry_surfaces 14, localproof_diagnostics 4, narrowtry_parallel 4, nub_upkeep 9, repeat_host with every bridge command, bridge43_starts, advserve 22.

diffs_advsurface (all three), diffs_advreport_records and diffs_advreport_flow ran 13 tests in 179 s, 2491 EQUAL, 19 INTENDED (GF3, NTC and goaldiag names, as in unit 17), 0 DIFFER and 0 STALE. Proxy files surfaces 33, measure_v020 45, report 32, courier_card 11, rows 19 and usage 47 are green on both lanes. Placement 8 with 300 modules, 692 paths and 44 item pairs. The pins of engine/anchor, engine/usage, engine/usagestop and surfaces go down to 2337, 1729, 999 and 1437. Ratchet rows unchanged. test_rust_proxy_harness, test_rust_windows_languages and test_pyword_scan join the guards of every unit from here.

## 20. Control

`control/**`, `surfaces/**`, `report/**` and `asked` move into car-adv-control, rank 7, over the seven libraries below it, car-codex, car-config, car-control, car-machine, car-platform, car-policy, car-store, car-words and the existing bundled rusqlite. Every file moved unchanged. The product's own surfaces world, runners and live hands stay in car-adv. No edge to the engine or to the measurements.

Four line ceilings, five thread rows, one deep-thread allowance, three panic rows and the one kept-empty language list follow the files. All five planted faults were caught (root left out, wrong owner, second owner, dev edge up, writing call in resets.rs) and the tree was clean after them. Groundwork 21 and 12. Placement 8 with 300 modules, 692 paths and 44 item pairs. The ratchet moved 8/22/0/0 from car-adv (50/698/50/0 to 42/676/50/0) to car-adv-control.

Tests: car-adv's library 151 and control's 15 (166 before the split), acctmask_card 5, bughunt_advs 56, d15_account 9, f6_pins 1, network_guard 1, nu11p_mqr's whole program, r9_control 3, r9_platform 2, repeat_threads 1 and advserve 22.

diffs_advsurface (all three) and diffs_advreport (flow, github, goldens, records) ran 18 tests in 635 s, 2872 EQUAL, 19 INTENDED (the names of unit 17), 0 DIFFER and 0 STALE. Proxy files surfaces 33, report_document 10 and resident_unreadable 3 are green on both lanes. The guards passed (119).

## 21. The composition closed

car-adv is what is live: capabilities, engine, evidence, measure, plug, product and runtime, with the soak's memory probe. Its lib.rs has no public re-export. The three facades (`codex::account`, `courier::main`, `state::seam::accounts`) are gone, and the product runner, the shared adapter and the live profile host are named where they are. Tests and examples of car-adv name each library themselves. A use-tree rewriter moved 144 files, rustfmt and the compiler checked it.

The forwards left by units 6 to 19 inside the crates are gone too: goal, goaltry, hookclaims, localproof, remote, supervise, `runtime::faults`, `runtime::{Gil, sending}`, `control::remote`, `control::resets` and `control::sendnow`. The programs keep their one advanced dependency: the hook role calls `product::hook::main`, the measuring program takes `product::ROLE_RAISED`. Only the stub, an example, names car-adv-control as a dev dependency.

Two public re-exports stay on purpose. `capabilities::Raised` is the error type of the `Code` contract declared beside it. `product::{project_root, project_root_of, version}` are what the programs ask of the product, which may name only car-adv.

No generated table moved in this part. The memory probe and its features needed no change.

Tests: the nine libraries' own 231 (151 car-adv, 25 codex, 15 control, 12 courier, 12 policy, 7 platform, 7 store, 1 hook, 1 machine), car-adv-bin 20, and of car-adv acctmask_card 5, bughunt_adve 20, bughunt_advs 56, d15_courier 4, d15_engine 7, goaltry_surfaces 14, goaltry_world 28, localproof_diagnostics 4, localproof_statement 4, ntc_surfaces 6, nu11p_mqr's whole program, nub_upkeep 9, r9_control 3, r9_evidence 2, r9_ledger 3, r9_platform 2, r9_scoped 1, race_stophook 2 and advserve 22. The soak feature compiles. gen_advpolicy, gen_advstore and gen_nameprep say their tables are current. Both clippy runs with warnings denied, repeat_days and repeat_engine named with them, and both fmt checks passed.

diffs_advsurface, diffs_advhook, diffs_advcourier and diffs_advmake ran 22 tests in 804 s, 1930 EQUAL, 22 INTENDED (the names of units 16 and 17), 0 DIFFER and 0 STALE. Twelve proxy files are green on both lanes: surfaces 33, remote_setup_floor 4, two_residents 2, hook_input 16, hook_claim 15, ledger 29, registry 65, requires 15, chat 12, send_now 13, resident_state_busy 3 and account_card_findings 8.

Placement 8 with 300 modules, 725 paths and 45 item pairs. Groundwork 21 and 12. The ratchet passed with the rows of unit 20. Pins of control/resets and engine/goal go down to 717 and 812. The guards (154 tests with repeat coverage, tag amendments and the advanced stack beside them) found one thing, surfaces.rs one line past its pin. Two imports became one, and structure (58), clippy and control's tests passed again. The comparisons and proxy files ran on the build before that import.

## Gains and retained behaviour

- G4. Control builds without the engine, the runtime, a capability's code or the measurements. The compiler refuses an edge back.
- G5. A card can be tested over any `Context`. A job's hold on the runtime is weak by type, not by care.
- G6. One name for each item. car-adv forwards nothing, so a moved path cannot be read by accident.
- L3. No card, route, refusal, wire answer, file format, script or schema changed. The comparisons, the proxy files and the tests named above are the check. No strong cycle and no snapshot of runtime state was added (tests/r9_control.rs).
- L4. No test was removed or weakened. Tests that handed a card as a function value hand a closure now, because the card takes a trait object.

## Integration

The branch stands on `6af8e349c`. car-v0629-next has moved since (88a8ed6d2 when this was written), in the window crates. No window crate and no standard Cargo.lock was touched here.

Owed to GitHub: the whole differential with StatementDiff, test_the_record, the rest of car-adv's tests, the whole proxy lane with its page files (they need the C# window), check_rebuild, the edition audit, and `what_gh_started_does_not_outlast_its_time_limit`.

Units 22 to 28 wait for the end of the C# window. Nothing of 17 to 21 is left.
