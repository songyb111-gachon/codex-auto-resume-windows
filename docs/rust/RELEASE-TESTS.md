# What the release run tests (from v0.6.27's first beta)

Until v0.6.27-alpha, `.github/workflows/release.yml` ran the Python suite in six parts
(`python scripts/test_parts.py --lane release`): `tests/` as the standard edition and `src/advanced/tests/` as the
advanced one, on the Python core. From the first beta (maintainer, 2026-12-04, DECISIONS.md "첫베타") the Python core stays
in the tree only as the diff reference, and the release run tests what it ships:

- `rust` calls `.github/workflows/rust.yml` (`workflow_call`), the same jobs dev runs: `rust` (cargo fmt, clippy, test
  and deny in both workspaces, the groundwork check), `rebuild`, `package` (both archives and Setup exes, the edition
  audit, every published bootstrap, the installer's proofs), `rust-build`, `rust-core` (the standard suite on the Rust
  core in each edition's lane, 7 parts each), `rust-proxy` (the advanced proxy's GREEN files, 4 parts, and the real MCP
  launcher check), and `release-gate`, which says `tested=true` only when all of them passed.
- `test` runs, in two parts on the Python core, exactly the files of the old release lane that no Rust job runs
  (`python tests/rustdiff/rust_lanes.py --release-rest`), computed from what the Rust jobs run, so nothing the release
  tested before goes untested.
- `build` starts only when `rust` succeeded with `tested == 'true'` and every part of `test` passed; in a private copy
  of the repository neither runs and it builds at once, as before.
- `rustdiff` calls `.github/workflows/rustdiff.yml` (seat diffci), every rustdiff family against v0.6.26, beside the
  others; `publish` waits for `build` and for it (`tested == 'true'`), so gate check 1 holds at every release. The
  section "The rustdiff families" below says what it runs.

## The rustdiff families (seat diffci; the maintainer's T6 of 2026-12-06)

`tests/rustdiff/run.py` runs every diff family - one input through the v0.6.26 reference (its own source from the tag, on
the bundled Python 3.14.10) and through the Rust build, the answers held equal or to an intended entry - and the final's
gate check 1 is "every rustdiff diff equal". Until this seat no workflow ran it. `.github/workflows/rustdiff.yml` does:

- **when**: weekly on dev (Wednesday 17:00 UTC, Thursday 02:00 KST; python-lanes.yml keeps Sunday 02:00 KST; the schedule
  runs main's copy of the file, so every job checks out `dev`), by hand (`gh workflow run rustdiff.yml --ref <branch>`),
  and in every release run (`workflow_call` from release.yml's `rustdiff` job, on the release's ref).
- **build** (one job, about 30 minutes): both workspaces' release builds with the checked flags, as rust.yml's rust-build,
  and every program the harness would otherwise build on demand - car-adv's fifteen examples, the advanced lane's
  car-core-stub and car-platform's debug probe - kept as the `rustdiff-build` artifact. tests/test_rust_diff_ci.py holds
  the list to the harness's own.
- **diff** (8 parts): `run.py --reference v0.6.26 --part K/8 --annotate --report ... --seconds ...`. A family (`diffs`,
  every `diffs_*.py`, every `*_diffs.py`; 136 today) goes whole to one part, dealt by scripts/test_parts.py's `deal`
  over `tests/data/rustdiff_durations.json`; a family that table lacks weighs its test count at the measured seconds per
  test (35 s a test until the table has figures: the alpha's whole run, 574 tests in 20,085 s; about 45 minutes a part). Each
  part keeps `rustdiff-part-K` (every outcome, each differing case with its family and error, the seconds); a differing
  case is an error annotation `rustdiff <family>` naming the case. `run.py --list-parts 8` prints the deal and runs
  nothing; `run.py --refresh-seconds <the parts' seconds files>` writes the table.
- **live-wmi** (one job): `run.py -k MwLiveTests --no-skips` with `CODEX_AR_LIVE_WMI=1` on that one step - the only case
  that needs it, the held ledger's holder of test_advanced_measure's live WMI test - which fails where the case skips.
- **guards**: every real-world guard car-platform knows is set for every job (`CAR_NO_POWER_ACTION`, `CAR_NO_REAL_ENGINE`,
  `_POWER`, `_LAUNCH`, `_PROCESSES`, `_SECRETS`, `_NETWORK`, `_IPC` in the workflow's env; `_REGISTRY` and `_TOAST` under
  each job's runner.temp before any diff). No job or step lifts one. Six classes whose subject is the act a guard refuses
  (SpawnDiff and OpenerDiff a program started, ToastDiff a toast, PortFixAGhDiff gh, LiveQuestions the live process table,
  MwLiveTests the WMI helper, which car-platform's spawn refuses to start under the launch guard) only differ under it -
  the alpha's whole run with every guard set had the first five red, and green without; the live case skipped there - so
  on CI only (GITHUB_ACTIONS) run.py's `UNGUARDED` runs each after the rest with that one guard out of
  the environment and puts it back; on a person's PC nothing is lifted. `CODEX_AUTO_RESUME_CODEX_EXE` is the harness's,
  as in rust.yml: refguard.py puts it where no codex.exe is.
- **release-gate**: in a release's call only, `tested=true` once build, every part and the live job passed.

Least privilege: `contents: read` at the top and nothing else, no secret, no token kept; concurrency
`rustdiff-[release-]<ref>`, never cancelled; 90 minutes a job at most (the live job 30, the gate 5). Wall time: rustdiff's
build and its longest part, about 30 + 45 minutes by the estimate, run beside rust.yml (about 60 minutes) and `build`
(about 15 after it), and only `publish` waits for both, so the release run grows by about 0-15 minutes while the estimate
holds; the first run's seconds (`--refresh-seconds`) make the deal a measured one. It starts 11 more jobs (build, eight
parts, the live job, the gate).

## On dev, main and pull requests (from v0.6.27-beta.3)

From beta.3 (seat gate; the maintainer's T1/T2/T7/T10 of 2026-12-06, DECISIONS.md "Tests Rust-centred") `.github/workflows/test.yml`
tests what the release tests, on every push to dev and main and on every pull request, a fork's included:

- `rust` calls `.github/workflows/rust.yml`, the release's jobs, plus each edition's program run through install, status and
  uninstall in a scratch home (`rust-build`'s smoke step, the Python CLI smoke's replacement) and, where the tree is not
  main's already, the standard lane and the proxy again on main's tree, the `*.ko.md` files taken off (the main view).
  rust.yml's own push trigger names only the Rust work branches, so dev's Rust jobs run once, in test.yml's run.
- `rest` runs this page's rest (`rust_lanes.py --release-rest`) on the Python core in release.yml's two parts, on dev's tree
  and on main's.
- `tooling` compiles every source and runs the tools' own tests (`scripts/test_parts.py --tooling`) on the newest Python
  line (3.15); every other job pins 3.14.10.

A dev run starts 39 jobs (rust.yml's 34 with the main view, 4 of `rest`, 1 of `tooling`) where test.yml's Python lanes
and rust.yml started 59; main and a pull request into main start 26. A fork's pull request gets the read-only token,
no secret, and restores the cache dev and main saved without writing one (`tests/test_workflow_privilege.py`
ForkPullRequestTests).

That the switch loses no test is proved, not assumed: a run of the side-by-side commit (test.yml's Python lanes beside the
gate) keeps every part's outcomes, and `python scripts/test_parts.py --held <downloaded run> --held-report held.json`
says, for every test id the Python lanes ran (by id, edition and tree), whether the gate's jobs ran it too and how it
ended. It exits 0 only when none is MISSING, in an OTHER-PLACE, SKIPPED-NOW, FAILS-NOW or UNREVIEWED, except what the
committed ledger `tests/held_ledger.json` (`--held-ledger`) holds: a skip or an absence (never a failure) held by a cargo
test or diff case a reviewer has reproduced (its `reviewed`), or retired by the maintainer's dated word. A subtest the Python
lanes skipped is held by its whole test passing, a skipped setUpClass by its class's tests passing.

The counts below are `python -X utf8 tests/rustdiff/rust_lanes.py --inventory --markdown` at commit 9cb1eeb7d (the
first beta's candidate); the script is the definition, this page a record of it. `tests/test_rust_lanes.py`
ReleaseCallTests holds the shape: every file of the release lane is run by a Rust job or by `test`, none twice in `test`.

## Counts

- release lane (scripts/test_parts.py --lane release): 992 files, 704 of tests/ and 288 of src/advanced/tests
- run by rust-core standard: 704; by rust-core advanced: 704; by rust-proxy: 224 (and 1 by its real-launcher step)
- run by no Rust job, so by release.yml's test job on Python: 61 (58 core-independent, 3 reference-only); left out of the release: 2 (retired: test_advanced_courier_stream_headers.py, test_advanced_start_wait.py)

Besides these files, `cargo test` runs the Rust crates' own tests in both workspaces (the `rust` job); they are no file of
the Python lane.

## Kinds of the rest

- **core-independent** (58): the 51 window modules, which drive the C# Advanced page the advanced archive ships against
  stand-in cores (the proxy leaves them to the GUI lock, `tests/rustdiff/rediff_page.py`), and the build, repository,
  data and picture files (`test_advanced_vocab_export`, `test_advanced_rust_placement`, `test_advanced_stack`,
  `test_advanced_compat_data_dated`, `test_advanced_inuse_asks_app`, `test_advanced_shots`, `test_advanced_shots_render`).
  These must run in the release; no Rust job runs them.
- **reference-only** (3): files that test the Python reference's advanced code where car-adv ships the same subject
  (`REFERENCE_ONLY` in `tests/rustdiff/rust_lanes.py`): the capability pairs, the manual switch and the GitHub report.
  They keep running in the release, so nothing is lost; only the maintainer takes one out. Of the eight T8 named,
  `test_advanced_keep_on` and the two usagestop legacy files run on Rust now (the proxy; the integrated host's H3a).
- **retired** (2, seat t8, 2026-12-14): `test_advanced_courier_stream_headers` and `test_advanced_start_wait` test what
  D8 retired with the Python picker and car-adv never ported (`courier.http.stream`, `control.pythons`). DECISIONS.md T8
  (the maintainer's yes of 2026-12-06, "kept until the final, then retired with dated entries"), brought into beta.8 by the
  maintainer's answer of 2026-12-14, takes them out of release.yml's `test` and test.yml's `rest` (dev's tree and main's).
  Each stays in the tree unedited and runs on in python-lanes.yml's weekly advanced lane on the Python reference; its
  dated entry is `RETIRED_T8` in `tests/rustdiff/rust_lanes.py`, and each of its five test ids is RETIRED in
  `tests/held_ledger.json` by the same word. `tests/test_rust_lanes.py` RetiredT8Tests holds both.
- **left out of the release: the two retired files, and nothing else.**

## Wall time and runners

`python -X utf8 tests/rustdiff/rust_lanes.py --plan` (the deal by `tests/data/rust_durations.json`, Python figures where
it has none): rust.yml's wall is rust-build 15 min + its longest part 44.7 min (the proxy part holding
`test_advanced_matrix_stop_reset.py` alone, 2622 s estimated) = about 60 min; `test`'s two parts are about 12 min each
beside it; then build and publish about 20 min: **about 80 minutes** for the release run, against 83-90 with the six
Python parts. The run starts 28 jobs: 24 from rust.yml (2 + 1 + 1 + 1 + 14 + 4 + the gate), 2 for `test`, `build` and
`publish`; at most about 22 at once (the 18 core and proxy parts once rust-build is done, beside `package` and the `test`
parts).

## The rest, file by file

| file | kind | why no Rust job runs it |
|---|---|---|
| `src/advanced/tests/test_advanced_arming_keep_choice_follows.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_busy_light.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_capability_pairs.py` | reference-only | two advanced capabilities armed together on the Python runtime (expectedFailure findings of the v0.6.17 audit); car-adv's own pairs are not reached |
| `src/advanced/tests/test_advanced_chat_light.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_chat_reads.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_chat_tab_room.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_compat_data_dated.py` | core-independent | not GREEN in the proxy |
| `src/advanced/tests/test_advanced_diagnostics_goal_tries.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_diagnostics_local_proof.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_editor_opens.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_inuse_asks_app.py` | core-independent | not GREEN in the proxy |
| `src/advanced/tests/test_advanced_late_words_locale.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_layout_deal.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_manual_switch.py` | reference-only | the Python manual switch's bridge command; waits for a product seam (ledger RUN_WAITS) |
| `src/advanced/tests/test_advanced_meter_glide.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_account.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_accounts.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_analytics.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_analytics_route.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_anchor.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_anchor_hint.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_arming.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_auto_check.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_chat.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_courier.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_early.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_editor.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_examples.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_examples_layout.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_failed_measurement.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_feed_refresh.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_find.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_fleet.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_follow.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_full_email.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_images.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_layout_1.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_layout_2.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_layout_3.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_layout_4.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_layout_5.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_mirrored.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_no_footer.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_options.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_remote.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_report.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_requirement_refused.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_resets.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_runs.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_scheduled.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_steer.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_usage.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_page_watched.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_probe_ended.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_report_github.py` | reference-only | the Python GhSession's job and processes; waits for a product seam (ledger RUN_WAITS) |
| `src/advanced/tests/test_advanced_rust_placement.py` | core-independent | not GREEN in the proxy |
| `src/advanced/tests/test_advanced_shots.py` | core-independent | not GREEN in the proxy: waits for pictures |
| `src/advanced/tests/test_advanced_shots_render.py` | core-independent | not GREEN in the proxy: waits for S6.2a |
| `src/advanced/tests/test_advanced_stack.py` | core-independent | not GREEN in the proxy |
| `src/advanced/tests/test_advanced_vocab_export.py` | core-independent | not GREEN in the proxy |
| `src/advanced/tests/test_advanced_window_findings.py` | core-independent | window module: drives the C# Advanced page; the proxy leaves it to the GUI lock (rediff_page.py) |
| `src/advanced/tests/test_advanced_courier_stream_headers.py` | retired | 2026-12-14, DECISIONS.md T8 (the maintainer's yes of 2026-12-06; into beta.8 by the maintainer's answer of 2026-12-14): courier.http.stream's deadline over a connection and its headers - its only caller was courier.pythonorg, retired with the Python picker (D8); car-adv has no stream (courier/http.rs: not ported) and no archive ships the Python courier |
| `src/advanced/tests/test_advanced_start_wait.py` | retired | 2026-12-14, DECISIONS.md T8 (the maintainer's yes of 2026-12-06; into beta.8 by the maintainer's answer of 2026-12-14): core's start wait held against the Python card's restart wait (control.pythons) - the card was retired by D8 (car-adv's control/mod.rs: not ported); core's own half, CHOSEN_START_TIMEOUT and CHOSEN_ASK_SECONDS, stays held by tests/test_chosen_start_wait.py on both rust-core lanes |
