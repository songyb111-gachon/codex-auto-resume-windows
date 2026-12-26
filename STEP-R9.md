# R9 sixth part: control

Base `6af8e349c`, seat R9E. Units 17 to 21 of R9-PLAN 4.3. One target folder, `src/advanced/rust/target`, two offline Cargo jobs, debug examples, the absent Codex executable and every real-world guard set. Comparisons are against v0.6.26 on the bundled 3.14.10. `report::github::tests::what_gh_started_does_not_outlast_its_time_limit` cannot run beside CAR_NO_REAL_NETWORK (the runner refuses first), so it is left to GitHub.

The advanced proxy runs here (`tests/rustdiff/advproxy/ledger.py --run <files>`, one to two minutes a file). The remote cards and the resident's errand that the last part moved are green on both lanes: remote_setup_floor 4, two_residents 2, remote_structure 6, resident 32, telegram 68, local_api 66, local_api_lan 11 and remote_reach 23 tests.

## 17. The borrowed context

`control/context.rs` holds `Context`, what a card is lent of the runtime: state, faults, registry, paths, clock, states and arming. `capabilities/live.rs` implements it on the runtime itself, so a card's `&dyn Context` is the runtime borrowed inside its turn. Nothing is copied. The cards of resets, chat, conversations, earlycheck, follow, keepgoing, prompts, sendnow and steer take it. A caller still passes `&Runtime`.

The three live factories are `capabilities/{codexstart,sendnow,opencodex}`. Control keeps the WMI create (`codexstart::Create`), the send-now request and the button. The F6 construction site is `capabilities/codexstart.rs StartWithCodex::new` and stays the only advanced one beside the measuring hand. The words and limits a card and its engine share are defined beside the card, and the engine names them from there. The value helpers every card uses moved from resets to `control/kit.rs`, which lowers the pin of resets from 857 to 721.

Tests: car-adv's library 166, f6_pins 1, rcnow_credit 14, rcnow_revision 2, narrowtry_credit 17, goaltry_surfaces 14, ntc_surfaces 6, r9_ledger 3, advserve 22. Proxy files send_now 13, chat 12 and keep_going 15 are green on both lanes. diffs_advmake, diffs_advplug and diffs_advsurface ran 8 tests in 318 s, 4 EQUAL, 19 INTENDED (GF3, NTC and goaldiag names only), 0 DIFFER and 0 STALE. Placement 8 with 294 modules, 663 paths and 44 item pairs. The ratchet's rows are unchanged.
