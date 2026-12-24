# v0.6.29 review: tests that cannot fail

Base: 21e66f5bd. Finding 3 belongs to another seat.

## 1. Activity's rollout stat

The old test read a match in the source and could not see an early skip. The activity reader has a stat callback seam, with the ordinary entry point still using metadata. The integration test plants state and history databases, checks an existing unprojected rollout, then injects access denied and not found at the same missing path. It also counts stat calls. Expected results are respectively unknown for all three fields and history true with running and queued unknown.

Test: `car-codex/tests/twin_stat_unknown.rs`. The baseline passed. Adding the review's `exists()` skip before stat failed because the callback saw zero calls. Restoring the source made the test pass again.

## 2. The standard claim

The text count only located the initializer. An in-memory engine store now records the actual claim's plugged bit for both ordinary dispatch and an unloaded-route dispatch. It grants the claim and releases it at the synthetic final check, before any backend can launch. The existing P6 source scan remains because it holds consent-read ordering.

Test: `car-engine/tests/twin_standard_edition_asks_nothing.rs`. The baseline passed. Setting `claim.plugged = true` after the ordinary claim initializer failed with the recorded value `true`. The restored target passed both tests.

## 4. A person's credit spend

The unchanged ledger and the next rule's refusal did not establish that Use now spent. rf9 now additionally asserts that precisely one spend was recorded after Use now.

All 17 tests in `car-adv/tests/narrowtry_credit.rs` passed. Refusing a clicked spend when MR failed made rf9 fail at the new assertion with zero spends. Restoring the source made rf9 pass again.

## 5. Move notifications

The text scan missed an aliased second call. The same dispatch fixture now takes a recording plug and asserts exactly the two actual moves (claim and release) and no telling on a same-state transition. The old scan continues to hold the NULL guard and the separate plug-record telling path.

Test: `car-engine/tests/twin_null_never_told.rs`. The baseline passed. Calling `moved` through a second, aliased reference to the plug failed with two `submitting` notifications. The source scan alone still passed. The restored target passed both tests.

## 6. The four Rust scanners

A test module before later product items cut the rest of the file away. All four scanners use the existing item-by-item reader in `tests/rustscan.py`. Its source-text view preserves spelling and diagnostic line numbers while masking test-only items. The Windows-language scanner also excludes separately declared test-only files. Review's previously unseen portions of `registry.rs` and `machine.rs` yielded no new violations.

Observed: all 25 tests across `test_rust_deep_threads`, `test_rust_windows_languages`, `test_pyword_scan` and `test_advanced_rust_placement` passed. Temporarily appended the review's ordinary stack start, Python sentence and forbidden edge from policy to hook to `registry.rs`. All three respective rule tests failed. The language scanner's first planted call used `&Vec::new()` outside its existing pattern. Replacing it with the review's `&Vec::new` caused the language test to fail. Both mutations were restored byte-for-byte.

## 7. Release DLLs

The four wire checks silently passed without a DLL. They now require CAR_CORE_DLL when CI is set. The existing rust-build job runs the two standard and two advanced checks on its actual release binaries, and the ordinary matrix runs the remaining tests. No jobs were added. Local runs can still omit a release DLL.

Tests: `car-host/tests/abi_exports.rs`, `car-adv-host/tests/panic_feature.rs`. All four wire checks passed on their editions' clean default-feature debug DLLs. All four failed with their markers planted in scratch copies, and all four failed with CI set and CAR_CORE_DLL missing. The scratch copies were removed. In both workspaces, the checks rejected release-profile DLLs built with `panic-test,soak-probe` at the expected `CAR_CORE_PANIC` and `CAR_SOAK_PROBE` markers. All four passed after rebuilding with default features. Those builds used Cargo directly. The GitHub job itself was not run locally.

## 8. Real-engine discovery guard

The discovery assertions were vacuous when no real engine was installed. A scratch LOCALAPPDATA contains a planted executable-shaped file. The injected Links probe maps the stand-in onto a real-engine path and delegates to the platform's actual guard. With the switch off, the recording compatibility check must see exactly one candidate. With it on, neither discovery nor the app callback's candidate can reach the check, and the explicit path is refused. The live process-list and start assertions remain. The process-list check still depends on a real process being present. No stand-in is executed.

Test: `car-watcher/tests/real_engine_guard.rs`. The baseline passed after normalizing the path comparison for Windows separators. Removing discovery's on-disk candidate filter failed because the compatibility check saw the guarded stand-in. The restored test passed. A deterministic process-list mutation was outside the test-only seam.

## Verification scope

Both workspaces passed `cargo fmt --check`. Strict all-targets Clippy passed for the four touched standard crates and both touched advanced crates. The advanced run was interrupted by the restart and passed on retry. `rust/tools/check_groundwork.py` passed. Cargo and Python ran directly under the brief's Git Bash sandbox exception. The Rust runs targeted the changed integration tests. The full workspace, GUI and live acceptance suites were left to the main session.

The nine Python gate modules ran 180 tests. The only failure was `test_tag_amendments.BranchTests.test_every_amendment_was_made_by_the_commits_it_names`, where Git could not create a temporary object directory for its remerge diff. A rerun with a writable scratch object directory and the repository's objects as read-only alternates got past creation and hit the test's 300-second Git timeout. The test and its timeout stayed as checked in. The tag and digest checks did not identify any changed frozen file.

## Changelog sentences

- EN: Regression tests now distinguish an unreadable rollout from a deleted one before trusting Codex history.
- KO: 회귀 테스트는 Codex 기록을 신뢰하기 전에 읽을 수 없는 롤아웃과 삭제된 롤아웃을 구분합니다.
- EN: Regression tests verify that standard-edition claims omit the plug ledger.
- KO: 회귀 테스트는 스탠더드 에디션의 클레임이 플러그 원장을 사용하지 않는지 확인합니다.
- EN: The credit test confirms that a person's Use now spends even when its measurement has failed.
- KO: 크레딧 테스트는 측정에 실패한 경우에도 사용자의 지금 사용하기가 실제로 크레딧을 소비하는지 확인합니다.
- EN: Regression tests verify that the plug receives one notification per state change.
- KO: 회귀 테스트는 플러그가 상태 변경마다 알림을 한 번씩 받는지 확인합니다.
- EN: The Rust source checks now inspect product code following test modules.
- KO: Rust 소스 검사는 이제 테스트 모듈 뒤에 있는 제품 코드도 검사합니다.
- EN: Release CI checks both editions' actual DLLs for test-only panic and soak wires.
- KO: 릴리스 CI는 두 에디션의 실제 DLL에서 테스트 전용 패닉 및 소크 기능이 포함되지 않았는지 확인합니다.
- EN: The real-engine discovery guard is tested even on a runner without Codex installed.
- KO: Codex가 설치되지 않은 러너에서도 실제 엔진 탐색 차단 기능을 테스트합니다.
