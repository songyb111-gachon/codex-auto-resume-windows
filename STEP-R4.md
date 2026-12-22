# R4 integration record

Base: `91961420b` (borrowed config path accessors on the T0 product base).

## Old 0-1

Baseline source census after the additive config change, before other R4 edits. Counts follow the harness ratchet's identifier rules (TypeError, Raised, Py<, unsafe):

| Crate | Source files | Lines | Counts |
|---|---:|---:|---|
| car-config | 7 | 1891 | 0 / 0 / 4 / 0 |
| car-brand | 18 | 6079 | 0 / 1 / 100 / 2 |
| car-words | 7 | 1035 | 5 / 0 / 7 / 0 |
| car-policy | 42 | 9567 | 18 / 15 / 83 / 0 |

22 locale files hold 2,938,288 bytes, 1,389 entries each. The locale files have identical key sets and placeholder sets but different key orders. The old layered runtime catalogue is in English key order.

All four owning crate test suites passed (offline, locked, four build jobs, one test thread). Configuration path selectors are covered by the existing path-name test. PowerShell direct invocation is authorized because Git Bash cannot initialize in this sandbox.

Standard release baseline (ordinary release profile, 4 jobs, 11m40s build): car_core.dll 12,081,152 bytes; CLI 13,658,112 bytes; zlib level 9 sizes 4,474,863 and 5,081,867 bytes respectively (binary compression proxy, not the release ZIP). Guarded bench host, five runs with 20 bridge calls each: surfaces p50 157.5158 ms; start p50 340.7382 ms, p99 393.8742 ms; bridge p50 2.4813 ms, p99 51.4604 ms. Shared machine, no comparison with quiet historical timing claimed.

The config path selector implementation moved to `paths/which.rs`; `paths.rs` remains at its 737-line pin.

Baseline bundled-reference filtered D (41 tests, 1038.577 s): 32 EQUAL, 7 INTENDED, 2 DIFFER from sandbox junction creation errors (OwnedDiff.test_what_is_owned, StatusTreeDiff.test_status_homes_edition), 514 intended cases, 0 differing comparison cases and 1 STALE F1-ensure-junction-at-config because the scenario could not create its junction. No intended-difference edits.

## Old 2-7 implementation

- Brand: typed arithmetic and rendering helpers in colour, elevation, design, checkbox, light, CSS, shape, mark, tray motion, days/paint and make_brand/literal. Existing fallible public entry points retain their error classes. The two CRT unsafe operations are confined by lint allowances to erfc's import and call. No generated C# changes.
- Words: shared disk parser and placeholder rules in catalog_data.rs; build.rs and build_support.rs parse with build-only serde_json preserve_order and cross-check the disk parser's result/errors. Generated OUT_DIR tables store English keys once and each locale's source-order key indices, values and sorted lookup indices. Raw source bytes are embedded by harness leaves/words.rs only. Runtime lookup no longer parses or locks a catalog; catalog() preserves the layered English order. The preference poison test remains, with no catalog mutex to poison. Build fixtures reject malformed, missing, extra and placeholder-mismatched entries. Both locks add serde_json to car-words only. No locale bytes changed.
- Words argument handling: age accepts a typed Whole duration; the harness decodes the Value arguments. Countdown retains its tested compatibility parsing, and product usage-reading guards still refuse malformed input as before. Those five TypeError sites cannot be removed without changing existing callers' error behavior.
- Settings: typed.rs provides Lax getters for all schema fields and category/tier/notification views on the existing coerced ordered map, which save consumes. Unknown settings are still dropped by coerce and refused by validate_update. Enabled is stored separately from the settings schema, so no synthetic enabled field was added. Existing persistence remains atomic.
- Classifier: CodexFailure and classify_typed return generated FailureCategory; scalar compatibility borrows raw input to avoid adding whole-value cloning to existing reader paths. Shared classification decision logic retains code/status/message precedence. ReadFailed converts to Fault; Guarded and Plug signatures remain intact. Literal key and null cleanup in existing policy modules.
- Rediff: tests/rustdiff/rediff_r4.py checks the six generators, then the assigned and neighboring families through the existing run.py. No intended differences added.

## Integration ratchet and I15

Final source counts (TypeError, Raised, Py<, unsafe): config 0/0/4/0 -> 0/0/4/0; brand 0/1/100/2 -> 0/1/99/2; words 5/0/7/0 -> 5/0/7/0; policy 18/15/83/0 -> 18/15/83/0. Lower pins: car-brand/src/days.rs 1279 -> 1231 and car-brand/src/make_brand.rs 1986 -> 1939. All other owned pins stand. No shared baseline modified. Groundwork structural tool passed (17 standard, 3 advanced crates); both workspace fmt checks passed, both locks' metadata accepted, four owning crate clippy --all-targets -D warnings passed. Six generators --check passed without generated changes. Changed-file ownership and privacy scan passed.

## Verification after R4 implementation

- All 62 owning crate tests passed (including the 5,000 classifier decisions, typed settings map/coercion and byte-stable save tests, negative catalog fixtures and all 30,558 compiled entries' source and layered key/value order). The enum's domain order differs from the existing alphabetical CATEGORIES order; the test checks equal membership and parse/as_str round trips, preserving both orders.
- `cargo check --locked -p car-harness --all-targets` passed, including existing leaf and proxy consumers.
- Six independent deliberate mutations failed their named tests (exit 101), and each source was byte-restored and rerun successfully: wrong Home path (`names_are_the_pythons`), CRT erfc offset (`erfc_is_the_references_to_the_bit`), ignored placeholder mismatch (`missing_keys_and_placeholder_mismatches_are_refused`), reversed lookup order (`both_file_order_and_lookup_order_are_compiled`), dropped notifications field (`typed_round_trip_preserves_coercion_and_order`), swapped timeout category (`five_thousand_classifications_preserve_status_and_message_precedence`).
- Corrected baseline waiting-10 release tick, five samples and one warmup, no backend calls: wall p50 424.0564 ms, max/p99 449.0982 ms, 56,786 allocations/tick (the same count as T0); median process CPU 406.25 ms. Small sample, no population p99 claim.
- Common static S group ran 142 tests: 140 passed, two sandbox failures. `test_no_console_windows.StdlibTests.test_diagnostics_says_what_platform_would_have_said` saw no architecture environment (None vs Python's empty string); `test_tag_amendments.BranchTests.test_every_amendment_was_made_by_the_commits_it_names` could not create Git's temporary object directory for remerge diffs. No shared guard edits. Advanced placement: 5/5 passed.
- Both locked offline cargo-deny checks passed with a temporary copy of the existing advisory database (the original advisory cache path was read-only). The temporary configuration changed only the DB path and was removed after checking.
- The debug and release OUT_DIR catalog source files are independently byte-identical: 2,764,705 bytes, SHA-256 `09be837ef96f2c029f1d7c1d7079602b0a986493bfecbf47b2922a4eafe8894b`.
- Rebuilt standard ordinary-release binaries: core DLL 11,742,720 bytes (-338,432), CLI 13,324,288 (-333,824). Their level-9 compressed bytes: 4,422,013 (-52,850) and 5,034,031 (-47,836). These are binary size proxies, not full release archives.
- A private junction creation probe under this worktree also failed both `_winapi.CreateJunction` (WinError 5) and `cmd mklink /J` (exit 1). The baseline's two junction-related differential errors are therefore reproducible sandbox limitations even with workspace-local scratch paths.
- Final standard ordinary release build passed (9m29s, 4 jobs). Guarded host five-run result: surfaces p50 96.5200 ms, start p50 195.9258 ms / p99 267.7603 ms, bridge p50 2.1765 ms / p99 2.8057 ms. The core-start 100 ms goal remains unmet. Different shared-machine load means this is a paired configuration comparison, not a controlled speedup estimate.
- Final corrected waiting-10 tick (same fixture, five samples, one warmup): wall p50 417.0993 ms, max/p99 529.6208 ms, 55,540 allocations/tick (-1,246), median process CPU 406.25 ms, zero backend calls. Compared with T0's corrected 56,786 allocations, a 2.19% reduction. No population p99 or broad tick speedup established.
- PE import inspection confirmed the ordinary root-invoked binaries import vcruntime140.dll. The raw/deflated measurements above compare like-for-like ordinary builds, not the official static-CRT and remapped release artifacts. Archive E needs the release flags and both editions' packaging; bash-only rebuild proof is delegated to integration as instructed.

### Published v0.6.28 archive baseline

GitHub release assets (read-only GET) give the exact published standard ZIP 13,425,121 bytes / Setup 14,021,120 bytes and advanced ZIP 22,239,524 bytes / Setup 22,835,712 bytes. Both ZIP digests match the v0.6.28 pins in this checkout's scripts/release.json (`d578c8ac3173378ceb3c28af50bacfad8de7a7e3fd88f4ae9aa2134bbbfbad75`, `c0525e73a4be483ac7ba8cda9792c7b5e56fcf2b46a23a0d22697d9102ebcf56`). Published asset metadata: repository release tag v0.6.28.
- Both initial static S failures passed exact targeted reruns: diagnostics with process-local PROCESSOR_ARCHITECTURE=AMD64 (confirmed win-amd64 interpreter), and tag amendments with a temporary GIT_OBJECT_DIRECTORY and the existing objects read through GIT_ALTERNATE_OBJECT_DIRECTORIES. The real Git directory stayed read-only. All 142 standard S checks thus have a passing result; 5 advanced placement checks passed directly.
- The rebuilt harness's read-only `ratchet` command passed (baseline PROVISIONAL at 1ef6fc811), independently confirming all owned counts and the unchanged shared-crate counts. No baseline write.
- Advanced static-CRT build's generated catalog source has the same SHA-256 as the standard debug and release outputs. The built advprobe and advtrace examples import no vcruntime140.dll (PE import inspection); these probes use the direct PowerShell translation of the release flags and metaseed wrapper.
- Advanced release `advprobe`, `advtrace` and `advserve` built successfully (static-CRT flags and metaseed, 30m05s on the shared machine). The subsequent production-bin build was deliberately interrupted at the build boundary to prioritize final changing-world and differential verification. It remains to be resumed for archive E and the advanced binary stub.
- T0 `test_rust_baseline_tools.TickChangingWorldTests` passed directly against final standard release harness and bundled v0.6.26 Python: all 14 recorded changing-world and ordered effects matched, 81.312 s, no skips. Final rediff driver uses the explicitly built standard and advanced probes (`--no-build --verbose`) and records every assigned family.

## Reboot recovery and differential verification

The recovered 51 changes at 91961420b matched the previous implementation record, and all six mutation restorations remained intact. The restarted driver originally suppressed child output because of CREATE_NO_WINDOW; passing the standard stream handles explicitly and closing stdin restored it. The visible driver ran all six generator checks and 71 differential tests in 5,525.791 seconds against the bundled v0.6.26 reference on Python 3.14.10. Results: 56 EQUAL, 13 INTENDED, 2 DIFFER; rail cases 32,370 EQUAL, 1,097 INTENDED, 0 DIFFER, 1 STALE. All 41 baseline test outcomes are unchanged in the enlarged run. The two errors are the same baseline fixture failures: OwnedDiff.test_what_is_owned (cmd mklink /J exit 1), StatusTreeDiff.test_status_homes_edition (_winapi.CreateJunction WinError 5); STALE F1-ensure-junction-at-config is unreachable for the same reason. No new intended differences.

All assigned non-junction tests passed, including advanced arming/policy/Plug (every answer, state and effects), 694,880 generated classifier cases and 2,968 corpus cases, all brand leaves including byte-equal C# render and CRT math, catalog source text and catalog()/messages() key order (31,050 entries through the facade), 38,285 formatted strings, 2,992 UI words, 375 settings file cases (92 exact exceptions), 48,130 settings coercion/validation/migration cases, and 1,186 schema/reader cases. Neighboring policy hive, domain, logbook, machine and Unicode tables also passed.

## Archive E build

The first static-CRT production builds passed (advanced 19m19s, advanced proxy stub 19m37s, standard 8m43s). Both C# windows compiled without launching them. The standard packaging pass exposed a new build-dependency record problem: car-words registered the locales directory, and release provenance requires each cargo input to be a file. The owned build.rs now registers each of the 22 catalog files individually. All 17 word tests, fmt and word clippy passed after this change, including full catalog entry/order equality. The rebuilt standard release (7m13s) passed check_cargo_built for the MCP launcher. Advanced rebuild and both archive comparisons follow.

Both rebuilt static-CRT editions packaged successfully after registering the catalog files (advanced rebuild 19m38s). The packaged Windows programs were compiled only, never launched. Published v0.6.28 versus candidate:

| Artifact | Published bytes | Candidate bytes | Change |
|---|---:|---:|---:|
| Standard ZIP | 13,425,121 | 12,977,777 | -447,344 (-3.332%) |
| Standard Setup | 14,021,120 | 13,574,144 | -446,976 (-3.188%) |
| Advanced ZIP | 22,239,524 | 21,511,469 | -728,055 (-3.274%) |
| Advanced Setup | 22,835,712 | 22,107,648 | -728,064 (-3.188%) |

Candidate ZIP SHA-256: standard ff0ca02e16be662d7e378dc5f5d6cee2910d57c54b781548ae72c08d8afe65a1; advanced 4bc6b099609c2423c5e89fd9609514279ea39d3e294511001102529bd0ca38c7. This verifies both archive comparisons. Edition audit and budget check follow.

The initial edition audit found 15 existing catalog phrases no longer visible to its source inventory and the identifier reportWrite spuriously formed at the boundary between adjacent strings ("Copy report" + "Write again"), in each core binary. Budget passed all four limits (1.538/1.6, 1.234/1.3, 9.891/10.0, 6.715/6.8 MiB). The catalog build now consumes build-only include_bytes! inputs, asserts their order against generated LOCALES, and emits NUL-separated UTF-8 pools with offset tables for keys and values. This keeps real boundaries and preserves embedded NUL data via offsets. No product JSON embedding or audit suppression. The existing audit's source inventory recognizes the build-only input glob and all 15 catalog phrases when supplied the new Rust source files that the caller will commit; reportWrite remains undeclared. The initial packed tables emitted ambiguous-looking but valid Rust NUL escapes; the final renderer emits individual escaped segments and explicit hex NUL in concat! instead. All 18 word tests, including a new catalog string-boundary fixture, and word clippy passed. The initial archive sizes above describe the pre-boundary-fix candidate, and are superseded by the final rebuild below.

Final static-CRT release rebuilds passed (standard incl. harness 12m39s, advanced 21m13s). Byte inspection of both standard core binaries found the separated "Copy report\0Write again" and no reportWrite (UTF-8/UTF-16) or embedded raw catalog key syntax; standard DLL 11,480,576 bytes and CLI 13,090,304 bytes.

| Final artifact | Published bytes | Candidate bytes | Change |
|---|---:|---:|---:|
| Standard ZIP | 13,425,121 | 12,873,771 | -551,350 (-4.107%) |
| Standard Setup | 14,021,120 | 13,469,696 | -551,424 (-3.933%) |
| Advanced ZIP | 22,239,524 | 21,407,179 | -832,345 (-3.743%) |
| Advanced Setup | 22,835,712 | 22,003,200 | -832,512 (-3.646%) |

Final ZIP SHA-256: standard 53133bbadc8b0c41281c6462e7e61e0b5f1e6dd1a4496bc1fd07772f9e7fedf3; advanced fe4a44893ba2fda29cc30507c0dc4c8703961099c562663bd23c8c4847c1d073. Both editions passed the budget (standard app 1.538/1.6 MiB; advanced incremental app 1.234/1.3; standard binaries 9.791/10.0; advanced incremental binaries 6.715/6.8). Final edition audit passed (a)-(h), except the separately requested rebuild (e), with the exact standard source inventory that will be Git-tracked after the launcher's commit. The audit was executed with just its tracked(root, "rust/crates") input list extended by git ls-files --others --exclude-standard; no audit check or source file was modified. This avoids a false failure while new source files are untracked. Run the unmodified audit again on the integrated commit. All six existing package-name allowances were exactly the same as the earlier pass. Bash-only check_rebuild.sh remains for integration.

Final table verification: all six words diffs passed in 399.587 s, 3 EQUAL / 3 INTENDED, 384 approved intended cases, 0 DIFFER / 0 STALE; the entire catalog/format/word/bidi counts were identical to the earlier run. Final T0 changing-world test passed again (86.615 s, all 14 cases). Final standard static-CRT host five runs: surfaces p50 156.8698 ms, core start p50 292.9240 ms / p99 454.2845 ms, bridge p50 2.9647 ms / p99 34.6923 ms (100 calls). Corrected waiting-10 tick on final static-CRT harness: p50 710.9623 ms, max/p99 918.4065 ms, median CPU 593.75 ms, 55,540 allocations and zero backend calls, still 2.19% fewer allocations than T0. The wall/CPU figures differ substantially from the ordinary-release measurements above; the final run used static CRT, a different build invocation and shared-machine load, so no speedup or slowdown attributable to the table layout is established. The final ratchet passed with all previously reported counts unchanged.
