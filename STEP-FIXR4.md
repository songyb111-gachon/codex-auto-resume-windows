# Settings and words review

Base `21e66f5bd`. The tests below ran against the old behavior before the changes. The handle and save tests first extracted the old operations, keeping their order. Finding 8 was already resolved on this base.

## 1. Unreadable policy (E5)

The first metadata predicate treated every error as absence. The strict reader now checks the name without following links and propagates lookup, open and read failures. The watcher retains a good policy and retries, or builds no engine until its first good read. Display-only reads still have the fallback specified in docs/STANDARDS.md E5. Checkup gets the fallback and its warning from one read. Action paths use strict reads, including CLI activation of recovery, the bridge's start route, and the advanced hook's settings and claim limits.

Tests in car-policy/tests/r4_review.rs, car-bin/tests/twin_cli.rs and car-control/tests/twin_start_route.rs cover an invalid path, a directory, a refused enable, the ability to pause and a plug that would otherwise receive a start request. The Rust file diff also tests config loading.

EN — If settings cannot be read, the watcher keeps its last known settings or waits for a successful read before it starts recovery.

KO — 설정을 읽지 못하면 워처가 마지막으로 읽은 설정을 유지하며, 처음부터 읽지 못했다면 설정을 읽을 때까지 복구를 시작하지 않습니다.

## 2. Quiet hours

The managed window masked edits to the personal window in the map shown on screen. The watcher also compares the three personal fields before deciding to skip a reload. The default engine and additional homes receive both sources. The bridge also checks both before requesting a usage reading. In diffs_watcher_reload.py the night window stays in force while the person adds and removes a midday window, with an unchanged tick between the two edits.

EN — Changes to your quiet hours now take effect at the next check even when your administrator also sets quiet hours.

KO — 관리자가 조용한 시간을 지정한 경우에도 개인 조용한 시간 변경이 다음 확인부터 적용됩니다.

## 3. Startup stamp

Reading the path again after closing the file could pair old values with a replacement's timestamp. Both startup and reload now keep the modification time and length from the open handle. car-policy's read_tests switches the name to a second file while the original is open and verifies both policies and stamps.

EN — The watcher picks up a setting saved while it is starting without waiting for another edit.

KO — 워처가 시작되는 동안 저장한 설정도 다시 수정할 필요 없이 적용됩니다.

## 4. Retry durations

The one-key shortcut read a wait as an HTTP status. Both classifiers now distinguish each of the four retry fields from a status or an error variant. car-policy/tests/r4_review.rs checks status-like waits and independent status and variant evidence. diffs_classify_failures.py compares classification and shape with the tag.

EN — A retry delay of 429 or 503 seconds alone no longer triggers recovery as a rate limit or server error.

KO — 재시도 대기 시간이 429초 또는 503초라는 이유만으로 요청 한도나 서버 오류로 판단해 복구하지 않습니다.

## 5. Purge

The purge accepted impossible schema numbers and UTC timestamps and matched unrelated files by broad wildcards. car-config checks migration and downgrade schemas, calendar dates, time fields, process IDs, temporary names and the numbered copies kept by Restore defaults. car-config/tests/bughunt_install.rs uses the store writers' templates and checks both accepted names and near misses.

EN — Removing saved state during uninstall leaves unrelated files with invalid backup or temporary names in place.

KO — 제거할 때 저장된 상태를 삭제해도 백업이나 임시 파일의 이름 규칙에 맞지 않는 다른 파일은 그대로 둡니다.

## 6. Read bound

A replacement or a growing file could bypass the path size check. The reader checks the open handle and consumes at most 4 MiB plus one byte, refusing the extra byte before JSON decoding. car-policy's read_tests covers replacement and growth after the size check.

EN — The watcher rejects settings files larger than 4 MiB even if the file changes while being read.

KO — 읽는 도중에 설정 파일이 바뀌더라도 크기가 4 MiB를 넘으면 워처가 해당 설정을 적용하지 않습니다.

## 7. Usage labels

Spanish and Brazilian Portuguese used plural words for one minute, hour and day. German used the plural for one day. The two copies of each affected catalog now use short units with the same placeholders. The advanced catalogs have none of these five keys. car-words/tests/r4_review.rs exercises one and two of each unit. The existing reviewed-words comparison pins both catalogs' values against the tag by language.

EN — Spanish, Brazilian Portuguese and German usage windows now use abbreviations that work for one unit and for several.

KO — 스페인어, 브라질 포르투갈어, 독일어로 표시하는 사용량 집계 기간에 단수와 복수 모두에 맞는 약어를 사용합니다.

## 8. Checkup counts

Already corrected at this base. `rust/crates/car-words/locales/en.json:1236–1237` uses count labels for both omitted and unchecked conversations. `rust/crates/car-watcher/src/checkup.rs:316–338` fills both counts with the same placeholders. The new `one_conversation_in_each_checkup_count` test exercises the rendered lines. No second wording change.

## Additional review of the save test (rev-tests 3)

The old source search missed directory creation before refusal. save_within checks the actual encoded bytes before creating the directory, lock or temporary file. twin_settings_bound.rs exercises a 4,096-byte limit with a multibyte message, a missing folder and an existing file.

EN — Refusing an oversized settings save leaves the destination folder and existing file untouched.

KO — 설정 용량이 한도를 넘어 저장을 거부하면 대상 폴더와 기존 파일을 그대로 둡니다.

## Comparison with v0.6.26

The five new entries in `tests/rustdiff/intended.json` pin both answers for 29 cases. They cover settings reads (5), bridge replies for a directory in place of the settings file (3), edits under managed quiet hours (2), retry fields (17) and purge lists (2). The reviewed-words entry covers the three catalog changes. The note in `tests/rustdiff/LEDGER` adds no exemption. Handle replacement and growth use controlled Rust tests because the two implementations cannot be interrupted at the same file operation by the diff driver.

The task directs these corrections. The new entries cite the general independent review requirement in DECISIONS.md, “When the port may go to dev and main”. I found no separate maintainer decision accepting these specific R4 differences. The maintainer should confirm the five entries before release.

## Verification

- The harness rebuilt after the restart. Both workspaces passed formatting and Clippy with warnings denied for the touched crates. `rust/tools/check_groundwork.py` passed. The new Rust regressions above passed.
- The Rust test summaries across car-policy, car-config, car-words, car-watcher, car-control, car-bin and car-adv reported 928 passes and 17 failures. Three ignored helpers are child entry points. The count excludes interrupted setup results, using their completed runs after restart, and excludes standalone runners without a Rust summary. The advanced runs included advserve and all integration targets except repeat_days and repeat_engine.
- The 174 Python tests in `test_settings*`, `test_words_fit`, `test_l10n`, `test_catalog_copies`, `test_uninstall_still_running` and `test_wire_goldens_isolation` passed. Separately, `test_wire_goldens.WireGoldens.setUpClass` raised ProcessRefused on the watcher launch before comparison, including in isolation. No golden files were written.
- The initial targeted comparisons covered `diffs_leaves_words` in all 22 languages. Two other cases could not construct their fixtures. `diffs_leaves_config.OwnedDiff.test_what_is_owned` got exit 1 from mklink /J. `diffs_settings_files.StatusTreeDiff.test_status_homes_edition` got WinError 5 creating a junction. The new purge comparison requires no junction.
- The final `run.py -k` checks passed for `diffs_watcher_reload`, `diffs_settings_files.SettingsFileDiff`, `diffs_classify_failures.GeneratedDiff`, `diffs_leaves_config.OwnedDiff.test_purge_names`, `diffs_bridge_commands.DamagedDiff.test_settings_files` and `diffs_intended.IntendedShape`. All 29 R4 cases matched their two recorded answers. These six tests reported 334 intended cases, 0 DIFFER and 0 STALE.
- The task excludes full suites, repeat_days, repeat_engine, check_rebuild, the full differential run, screenshots and live installation checks. Git Bash is unavailable in this sandbox, so the commands ran in PowerShell with the prescribed guards. There was no quiet rerun.

### Rust failures

Observed failures included unavailable watcher state, a failed junction creation, child process timing and handles, and a resource inventory failure. The watcher launch assertion reported CAR_NO_REAL_LAUNCH. The sandbox or machine load may explain other failures, but that attribution is unverified. No limits or assertions were relaxed.

- `car-bin unittests src/lib.rs` — `answers::tests::a_core_given_up_on_ends_with_everything_it_started`
- `car-bin tests/outside_seams.rs` — `the_command_line_s_outside_answers_as_v0_6_26_does`
- `car-bin tests/race_cli_stop.rs` — `downgrade_state_stops_a_watcher_that_had_not_made_its_stop_event`, `stop_stops_a_watcher_that_had_not_made_its_stop_event`, `uninstall_stops_a_watcher_that_had_not_made_its_stop_event`
- `car-bin tests/relay_handles.rs` — `codex_reads_the_end_of_the_output_only_when_the_core_ends_as_v0626_did`, `the_relay_hands_the_core_every_inheritable_handle_as_process_start_did`
- `car-control tests/acting.rs` — `a_scratch_home_asks_a_watcher_mutex_of_its_own`, `the_watcher_asking_on_its_own_thread_is_running`
- `car-control tests/review_bridge.rs` — `a_junction_at_config_is_refused_by_ensure_and_by_the_store`
- `car-watcher unittests src/lib.rs` — `api::tests::a_refused_start_says_what_pythons_oserror_says`
- `car-watcher tests/popup_own_thread.rs` — `the_watchers_own_probe_on_the_holding_thread_says_it_runs`, `the_popup_drawn_on_the_thread_holding_the_watcher_mutex_says_it_runs`
- `car-watcher tests/stop_windows.rs` — `a_stop_ends_the_watcher_whenever_the_host_asks_it`
- `car-bin tests/twin_cli.rs` — `an_uninstall_aborts_on_an_unknown_or_running_watcher_and_removes_no_registration`
- `car-adv unittests src/lib.rs` — `report::github::tests::what_gh_started_does_not_outlast_its_time_limit`, `product::measuring::tests::a_child_past_the_limit_answers_none_and_one_in_time_its_output`
